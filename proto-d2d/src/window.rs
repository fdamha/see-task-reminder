//! Win32 popup window: no activate, no redirection bitmap, tool window, topmost.
use std::cell::RefCell;
use std::sync::OnceLock;

use windows::core::{Error, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, MonitorFromPoint, ScreenToClient, SetWindowRgn, ValidateRect,
    MONITOR_DEFAULTTOPRIMARY, RGN_OR,
};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetWindowLongPtrW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowsHookExW,
    UnhookWindowsHookEx, GWL_EXSTYLE, HHOOK, LWA_ALPHA, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_RBUTTONDOWN,
    WS_EX_LAYERED, WS_EX_TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_APPS, VK_CONTROL, VK_DELETE, VK_F10, VK_NEXT, VK_PRIOR, VK_S, VK_SHIFT,
    VK_DOWN, VK_ESCAPE, VK_LBUTTON, VK_LEFT, VK_MBUTTON, VK_RBUTTON, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_CHAR,
    GetCursorPos, GetWindowRect, GetWindowThreadProcessId, KillTimer, SetTimer, WindowFromPoint,
    WM_MOUSEHWHEEL, WM_TIMER, CreateWindowExW, DefWindowProcW, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW,
    ShowWindow, SystemParametersInfoW, IDC_ARROW, MA_NOACTIVATE, SPI_GETWORKAREA,
    SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_APP, WM_DESTROY, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL, WM_PAINT, WM_SETTINGCHANGE,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER, WM_ACTIVATE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_HOTKEY, WM_KEYDOWN, WM_SYSKEYDOWN, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE,
};

use crate::features::Key;
use crate::system::{self, Power};
use crate::{tray, ui};

/// PageUp / PageDown arrive as these characters: only the calendar reads them.
pub const PAGE_UP: char = '\u{1e}';
pub const PAGE_DOWN: char = '\u{1f}';

/// Window class name; ukur.ps1 finds the window by it.
pub const CLASS: &str = "SeeProtoD2D";

const WM_TOGGLE: u32 = WM_APP + 1;
/// Posted by the sync worker: new data is waiting.
const WM_DATA: u32 = WM_APP + 2;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Posted by a second instance: open the panel.
pub const WM_OPEN: u32 = WM_APP + 4;
const WM_UPDATE: u32 = WM_APP + 5;
/// Posted by the mouse hook: a button went down somewhere, screen pixels.
const WM_ANY_PRESS: u32 = WM_APP + 6;

#[derive(Clone, Copy)]
pub enum UpdateNote {
    /// The daily check found a newer version.
    Available,
    /// The installer is running: end the process.
    Quit,
}
/// Timer ids: 30 ms watch (open panel / hovered notch) and 2 s focus-mode poll.
const WATCH_TIMER: usize = 1;
const FOCUS_TIMER: usize = 2;
const DELETE_TIMER: usize = 3;
const TIP_TIMER: usize = 4;
const EXPIRE_TIMER: usize = 5;
const BREATH_TIMER: usize = 6;
/// Frame step of the breathing glow: slow light needs no more.
const BREATH_MS: u32 = 66;
const TIP_DELAY_MS: u32 = 500;
/// How long a delete / a check can be undone.
pub const UNDO_DELETE_MS: u32 = 4000;
pub const UNDO_DONE_MS: u32 = 3000;

/// Physical pixels.
pub struct Placement { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub scale: f32, pub panel_h: f32, pub notch_y: f32 }

