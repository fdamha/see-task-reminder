//! Win32 popup window: no activate, no redirection bitmap, tool window, topmost.
use std::cell::RefCell;

use windows::core::{Error, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, MonitorFromPoint, SetWindowRgn, ValidateRect,
    MONITOR_DEFAULTTOPRIMARY, RGN_OR,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW,
    ShowWindow, SystemParametersInfoW, IDC_ARROW, MA_NOACTIVATE, SPI_GETWORKAREA,
    SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_APP, WM_DESTROY, WM_ERASEBKGND,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use crate::ui;

/// Window class name; ukur.ps1 finds the window by it.
pub const CLASS: &str = "SeeProtoD2D";

const WM_TOGGLE: u32 = WM_APP + 1;
/// Posted by the sync worker: new data is waiting.
const WM_DATA: u32 = WM_APP + 2;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Physical pixels.
pub struct Placement { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub scale: f32 }

pub enum Event {
    Click { x: i32, y: i32 },
    /// Pointer moved, client pixels.
    Move { x: i32, y: i32 },
    /// Pointer left the window.
    Leave,
    /// Wheel rotation in notches; positive = away from the user (scroll up).
    Wheel { notches: f32 },
    /// WM_APP + 1, posted by the measurement script.
    Toggle,
    Paint,
    /// The sync worker sent an update.
    Data,
    /// The inline editor finished.
    EditDone { commit: bool },
    Quit,
}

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
pub fn placement() -> Placement {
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
    let scale = if dpi_x > 0 { dpi_x as f32 / 96.0 } else { 1.0 };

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
    let h = ((ui::PANEL_H * scale).round() as i32).min(work_h);
    let x = work.right - w;
    let y = work.top + (work_h - h) / 2;

    Placement { x, y, w, h, scale }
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

    let ex_style =
        WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    // SAFETY: class was just registered and class_name is alive; no extra userdata is passed.
    unsafe {
        CreateWindowExW(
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
        )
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
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            push_event(hwnd, Event::Click { x, y });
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
            push_event(hwnd, Event::Wheel { notches: delta / 120.0 });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            push_event(hwnd, Event::Quit);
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
            push_event(hwnd, Event::Paint);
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
