//! System tray icon and context menu (Shell_NotifyIconW, TrackPopupMenu).

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, NOTIFY_ICON_MESSAGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    LoadIconW, PostMessageW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, HICON,
    IDI_APPLICATION, LR_DEFAULTCOLOR, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
};

pub const WM_TRAY: u32 = WM_APP + 3;

const ICON_ID: u32 = 1;
const TIP: &str = "See Task Reminder (native)";
const ICON_BYTES: &[u8] = include_bytes!("../../src-tauri/icons/icon.ico");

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
}

/// Classify the default tray callback lparam (without NIM_SETVERSION).
pub fn classify(lparam: isize) -> Option<TrayClick> {
    match (lparam as u32) & 0xFFFF {
        WM_LBUTTONUP => Some(TrayClick::Left),
        WM_RBUTTONUP => Some(TrayClick::Menu),
        _ => None,
    }
}

pub fn taskbar_created_msg() -> u32 {
    // SAFETY: literal UTF-16 string is valid and null-terminated.
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

fn load_icon() -> (HICON, bool) {
    if ICON_BYTES.len() >= 6 && ICON_BYTES[0..4] == [0, 0, 1, 0] {
        let count = u16::from_le_bytes([ICON_BYTES[4], ICON_BYTES[5]]) as usize;
        let mut best: Option<(u32, &[u8])> = None;
        for i in 0..count {
            let base = 6 + i * 16;
            let Some(entry) = ICON_BYTES.get(base..base + 16) else { break };
            let w = if entry[0] == 0 { 256u32 } else { entry[0] as u32 };
            let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            let off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
            let Some(end) = off.checked_add(size) else { continue };
            let Some(slice) = ICON_BYTES.get(off..end) else { continue };
            let dist = w.abs_diff(32);
            if best.map_or(true, |(d, _)| dist < d) {
                best = Some((dist, slice));
            }
        }
        if let Some((_, slice)) = best {
            // SAFETY: slice points to valid in-memory PNG/BMP icon bytes inside ICON_BYTES.
            if let Ok(h) =
                unsafe { CreateIconFromResourceEx(slice, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR) }
            {
                return (h, true);
            }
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
    pub fn re_add(&self) {
        notify(self.hwnd, self.icon, NIM_ADD);
    }

    /// Short Windows notification from the tray icon.
    pub fn balloon(&self, text: &str) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ICON_ID,
            uFlags: NIF_INFO,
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