pub enum Event {
    Click { x: i32, y: i32 },
    /// Left button went down, client pixels.
    Press { x: i32, y: i32 },
    /// A button went down anywhere on screen (only while `press_watch` is on), client pixels.
    AnyPress { x: i32, y: i32 },
    /// Alt+Shift+N.
    Capture,
    /// Right button released, client pixels.
    RClick { x: i32, y: i32 },
    /// Pointer moved, client pixels.
    Move { x: i32, y: i32 },
    /// Pointer left the window.
    Leave,
    /// Wheel rotation in notches; positive = away from the user (scroll up).
    Wheel { notches: f32, y: i32 },
    /// WM_APP + 1, posted by the measurement script.
    Toggle,
    Paint,
    /// From the updater thread.
    Update(UpdateNote),
    /// The sync worker sent an update.
    Data,
    /// The inline editor finished.
    EditDone { commit: bool, enter: bool },
    /// The quick-add draft text changed.
    EditChanged,
    /// A key the quick-add box hands to its open category list.
    SuggestKey(Key),
    /// A navigation key while the panel has focus.
    Key(Key),
    /// Ctrl+Z while the panel has focus.
    Undo,
    /// The undo window of a delete ran out.
    DeleteDue,
    /// The pointer rested on something long enough for its tooltip.
    TipDue,
    /// Something shown for a limited time ran out.
    Expired,
    /// Next step of the breathing glow.
    Breath,
    /// Watch timer while the panel is open (auto-hide).
    Tick,
    /// Horizontal wheel/touchpad; positive = right.
    HWheel { notches: f32 },
    Char(char),
    /// 2 s poll for fullscreen / manual focus-mode expiry.
    FocusPoll,
    Power(Power),
    /// Monitor, resolution, DPI or work area changed.
    Display,
    Tray(tray::TrayClick),
    /// Explorer restarted: the tray icon is gone.
    TaskbarCreated,
    Hotkey,
    /// A second instance asked us to show up.
    Open,
    Escape,
    /// Our window stopped being the active one.
    Deactivate,
}

static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

pub fn push_event(hwnd: HWND, event: Event) {
    EVENTS.with(|q| q.borrow_mut().push(event));
    // Wake GetMessageW if this message arrived via SendMessage instead of the queue.
    // SAFETY: hwnd is a valid window handle on this thread; WM_NULL is a no-op wake message.
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

/// Make the process per-monitor-v2 DPI aware, then place the window flush to the
/// right edge of the primary work area, vertically centered.
/// Size = ui::WIN_W x ui::PANEL_H scaled, height clamped to the work area.
/// `zoom` (1.0 = 100 %) enlarges the whole panel on top of the monitor DPI.
/// `ratio` = where the notch centre sits, 0 (top) to 1 (bottom) of the work area.
pub fn placement(zoom: f32, ratio: f64) -> Placement {
    // SAFETY: sets process-wide DPI awareness before any window is created.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
    // SAFETY: MonitorFromPoint returns a valid handle to the primary monitor; out-pointers are valid.
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
    }
    let scale = if dpi_x > 0 { dpi_x as f32 / 96.0 } else { 1.0 } * zoom;

    let mut work = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes a RECT into the provided pointer.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut work as *mut RECT).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }

    let w = (ui::WIN_W * scale).round() as i32;
    let work_h = (work.bottom - work.top).max(1);
    // tall enough for the longest list; the panel itself is drawn shorter
    let h = ((work_h as f32 * 0.8) as i32).max((ui::MIN_H * scale).round() as i32).min(work_h);
    let x = work.right - w;
    // the window never leaves the work area (the panel would be cut off): near the top or
    // bottom the notch sits off-centre inside it instead
    let (y, notch_y) = vertical(work.top, work.bottom, h, ratio, scale);

    Placement { x, y, w, h, scale, panel_h: h as f32 / scale, notch_y }
}

/// (window top in pixels, notch top inside the window in DIPs) for a window `h` pixels tall.
fn vertical(top: i32, bottom: i32, h: i32, ratio: f64, scale: f32) -> (i32, f32) {
    let work_h = (bottom - top).max(1);
    let half = ((ui::NOTCH_H * scale) as i32 / 2).min(work_h / 2);
    let centre = (top + (work_h as f64 * ratio) as i32).clamp(top + half, bottom - half);
    let y = (centre - h / 2).min(bottom - h).max(top);
    let notch_y = (centre - y) as f32 / scale - ui::NOTCH_H * 0.5;
    (y, notch_y.clamp(0.0, (h as f32 / scale - ui::NOTCH_H).max(0.0)))
}

