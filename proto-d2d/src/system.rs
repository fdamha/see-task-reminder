//! Small Win32 wrappers for instance guard, hotkey, session/power events, focus, and shell checks.

use std::sync::atomic::{AtomicIsize, Ordering};

use see_core::models::AppLink;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::core::BOOL;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, POINT, PROPERTYKEY, WPARAM,
};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_FileDescription, PKEY_ItemNameDisplay};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, RegisterHotKey, LASTINPUTINFO, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, VK_N, VK_Y,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItem2, SHCreateItemFromParsingName, SHQueryUserNotificationState,
    FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, IsWindowVisible, EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, FindWindowW, GetAncestor, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetWindowThreadProcessId, IsWindow, PostMessageW, SetForegroundWindow,
    SystemParametersInfoW, WindowFromPoint, GetWindowTextW, IsIconic, GA_ROOT, GA_ROOTOWNER, SPI_GETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

pub const HOTKEY_ID: i32 = 1;
pub const CAPTURE_HOTKEY_ID: i32 = 2;

/// Last foreground window that was another app (not us, not the shell).
static LAST_APP: AtomicIsize = AtomicIsize::new(0);

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: buf is a writable UTF-16 slice; a stale hwnd only yields 0.
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn is_shell(hwnd: HWND, extra: &[&str]) -> bool {
    let class = class_name(hwnd);
    matches!(
        class.as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland"
    ) || extra.contains(&class.as_str())
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    if !hwnd.0.is_null() && !is_shell(hwnd, &["Progman", "WorkerW", "TaskListThumbnailWnd"]) {
        LAST_APP.store(hwnd.0 as isize, Ordering::Relaxed);
    }
}

/// Track the app to hand the keyboard back to. Events arrive through this thread's message loop.
pub fn watch_foreground() {
    // SAFETY: reading the foreground window has no preconditions.
    let now = unsafe { GetForegroundWindow() };
    // SAFETY: seeds the tracker with whatever is in front at startup.
    unsafe { on_foreground(HWINEVENTHOOK::default(), 0, now, 0, 0, 0, 0) };
    // SAFETY: out-of-context hook with a 'static callback; it lives as long as the process.
    let _ = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
}

/// Null when nothing has been seen yet.
pub fn last_app() -> HWND {
    HWND(LAST_APP.load(Ordering::Relaxed) as *mut _)
}

/// The last app's main window; `None` when it is gone or minimised.
fn last_app_window() -> Option<HWND> {
    // an app's Open or Save dialog stands for the window that owns it
    // SAFETY: a stale or null hwnd gives null, which IsWindow rejects.
    let hwnd = unsafe { GetAncestor(last_app(), GA_ROOTOWNER) };
    // SAFETY: both accept a stale or null hwnd.
    if unsafe { !IsWindow(Some(hwnd)).as_bool() || IsIconic(hwnd).as_bool() } {
        return None;
    }
    Some(hwnd)
}

/// Title of the last app window; `None` when it is gone or minimised.
pub fn last_app_title() -> Option<(isize, String)> {
    let hwnd = last_app_window()?;
    Some((hwnd.0 as isize, window_title(hwnd)))
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: buf is a writable UTF-16 slice. Windows reads another process's caption without messaging it.
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

unsafe extern "system" fn on_window(hwnd: HWND, out: LPARAM) -> BOOL {
    // SAFETY: `out` is the list `open_windows` passed in, alive for the whole enumeration.
    let list = unsafe { &mut *(out.0 as *mut Vec<(isize, String)>) };
    // SAFETY: hwnd comes from the enumeration. A minimised window still counts as visible.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let title = window_title(hwnd);
        if !title.is_empty() {
            list.push((hwnd.0 as isize, title));
        }
    }
    BOOL(1)
}

/// Every window on the taskbar or off it that has a title, minimised ones included.
pub fn open_windows() -> Vec<(isize, String)> {
    let mut list: Vec<(isize, String)> = Vec::new();
    // SAFETY: the callback only runs during this call, while `list` is alive.
    let _ = unsafe { EnumWindows(Some(on_window), LPARAM(&mut list as *mut _ as isize)) };
    list
}

