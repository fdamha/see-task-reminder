//! System tray icon and context menu (Shell_NotifyIconW, TrackPopupMenu).

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFY_ICON_MESSAGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu, FindWindowW, GetCursorPos,
    LoadIconW, PostMessageW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, HICON,
    IDI_APPLICATION, LR_DEFAULTCOLOR, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, SM_CXSMICON,
};

pub const WM_TRAY: u32 = WM_APP + 3;

const ICON_ID: u32 = 1;
const TIP: &str = "See";
const ICON_BYTES: &[u8] = include_bytes!("../see.ico");

const ID_TOGGLE: usize = 1;
const ID_FOCUS_1H: usize = 2;
const ID_FOCUS_INDEF: usize = 3;
const ID_SYNC: usize = 4;
const ID_LOGIN: usize = 5;
const ID_QUIT: usize = 6;
const ID_AUTOSTART: usize = 7;
const ID_RESET_NOTCH: usize = 8;
const ID_UPDATE: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayCmd {
    Toggle,
    Focus1h,
    FocusIndefinite,
    Sync,
    Login,
    Autostart,
    ResetNotch,
    CheckUpdate,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayClick {
    Left,
    Menu,
    /// The notification itself was clicked.
    Notice,
}

/// Classify the default tray callback lparam (without NIM_SETVERSION).
pub fn classify(lparam: isize) -> Option<TrayClick> {
    match (lparam as u32) & 0xFFFF {
        WM_LBUTTONUP => Some(TrayClick::Left),
        WM_RBUTTONUP => Some(TrayClick::Menu),
        // NIN_BALLOONUSERCLICK (WM_USER + 5)
        0x0405 => Some(TrayClick::Notice),
        _ => None,
    }
}

pub fn taskbar_created_msg() -> u32 {
    // SAFETY: literal UTF-16 string is valid and null-terminated.
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

/// The image in an .ico for a wanted pixel size: the smallest one that is at least that big,
/// else the biggest.
fn pick_image(ico: &[u8], want: u32) -> Option<(u32, &[u8])> {
    if ico.len() < 6 || ico[0..4] != [0, 0, 1, 0] {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    (0..count)
        .filter_map(|i| {
            let entry = ico.get(6 + i * 16..22 + i * 16)?;
            let w = if entry[0] == 0 { 256u32 } else { entry[0] as u32 };
            let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            let off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
            Some((w, ico.get(off..off.checked_add(size)?)?))
        })
        .min_by_key(|&(w, _)| (w < want, w.abs_diff(want)))
}

/// Small-icon size of the taskbar that shows the tray, at its current DPI.
fn tray_icon_size() -> u32 {
    // SAFETY: a literal class name; a missing window yields an error and the system DPI is used.
    let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
    // SAFETY: an invalid window only makes GetDpiForWindow return 0.
    let mut dpi = unsafe { GetDpiForWindow(taskbar) };
    if dpi == 0 {
        // SAFETY: no preconditions.
        dpi = unsafe { GetDpiForSystem() };
    }
    // SAFETY: no preconditions.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    if size > 0 { size as u32 } else { 16 }
}

fn load_icon() -> (HICON, bool) {
    let want = tray_icon_size();
    if let Some((_, image)) = pick_image(ICON_BYTES, want) {
        let px = want as i32;
        // SAFETY: image points to valid in-memory PNG icon bytes inside ICON_BYTES.
        if let Ok(h) = unsafe { CreateIconFromResourceEx(image, true, 0x0003_0000, px, px, LR_DEFAULTCOLOR) } {
            return (h, true);
        }
    }
    // SAFETY: IDI_APPLICATION is a built-in system icon; None selects system resources.
    let fallback = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    (fallback, false)
}

fn notify(hwnd: HWND, icon: HICON, msg: NOTIFY_ICON_MESSAGE) -> bool {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    for (dst, src) in nid.szTip.iter_mut().zip(TIP.encode_utf16()) {
        *dst = src;
    }
    // SAFETY: nid is initialized with valid cbSize, hwnd, icon handle, and null-terminated szTip.
    unsafe { Shell_NotifyIconW(msg, &nid) }.as_bool()
}

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    owns_icon: bool,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Option<Tray> {
        let (icon, owns_icon) = load_icon();
        if icon.is_invalid() {
            return None;
        }
        if notify(hwnd, icon, NIM_ADD) {
            Some(Tray { hwnd, icon, owns_icon })
        } else {
            if owns_icon {
                // SAFETY: icon was created by CreateIconFromResourceEx and is no longer referenced.
                unsafe {
                    let _ = DestroyIcon(icon);
                }
            }
            None
        }
    }

    /// Re-register the tray icon after Explorer broadcasts TaskbarCreated.
    /// Explorer also sends it when the taskbar's DPI changes, so the icon is loaded again.
    pub fn re_add(&mut self) {
        let (icon, owns_icon) = load_icon();
        if !icon.is_invalid() {
            if self.owns_icon {
                // SAFETY: the old icon was created by us; the new one replaces it below.
                unsafe {
                    let _ = DestroyIcon(self.icon);
                }
            }
            (self.icon, self.owns_icon) = (icon, owns_icon);
        }
        notify(self.hwnd, self.icon, NIM_MODIFY);
        notify(self.hwnd, self.icon, NIM_ADD);
    }

    /// Short Windows notification from the tray icon.
    pub fn balloon(&self, text: &str) {
        self.show_balloon(text, Default::default());
    }

    /// The same without the Windows sound: the caller plays its own, or none.
    pub fn silent_balloon(&self, text: &str) {
        self.show_balloon(text, NIIF_NOSOUND);
    }

    fn show_balloon(&self, text: &str, info_flags: NOTIFY_ICON_INFOTIP_FLAGS) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ICON_ID,
            uFlags: NIF_INFO,
            dwInfoFlags: info_flags,
            ..Default::default()
        };
        // one unit short of each buffer keeps the terminating NUL
        let (title, info) = (nid.szInfoTitle.len() - 1, nid.szInfo.len() - 1);
        for (dst, src) in nid.szInfoTitle[..title].iter_mut().zip("See".encode_utf16()) {
            *dst = src;
        }
        for (dst, src) in nid.szInfo[..info].iter_mut().zip(text.encode_utf16()) {
            *dst = src;
        }
        // SAFETY: nid has a valid cbSize, hwnd and null-terminated strings.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        notify(self.hwnd, self.icon, NIM_DELETE);
        if self.owns_icon {
            // SAFETY: icon was created by CreateIconFromResourceEx and removed from the tray.
            unsafe {
                let _ = DestroyIcon(self.icon);
            }
        }
    }
}