pub fn create(p: &Placement) -> Result<HWND> {
    // SAFETY: None returns the module handle of the current executable.
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
    let class_name = HSTRING::from(CLASS);
    let class_ptr = PCWSTR::from_raw(class_name.as_ptr());

    // SAFETY: IDC_ARROW is a valid standard cursor resource.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW)? };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinstance,
        hCursor: cursor,
        lpszClassName: class_ptr,
        ..Default::default()
    };

    // SAFETY: wc is properly initialized and class_name stays alive for this call.
    if unsafe { RegisterClassExW(&wc) } == 0 {
        return Err(Error::from_thread());
    }

    // layered so that `click_through` can hand clicks to other programs
    let ex_style =
        WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    // SAFETY: class was just registered and class_name is alive; no extra userdata is passed.
    unsafe {
        let hwnd = CreateWindowExW(
            ex_style,
            class_ptr,
            PCWSTR::null(),
            WS_POPUP,
            p.x,
            p.y,
            p.w,
            p.h,
            None,
            None,
            Some(hinstance),
            None,
        )?;
        // a layered window stays invisible until its alpha is set
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        Ok(hwnd)
    }
}

pub fn is_click_through(hwnd: HWND) -> bool {
    // SAFETY: hwnd is our window.
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 }
}

/// Hand every click to whatever is behind, without changing what is drawn. `true` = it changed.
pub fn click_through(hwnd: HWND, on: bool) -> bool {
    if is_click_through(hwnd) == on {
        return false;
    }
    // SAFETY: hwnd is our window; only the transparent bit is flipped.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (style ^ WS_EX_TRANSPARENT.0) as isize);
    }
    true
}

thread_local! {
    static PRESS_HOOK: std::cell::Cell<(HHOOK, HWND)> = Default::default();
}

unsafe extern "system" fn press_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // the right button too: it is the main one when the buttons are swapped
    if code >= 0 && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
        // SAFETY: for WH_MOUSE_LL lparam points at an MSLLHOOKSTRUCT.
        let pt = unsafe { (*(lparam.0 as *const MSLLHOOKSTRUCT)).pt };
        let at = ((pt.y as u32 & 0xFFFF) << 16 | pt.x as u32 & 0xFFFF) as isize;
        // SAFETY: posting to our own window.
        let _ = unsafe { PostMessageW(Some(PRESS_HOOK.get().1), WM_ANY_PRESS, WPARAM(0), LPARAM(at)) };
    }
    // SAFETY: passes the event on unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Report every button press on screen, however short. On only while a card is pinned.
pub fn press_watch(hwnd: HWND, on: bool) {
    let (hook, _) = PRESS_HOOK.get();
    if on == !hook.is_invalid() {
        return;
    }
    // SAFETY: the hook runs on this thread's message loop and is removed by the same thread.
    unsafe {
        if on {
            let module = GetModuleHandleW(None).ok().map(Into::into);
            if let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(press_hook), module, 0) {
                PRESS_HOOK.set((hook, hwnd));
            }
        } else {
            let _ = UnhookWindowsHookEx(hook);
            PRESS_HOOK.set(Default::default());
        }
    }
}

pub fn show(hwnd: HWND) {
    // SAFETY: hwnd is a valid window created by create().
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// SetWindowRgn with the union of `rects` (window coordinates).
pub fn set_region(hwnd: HWND, rects: &[RECT]) {
    // SAFETY: CreateRectRgn returns a new region owned by this function.
    let region = unsafe { CreateRectRgn(0, 0, 0, 0) };
    if region.is_invalid() {
        return;
    }

    for r in rects {
        // SAFETY: temporary region is combined into `region` and then deleted.
        unsafe {
            let part = CreateRectRgn(r.left, r.top, r.right, r.bottom);
            if !part.is_invalid() {
                CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
                let _ = DeleteObject(part.into());
            }
        }
    }

    // SAFETY: SetWindowRgn takes ownership of `region` on success; delete it only on failure.
    if unsafe { SetWindowRgn(hwnd, Some(region), true) } == 0 {
        // SAFETY: SetWindowRgn failed, so we still own `region`.
        unsafe {
            let _ = DeleteObject(region.into());
        }
    }
}

/// Wake the UI thread from another thread. `hwnd` is HWND.0 as isize.
pub fn post_data(hwnd: isize) {
    // SAFETY: posting to a stale handle only fails.
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_DATA, WPARAM(0), LPARAM(0));
    }
}