/// The last app's link key while its window is really in front, without the slower name lookup.
/// Closed to the tray or left for the desktop, it is not.
pub fn last_app_key() -> Option<String> {
    let hwnd = last_app_window()?;
    let mut pid = 0u32;
    // SAFETY: none of these has preconditions; a stale or null hwnd gives null or 0.
    let (visible, front, own) = unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, Some(&mut pid));
        (IsWindowVisible(hwnd).as_bool(), GetAncestor(front, GA_ROOTOWNER), pid == GetCurrentProcessId())
    };
    if !in_sight(visible, front == hwnd, own) {
        return None;
    }
    last_app_identity().map(|(key, ..)| key)
}

/// `ours` = See itself has the keyboard: the user has not left the app for another one.
fn in_sight(visible: bool, in_front: bool, ours: bool) -> bool {
    visible && (in_front || ours)
}

/// The last app as a link target; `None` for the shell, ourselves and shared host processes.
pub fn last_app_link() -> Option<AppLink> {
    let (key, aumid, exe) = last_app_identity()?;
    let listed = (!aumid.is_empty()).then(|| shell_string(&format!("shell:AppsFolder\\{aumid}"), &PKEY_ItemNameDisplay)).flatten();
    let found = listed.or_else(|| shell_string(&exe, &PKEY_FileDescription));
    let name = app_name(found, &key, &exe);
    Some(AppLink { key, name })
}

/// (link key, AppUserModelID, exe path) of the last app.
fn last_app_identity() -> Option<(String, String, String)> {
    let hwnd = last_app_window()?;
    if is_shell(hwnd, &["Progman", "WorkerW", "TaskListThumbnailWnd"]) {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: pid is a writable u32; a stale hwnd leaves it 0.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    // SAFETY: GetCurrentProcessId has no preconditions.
    if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
        return None;
    }
    let exe = process_path(pid).unwrap_or_default();
    // SAFETY: repeating the call on this thread is harmless.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    // SAFETY: a stale hwnd only makes the calls fail.
    let aumid = unsafe {
        SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd)
            .and_then(|store| store.GetValue(&PKEY_AppUserModel_ID))
            .map(|value| value.to_string())
            .unwrap_or_default()
    };
    let key = app_key(&aumid, &exe, &class_name(hwnd))?;
    Some((key, aumid, exe))
}

fn process_path(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed below; buf and len describe the same writable buffer.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let res = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        res.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// One string property of a shell item.
fn shell_string(path: &str, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: COM is initialised by the caller; the returned string is ours to free.
    unsafe {
        let item = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(path), None).ok()?;
        take_string(item.GetString(key).ok()?)
    }
}

/// # Safety
/// `text` must be a NUL-terminated string allocated with the COM allocator.
unsafe fn take_string(text: PWSTR) -> Option<String> {
    // SAFETY: guaranteed by the caller; freed exactly once.
    unsafe {
        let out = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        out
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn app_key(aumid: &str, exe: &str, class: &str) -> Option<String> {
    let exe = file_name(exe).to_lowercase();
    match exe.as_str() {
        "startmenuexperiencehost.exe" | "searchhost.exe" | "shellexperiencehost.exe" | "lockapp.exe" => None,
        // only a folder window; the rest of Explorer is the shell
        "explorer.exe" if class != "CabinetWClass" => None,
        _ if !aumid.is_empty() => Some(aumid.to_owned()),
        "" | "applicationframehost.exe" | "msedgewebview2.exe" => None,
        _ => Some(exe),
    }
}

fn app_name(found: Option<String>, key: &str, exe: &str) -> String {
    let file = file_name(exe);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    // the stem is compared exactly: "Excel" is a better name than the "EXCEL" of EXCEL.EXE
    if let Some(name) = found.filter(|n| !n.is_empty() && !n.contains('!') && !n.eq_ignore_ascii_case(key) && n != stem) {
        return name;
    }
    let short = stem.split('.').next().filter(|s| !s.is_empty()).unwrap_or(key);
    let mut chars = short.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// The Windows Open dialog; `None` on cancel or any error.
pub fn pick_file(owner: HWND) -> Option<String> {
    let types = [
        COMDLG_FILTERSPEC {
            pszName: w!("File kerja"),
            pszSpec: w!("*.skp;*.dwg;*.dxf;*.pdf;*.xlsx;*.xls;*.docx;*.doc;*.pptx;*.ppt;*.psd;*.ai;*.cdr;*.jpg;*.jpeg;*.png"),
        },
        COMDLG_FILTERSPEC { pszName: w!("Semua file"), pszSpec: w!("*.*") },
    ];
    // SAFETY: COM calls on the UI thread; the filter strings are static and owner is our window.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetFileTypes(&types).ok()?;
        dialog.Show(Some(owner)).ok()?;
        take_string(dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?)
    }
}

/// Seconds since the last mouse or keyboard input.
pub fn idle_secs() -> u64 {
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: info is writable and carries its own size.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    // SAFETY: GetTickCount has no preconditions.
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime) / 1000)
}