pub fn menu(hwnd: HWND, hour_checked: bool, indefinite_checked: bool) -> Option<TrayCmd> {
    // SAFETY: CreatePopupMenu has no preconditions.
    let hmenu = unsafe { CreatePopupMenu() }.ok()?;
    // SAFETY: CreatePopupMenu has no preconditions.
    let sub = unsafe { CreatePopupMenu() }.ok();

    // Centang dibaca dari registry setiap menu dibuka, bukan dari state app.
    let fa = if crate::autostart::is_enabled() { MF_STRING | MF_CHECKED } else { MF_STRING };

    // SAFETY: menu handles and static wide string literals remain valid for the duration of these calls.
    unsafe {
        let _ = AppendMenuW(hmenu, MF_STRING, ID_TOGGLE, w!("Buka/Tutup Panel\tAlt+Shift+Y"));
        if let Some(sub) = sub {
            let f1 = if hour_checked { MF_STRING | MF_CHECKED } else { MF_STRING };
            let fi = if indefinite_checked { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(sub, f1, ID_FOCUS_1H, w!("1 jam"));
            let _ = AppendMenuW(sub, fi, ID_FOCUS_INDEF, w!("Sampai dimatikan"));
            if AppendMenuW(hmenu, MF_POPUP, sub.0 as usize, w!("Mode Fokus")).is_err() {
                let _ = DestroyMenu(sub);
            }
        }
        let _ = AppendMenuW(hmenu, MF_STRING, ID_SYNC, w!("Sinkron Sekarang"));
        let _ = AppendMenuW(hmenu, MF_STRING, ID_LOGIN, w!("Login Ulang Google"));
        let _ = AppendMenuW(hmenu, fa, ID_AUTOSTART, w!("Jalankan saat Windows dimulai"));
        let _ = AppendMenuW(hmenu, MF_STRING, ID_RESET_NOTCH, w!("Reset posisi notch"));
        let update = windows::core::HSTRING::from(format!("Cek Update (v{})", crate::update::VERSION));
        let _ = AppendMenuW(hmenu, MF_STRING, ID_UPDATE, &update);
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, windows::core::PCWSTR::null());
        let _ = AppendMenuW(hmenu, MF_STRING, ID_QUIT, w!("Keluar"));
    }

    let mut pt = POINT::default();
    // SAFETY: pt is a valid mutable stack variable; SetForegroundWindow/TrackPopupMenu/PostMessageW
    // follow the standard Win32 tray menu dismissal pattern on the owning hwnd.
    let cmd = unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let res = TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);
        res.0 as usize
    };

    match cmd {
        ID_TOGGLE => Some(TrayCmd::Toggle),
        ID_FOCUS_1H => Some(TrayCmd::Focus1h),
        ID_FOCUS_INDEF => Some(TrayCmd::FocusIndefinite),
        ID_SYNC => Some(TrayCmd::Sync),
        ID_LOGIN => Some(TrayCmd::Login),
        ID_AUTOSTART => Some(TrayCmd::Autostart),
        ID_RESET_NOTCH => Some(TrayCmd::ResetNotch),
        ID_UPDATE => Some(TrayCmd::CheckUpdate),
        ID_QUIT => Some(TrayCmd::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_picks_the_image_for_the_dpi() {
        for (want, got) in [(16, 16), (20, 20), (24, 24), (28, 32), (32, 32), (40, 40), (512, 256)] {
            assert_eq!(pick_image(ICON_BYTES, want).map(|(w, _)| w), Some(got), "{want} px");
        }
    }
}