/// Tell the UI thread something from the updater thread.
pub fn post_update(hwnd: isize, note: UpdateNote) {
    // SAFETY: posting to a stale handle only fails.
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_UPDATE, WPARAM(note as usize), LPARAM(0));
    }
}

/// Move to a new placement after a display change.
pub fn place(hwnd: HWND, p: &Placement) {
    // SAFETY: hwnd is our window.
    unsafe {
        let _ = SetWindowPos(hwnd, None, p.x, p.y, p.w, p.h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Start the focus-mode poll; it runs for the life of the window.
pub fn start_focus_poll(hwnd: HWND) {
    // SAFETY: hwnd is our window; the timer dies with it.
    unsafe {
        SetTimer(Some(hwnd), FOCUS_TIMER, 2000, None);
    }
}

/// Start or stop the breathing glow.
pub fn breath_timer(hwnd: HWND, on: bool) {
    // SAFETY: hwnd is our window; timer id 6 is only used here.
    unsafe {
        if on {
            SetTimer(Some(hwnd), BREATH_TIMER, BREATH_MS, None);
        } else {
            let _ = KillTimer(Some(hwnd), BREATH_TIMER);
        }
    }
}

/// (Re)start the undo countdown, or cancel it.
pub fn undo_timer(hwnd: HWND, ms: Option<u32>) {
    // SAFETY: hwnd is our window; timer id 3 is only used here.
    unsafe {
        if let Some(ms) = ms {
            SetTimer(Some(hwnd), DELETE_TIMER, ms, None);
        } else {
            let _ = KillTimer(Some(hwnd), DELETE_TIMER);
        }
    }
}

/// (Re)arm the redraw that removes something shown for a limited time.
pub fn expire_timer(hwnd: HWND, ms: u32) {
    // SAFETY: hwnd is our window; timer id 5 is only used here.
    unsafe {
        SetTimer(Some(hwnd), EXPIRE_TIMER, ms, None);
    }
}

/// (Re)start the tooltip delay, or cancel it.
pub fn tip_timer(hwnd: HWND, on: bool) {
    // SAFETY: hwnd is our window; timer id 4 is only used here.
    unsafe {
        if on {
            SetTimer(Some(hwnd), TIP_TIMER, TIP_DELAY_MS, None);
        } else {
            let _ = KillTimer(Some(hwnd), TIP_TIMER);
        }
    }
}

/// Start or stop the 30 ms auto-hide watch (runs only while the panel is open).
pub fn watch(hwnd: HWND, on: bool) {
    // SAFETY: hwnd is our window; timer id 1 is only used here.
    unsafe {
        if on {
            SetTimer(Some(hwnd), WATCH_TIMER, 30, None);
        } else {
            let _ = KillTimer(Some(hwnd), WATCH_TIMER);
        }
    }
}

/// (cursor over the window, a mouse button held) right now.
/// Screen y of the cursor and the notch ratio it stands for.
pub fn cursor_ratio() -> Option<(i32, f64)> {
    let mut pt = POINT::default();
    let mut work = RECT::default();
    // SAFETY: both out-pointers are valid.
    unsafe {
        GetCursorPos(&mut pt).ok()?;
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut work as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
    }
    Some((pt.y, ((pt.y - work.top) as f64 / (work.bottom - work.top).max(1) as f64).clamp(0.0, 1.0)))
}

/// The cursor in client pixels of `hwnd`.
pub fn cursor_client(hwnd: HWND) -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    // SAFETY: the out-pointer is valid.
    unsafe {
        GetCursorPos(&mut pt).ok()?;
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    Some((pt.x, pt.y))
}

pub fn escape_down() -> bool {
    // SAFETY: plain key state query; 0x1B = VK_ESCAPE.
    unsafe { GetAsyncKeyState(0x1B) < 0 }
}

pub fn left_down() -> bool {
    // SAFETY: plain key state query.
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 }
}

pub fn pointer_state(hwnd: HWND, panel: (i32, i32)) -> (bool, bool) {
    let mut pt = POINT::default();
    // SAFETY: out-pointer is valid; the other calls have no preconditions.
    unsafe {
        let inside = GetCursorPos(&mut pt).is_ok() && {
            let under = WindowFromPoint(pt);
            let mut pid = 0;
            GetWindowThreadProcessId(under, Some(&mut pid));
            // the panel itself or the title editor, or the 10 px gap beside the panel
            let mut r = RECT::default();
            pid == GetCurrentProcessId()
                || (GetWindowRect(hwnd, &mut r).is_ok()
                    && pt.x >= r.right - (r.right - r.left) / 30 && pt.x < r.right
                    && pt.y >= r.top + panel.0 && pt.y < r.top + panel.1)
        };
        let down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .iter()
            .any(|k| GetAsyncKeyState(k.0 as i32) < 0);
        (inside, down)
    }
}

/// Drain events queued by the window procedure.
pub fn take_events() -> Vec<Event> {
    EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            // SAFETY: hwnd is this window; released on button up.
            unsafe { SetCapture(hwnd) };
            push_event(hwnd, Event::Press { x, y });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            // SAFETY: no preconditions.
            let _ = unsafe { ReleaseCapture() };
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            push_event(hwnd, Event::Click { x, y });
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_RBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            push_event(hwnd, Event::RClick { x, y });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: tme is initialized with its size and a valid hwnd on this thread.
            unsafe {
                let _ = TrackMouseEvent(&mut tme);
            }
            push_event(hwnd, Event::Move { x, y });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            push_event(hwnd, Event::Leave);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
            // wheel messages carry screen coordinates
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            // SAFETY: hwnd is this window and pt is a valid out-pointer.
            unsafe {
                let _ = ScreenToClient(hwnd, &mut pt);
            }
            push_event(hwnd, Event::Wheel { notches: delta / 120.0, y: pt.y });
            LRESULT(0)
        }
        WM_TIMER => {
            push_event(hwnd, match wparam.0 {
                FOCUS_TIMER => Event::FocusPoll,
                DELETE_TIMER => Event::DeleteDue,
                TIP_TIMER => Event::TipDue,
                BREATH_TIMER => Event::Breath,
                EXPIRE_TIMER => {
                    // SAFETY: one-shot; hwnd is this window.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), EXPIRE_TIMER);
                    }
                    Event::Expired
                }
                _ => Event::Tick,
            });
            LRESULT(0)
        }
        WM_MOUSEHWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
            push_event(hwnd, Event::HWheel { notches: delta / 120.0 });
            LRESULT(0)
        }
        WM_DATA => {
            push_event(hwnd, Event::Data);
            LRESULT(0)
        }
        WM_TOGGLE => {
            push_event(hwnd, Event::Toggle);
            LRESULT(0)
        }
        WM_PAINT => {
            // SAFETY: ValidateRect clears the update region so WM_PAINT does not re-fire continuously.
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            push_event(hwnd, Event::Paint);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        // Windows light/dark switch: repaint and re-read the theme.
        WM_SETTINGCHANGE => {
            push_event(hwnd, if system::is_display_change(msg, wparam.0) { Event::Display } else { Event::Paint });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            push_event(hwnd, Event::Display);
            LRESULT(0)
        }
        WM_POWERBROADCAST | WM_WTSSESSION_CHANGE => {
            if let Some(p) = system::classify_power(msg, wparam.0) {
                push_event(hwnd, Event::Power(p));
            }
            LRESULT(1)
        }
        tray::WM_TRAY => {
            if let Some(click) = tray::classify(lparam.0) {
                push_event(hwnd, Event::Tray(click));
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            push_event(hwnd, if wparam.0 == system::CAPTURE_HOTKEY_ID as usize { Event::Capture } else { Event::Hotkey });
            LRESULT(0)
        }
        WM_UPDATE => {
            let note = if wparam.0 == UpdateNote::Quit as usize { UpdateNote::Quit } else { UpdateNote::Available };
            push_event(hwnd, Event::Update(note));
            LRESULT(0)
        }
        WM_ANY_PRESS => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            // SAFETY: hwnd is this window and pt is a valid out-pointer.
            unsafe {
                let _ = ScreenToClient(hwnd, &mut pt);
            }
            push_event(hwnd, Event::AnyPress { x: pt.x, y: pt.y });
            LRESULT(0)
        }
        WM_OPEN => {
            push_event(hwnd, Event::Open);
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
            // a held Esc that closed the text box must not go on to close the panel
            if lparam.0 & (1 << 30) == 0 {
                push_event(hwnd, Event::Escape);
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wparam.0 as u32) {
                push_event(hwnd, Event::Char(c));
            }
            LRESULT(0)
        }
        // Shift+F10 is a system key; the others (Alt+F4...) keep their default handling
        // SAFETY: GetKeyState has no preconditions.
        WM_SYSKEYDOWN if wparam.0 == VK_F10.0 as usize && unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 => {
            if lparam.0 & (1 << 30) == 0 {
                push_event(hwnd, Event::Key(Key::Menu));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            // bit 30: auto-repeat. Only the arrows may repeat.
            let repeat = lparam.0 & (1 << 30) != 0;
            // SAFETY: GetKeyState has no preconditions.
            let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            let key = match VIRTUAL_KEY(wparam.0 as u16) {
                VK_LEFT => Some(Key::Left),
                VK_RIGHT => Some(Key::Right),
                VK_UP => Some(Key::Up),
                VK_DOWN => Some(Key::Down),
                VK_SPACE if !repeat => Some(Key::Space),
                VK_RETURN if !repeat => Some(Key::Enter),
                VK_DELETE if !repeat => Some(Key::Delete),
                VK_TAB => Some(Key::Down),
                VK_APPS if !repeat => Some(Key::Menu),
                VK_S if !ctrl && !repeat => Some(Key::Star),
                VK_PRIOR => {
                    push_event(hwnd, Event::Char(PAGE_UP));
                    None
                }
                VK_NEXT => {
                    push_event(hwnd, Event::Char(PAGE_DOWN));
                    None
                }
                VK_Z if ctrl && !repeat => {
                    push_event(hwnd, Event::Undo);
                    None
                }
                _ => None,
            };
            if let Some(key) = key {
                push_event(hwnd, Event::Key(key));
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if wparam.0 & 0xFFFF == 0 {
                push_event(hwnd, Event::Deactivate);
            }
            // SAFETY: default activation handling.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ if msg == *TASKBAR_CREATED.get_or_init(tray::taskbar_created_msg) => {
            push_event(hwnd, Event::TaskbarCreated);
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: signals the thread's message loop to exit.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: forwards all unhandled messages to the default window procedure.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_stays_in_the_work_area() {
        // 1040 px work area at 125 %, window 80 % of it
        for ratio in [0.0, 0.5, 1.0] {
            let (y, notch) = vertical(0, 1040, 832, ratio, 1.25);
            assert!(y >= 0 && y + 832 <= 1040, "{ratio}: {y}");
            let notch_px = y as f32 + notch * 1.25;
            assert!(notch_px >= -1.0 && notch_px + ui::NOTCH_H * 1.25 <= 1041.0, "{ratio}: {notch_px}");
        }
        assert_eq!(vertical(0, 1040, 832, 1.0, 1.25).0, 208);
    }
}