const WM_POWERBROADCAST_ID: u32 = 0x0218;
const PBT_APMSUSPEND_ID: usize = 0x0004;
const PBT_APMRESUMESUSPEND_ID: usize = 0x0007;

const WM_WTSSESSION_CHANGE_ID: u32 = 0x02B1;
const WTS_SESSION_LOCK_ID: usize = 0x0007;
const WTS_SESSION_UNLOCK_ID: usize = 0x0008;

const WM_SETTINGCHANGE_ID: u32 = 0x001A;
const SPI_SETWORKAREA_ID: usize = 0x002F;
const WM_DISPLAYCHANGE_ID: u32 = 0x007E;
const WM_DPICHANGED_ID: u32 = 0x02E0;

pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: self.0 is an owned mutex handle returned by CreateMutexW.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub fn single_instance() -> Option<InstanceGuard> {
    // SAFETY: default security, no initial owner, and a static NUL-terminated wide string.
    let handle = unsafe { CreateMutexW(None, false, w!("Local\\SeeTaskReminderNative")) }.ok()?;
    // SAFETY: reads the last-error code set by the CreateMutexW call directly above.
    let err = unsafe { GetLastError() };
    let guard = InstanceGuard(handle);
    if err == ERROR_ALREADY_EXISTS {
        None
    } else {
        Some(guard)
    }
}

pub fn signal_existing(class: &str, msg: u32) {
    let wide: Vec<u16> = class.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: wide is NUL-terminated for the duration of the call.
    let Ok(hwnd) = (unsafe { FindWindowW(PCWSTR(wide.as_ptr()), PCWSTR::null()) }) else {
        return;
    };
    let mut pid = 0u32;
    // SAFETY: hwnd is valid and pid points to a writable u32.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != 0 {
        // SAFETY: pid belongs to the existing instance window found above.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    // SAFETY: hwnd is a valid window handle; msg is posted with zero payload.
    let _ = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0)) };
}

pub fn register_hotkey(hwnd: HWND) -> bool {
    // SAFETY: hwnd is a valid window handle; registers Alt+Shift+Y with MOD_NOREPEAT.
    unsafe {
        RegisterHotKey(
            Some(hwnd),
            HOTKEY_ID,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            u32::from(VK_Y.0),
        )
    }
    .is_ok()
}

/// Alt+Shift+N. Fails while the old app holds it; that is not fatal.
pub fn register_capture_hotkey(hwnd: HWND) -> bool {
    // SAFETY: hwnd is a valid window handle.
    unsafe {
        RegisterHotKey(Some(hwnd), CAPTURE_HOTKEY_ID, MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, u32::from(VK_N.0))
    }
    .is_ok()
}

pub fn register_session(hwnd: HWND) {
    // SAFETY: hwnd is a valid window handle; failure is ignored per contract.
    let _ = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    Pause,
    Resume,
    Lock,
    Unlock,
}

