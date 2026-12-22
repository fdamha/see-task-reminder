//! Native popup menu for task cards and clipboard copy.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HGLOBAL, HANDLE, HWND, POINT};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow,
    SetForegroundWindow, TrackPopupMenu, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_RETURNCMD,
    TPM_RIGHTBUTTON,
};

use crate::snooze;

const ID_TOGGLE: usize = 1;
const ID_EDIT: usize = 2;
const ID_ADD_SUBTASK: usize = 3;
const ID_COPY: usize = 4;
const ID_DELETE: usize = 5;
const ID_SNOOZE_BASE: usize = 10;
const ID_ARRANGE: usize = 6;
const ID_SIZE_BASE: usize = 20;
/// "Otomatis" first, then the old app's presets (col_span, row_span).
const SIZES: [(Option<(u8, u8)>, PCWSTR); 5] = [
    (None, w!("Otomatis")),
    (Some((1, 1)), w!("1 x 1")),
    (Some((2, 1)), w!("2 x 1")),
    (Some((1, 2)), w!("1 x 2")),
    (Some((2, 2)), w!("2 x 2")),
];

pub enum Pick {
    ToggleDone,
    Edit,
    AddSubtask,
    Snooze(snooze::Choice),
    Copy,
    Delete,
    Size(Option<(u8, u8)>),
    Arrange,
}

/// Show the card context menu at the cursor. Returns the pick and the window focused before.
pub fn card(hwnd: HWND, done: bool, can_add_subtask: bool, size: Option<(u8, u8)>) -> (Option<Pick>, HWND) {
    // SAFETY: menus live for this call only; pt is a valid out-pointer.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return (None, HWND::default());
        };
        let toggle = if done {
            w!("Kembalikan ke Aktif")
        } else {
            w!("Tandai Selesai")
        };
        let _ = AppendMenuW(menu, MF_STRING, ID_TOGGLE, toggle);
        let _ = AppendMenuW(menu, MF_STRING, ID_EDIT, w!("Edit"));
        if can_add_subtask {
            let _ = AppendMenuW(menu, MF_STRING, ID_ADD_SUBTASK, w!("Tambah Subtask"));
        }
        if !done {
            if let Ok(sub) = CreatePopupMenu() {
                for (i, (_, label)) in snooze::ITEMS.iter().enumerate() {
                    let _ = AppendMenuW(sub, MF_STRING, ID_SNOOZE_BASE + i, *label);
                }
                if AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("Snooze")).is_err() {
                    let _ = DestroyMenu(sub);
                }
            }
        }
        if !done {
            if let Ok(sub) = CreatePopupMenu() {
                for (i, (value, label)) in SIZES.iter().enumerate() {
                    let flags = if *value == size { MF_STRING | MF_CHECKED } else { MF_STRING };
                    let _ = AppendMenuW(sub, flags, ID_SIZE_BASE + i, *label);
                }
                if AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("Ukuran Kotak")).is_err() {
                    let _ = DestroyMenu(sub);
                }
            }
            let _ = AppendMenuW(menu, MF_STRING, ID_ARRANGE, w!("Atur Tata Letak"));
        }
        let _ = AppendMenuW(menu, MF_STRING, ID_COPY, w!("Salin Teks"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_DELETE, w!("Hapus"));

        let prev = GetForegroundWindow();
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);

        let pick = match picked as usize {
            ID_TOGGLE => Some(Pick::ToggleDone),
            ID_EDIT => Some(Pick::Edit),
            ID_ADD_SUBTASK => Some(Pick::AddSubtask),
            ID_COPY => Some(Pick::Copy),
            ID_DELETE => Some(Pick::Delete),
            ID_ARRANGE => Some(Pick::Arrange),
            id if id >= ID_SIZE_BASE => SIZES.get(id - ID_SIZE_BASE).map(|(v, _)| Pick::Size(*v)),
            id => id
                .checked_sub(ID_SNOOZE_BASE)
                .and_then(|i| snooze::ITEMS.get(i))
                .map(|(c, _)| Pick::Snooze(*c)),
        };
        if prev != hwnd && !matches!(pick, Some(Pick::Edit | Pick::AddSubtask)) {
            crate::system::restore_focus(hwnd, prev);
        }
        (pick, prev)
    }
}

/// Clipboard text for the capture bar: one line, only when it is at most 500 characters.
pub fn paste(hwnd: HWND) -> String {
    let mut out = String::new();
    // SAFETY: OpenClipboard pairs with CloseClipboard; the handle stays owned by the clipboard
    // and is read within its reported size while locked.
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return out;
        }
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT.0 as u32) {
            let mem = HGLOBAL(h.0);
            let ptr = GlobalLock(mem).cast::<u16>();
            if !ptr.is_null() {
                let wide = std::slice::from_raw_parts(ptr, GlobalSize(mem) / 2);
                let len = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
                out = one_line(&String::from_utf16_lossy(&wide[..len.min(2048)]));
                let _ = GlobalUnlock(mem);
            }
        }
        let _ = CloseClipboard();
    }
    out
}

fn one_line(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > 500 { String::new() } else { line }
}

#[cfg(test)]
mod tests {
    #[test]
    fn prefill_is_one_short_line() {
        assert_eq!(super::one_line(" a\r\n  b "), "a b");
        assert_eq!(super::one_line(&"x".repeat(501)), "");
    }
}

/// Copy `text` to the Windows clipboard as Unicode text with CRLF line endings.
pub fn copy(hwnd: HWND, text: &str) {
    let crlf = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let wide: Vec<u16> = crlf.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();

    // SAFETY: OpenClipboard pairs with CloseClipboard; hmem is freed unless transferred.
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return;
        }
        if EmptyClipboard().is_ok() {
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
                let dst = GlobalLock(hmem);
                if dst.is_null() {
                    let _ = GlobalFree(Some(hmem));
                } else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst.cast::<u16>(), wide.len());
                    let _ = GlobalUnlock(hmem);
                    if SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hmem.0))).is_err() {
                        let _ = GlobalFree(Some(hmem));
                    }
                }
            }
        }
        let _ = CloseClipboard();
    }
}
