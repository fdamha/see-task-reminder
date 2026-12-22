//! Clipboard copy and paste helpers.

use windows::Win32::Foundation::{GlobalFree, HGLOBAL, HANDLE, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;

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