pub fn classify_power(msg: u32, wparam: usize) -> Option<Power> {
    match (msg, wparam) {
        (WM_POWERBROADCAST_ID, PBT_APMSUSPEND_ID) => Some(Power::Pause),
        (WM_POWERBROADCAST_ID, PBT_APMRESUMESUSPEND_ID) => Some(Power::Resume),
        (WM_WTSSESSION_CHANGE_ID, WTS_SESSION_LOCK_ID) => Some(Power::Lock),
        (WM_WTSSESSION_CHANGE_ID, WTS_SESSION_UNLOCK_ID) => Some(Power::Unlock),
        _ => None,
    }
}

pub fn is_display_change(msg: u32, wparam: usize) -> bool {
    matches!(
        (msg, wparam),
        (WM_DISPLAYCHANGE_ID, _)
            | (WM_DPICHANGED_ID, _)
            | (WM_SETTINGCHANGE_ID, SPI_SETWORKAREA_ID)
    )
}

pub fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: enabled is a valid writable 4-byte Win32 BOOL buffer for SPI_GETCLIENTAREAANIMATION.
    let res = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    res.is_err() || enabled != 0
}

pub fn fullscreen_busy() -> bool {
    // QUNS_BUSY (2), QUNS_RUNNING_D3D_FULL_SCREEN (3), QUNS_PRESENTATION_MODE (4).
    // SAFETY: SHQueryUserNotificationState has no preconditions.
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| matches!(s.0, 2 | 3 | 4))
}

/// Returns the window to give the keyboard back to (a tray click leaves the taskbar in front,
/// so the tracked app is used instead of the current foreground).
pub fn take_focus(hwnd: HWND) -> HWND {
    let prev = last_app();
    // SAFETY: SetForegroundWindow accepts our own window.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    prev
}

pub fn in_front(hwnd: HWND) -> bool {
    // SAFETY: reading the foreground window has no preconditions.
    unsafe { GetForegroundWindow() == hwnd }
}

static HANDED_BACK: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Note that we are about to give focus away ourselves.
pub fn handing_back() {
    *HANDED_BACK.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
}

/// True once after our own hand-back: that loss of focus is not the user leaving the panel.
pub fn blur_is_ours() -> bool {
    HANDED_BACK.lock().unwrap_or_else(|e| e.into_inner()).take().is_some_and(|t| t.elapsed().as_millis() < 500)
}

pub fn restore_focus(hwnd: HWND, prev: HWND) {
    if prev.0.is_null() || prev == hwnd {
        return;
    }
    // SAFETY: GetForegroundWindow, IsWindow, and SetForegroundWindow accept valid or null HWNDs.
    unsafe {
        if GetForegroundWindow() == hwnd && IsWindow(Some(prev)).as_bool() {
            handing_back();
            let _ = SetForegroundWindow(prev);
        }
    }
}

pub fn taskbar_under_cursor() -> bool {
    let mut pt = POINT::default();
    // SAFETY: pt is a valid writable POINT on the stack.
    if unsafe { GetCursorPos(&mut pt) }.is_err() {
        return false;
    }
    // SAFETY: WindowFromPoint accepts any POINT by value.
    let under = unsafe { WindowFromPoint(pt) };
    if under.0.is_null() {
        return false;
    }
    // SAFETY: under is non-null; GetAncestor returns the root window or null.
    let root = unsafe { GetAncestor(under, GA_ROOT) };
    let target = if root.0.is_null() { under } else { root };
    is_shell(target, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_power_and_session_messages() {
        const PBT_APMRESUMEAUTOMATIC_ID: usize = 0x0012;

        assert_eq!(
            classify_power(WM_POWERBROADCAST_ID, PBT_APMSUSPEND_ID),
            Some(Power::Pause)
        );
        assert_eq!(
            classify_power(WM_POWERBROADCAST_ID, PBT_APMRESUMEAUTOMATIC_ID),
            None
        );
        assert_eq!(
            classify_power(WM_POWERBROADCAST_ID, PBT_APMRESUMESUSPEND_ID),
            Some(Power::Resume)
        );
        assert_eq!(
            classify_power(WM_WTSSESSION_CHANGE_ID, WTS_SESSION_LOCK_ID),
            Some(Power::Lock)
        );
        assert_eq!(
            classify_power(WM_WTSSESSION_CHANGE_ID, WTS_SESSION_UNLOCK_ID),
            Some(Power::Unlock)
        );
        assert_eq!(classify_power(WM_POWERBROADCAST_ID, 0x000A), None);
        assert_eq!(classify_power(WM_WTSSESSION_CHANGE_ID, 0x0001), None);
        assert_eq!(classify_power(0x000F, PBT_APMSUSPEND_ID), None);
    }

    #[test]
    fn an_app_hidden_or_left_for_the_desktop_is_not_in_front() {
        assert!(in_sight(true, true, false) && in_sight(true, false, true));
        assert!(!in_sight(false, true, false) && !in_sight(true, false, false));
    }

    #[test]
    fn app_key_prefers_the_app_id() {
        assert_eq!(app_key("Contoh.App!Main", r"C:\x\Contoh.exe", "W").as_deref(), Some("Contoh.App!Main"));
        assert_eq!(app_key("", r"C:\x\EXCEL.EXE", "XLMAIN").as_deref(), Some("excel.exe"));
        assert_eq!(app_key("Contoh.App", r"C:\x\ApplicationFrameHost.exe", "W").as_deref(), Some("Contoh.App"));
        assert_eq!(app_key("", r"C:\x\ApplicationFrameHost.exe", "W"), None);
        assert_eq!(app_key("", r"C:\x\msedgewebview2.exe", "W"), None);
        assert_eq!(app_key("", "", "W"), None);
    }

    #[test]
    fn shell_windows_cannot_be_linked() {
        for exe in ["StartMenuExperienceHost.exe", "SearchHost.exe", "ShellExperienceHost.exe", "LockApp.exe"] {
            assert_eq!(app_key("Some.Id", exe, "W"), None, "{exe}");
        }
        assert_eq!(app_key("Microsoft.Windows.Explorer", "explorer.exe", "Progman"), None);
        assert_eq!(app_key("", r"C:\Windows\explorer.exe", "CabinetWClass").as_deref(), Some("explorer.exe"));
    }

    #[test]
    fn app_name_is_never_a_raw_id() {
        let name = |found: &str, key: &str, exe: &str| app_name(Some(found.into()), key, exe);
        assert_eq!(name("Kantor Contoh - Basecamp", "Id.Basecamp", "msedge.exe"), "Kantor Contoh - Basecamp");
        assert_eq!(name("Excel", "Microsoft.Office.EXCEL.EXE.15", r"C:\x\EXCEL.EXE"), "Excel");
        assert_eq!(name("WhatsApp.Root", "x.WhatsApp!App", r"C:\x\WhatsApp.Root.exe"), "WhatsApp");
        assert_eq!(name("x.App!Main", "x", "contoh.exe"), "Contoh");
        assert_eq!(name("", "contoh.exe", "contoh.exe"), "Contoh");
        assert_eq!(app_name(None, "contoh.exe", r"C:\x\contoh.exe"), "Contoh");
    }

    #[test]
    fn classifies_display_dpi_and_workarea_changes() {
        assert!(is_display_change(WM_DISPLAYCHANGE_ID, 0));
        assert!(is_display_change(WM_DISPLAYCHANGE_ID, 32));
        assert!(is_display_change(WM_DPICHANGED_ID, 0));
        assert!(is_display_change(WM_DPICHANGED_ID, 0x0078_0078));
        assert!(is_display_change(WM_SETTINGCHANGE_ID, SPI_SETWORKAREA_ID));
        assert!(!is_display_change(WM_SETTINGCHANGE_ID, 0));
        assert!(!is_display_change(WM_POWERBROADCAST_ID, SPI_SETWORKAREA_ID));
    }
}
