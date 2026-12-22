//! Start otomatis Windows (HKCU Run) untuk versi native. Keadaan selalu dibaca dari registry.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, ERROR_FILE_NOT_FOUND};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_BINARY,
    RRF_RT_REG_SZ,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const VALUE_NAME: &str = "See Task Reminder (native)";
/// Nama nilai Run milik app Tauri lama. Tidak boleh diubah atau dihapus.
const LEGACY_VALUE_NAME: &str = "See Task Reminder";
const APPROVED_LEN: usize = 12;

/// Path exe dalam tanda kutip, siap disimpan sebagai nilai Run.
fn quoted(path: &str) -> String {
    format!("\"{path}\"")
}

/// True bila nilai Run menunjuk exe ini (tanpa peduli huruf besar dan kutip).
fn value_points_to(value: &str, exe: &str) -> bool {
    value.trim().trim_matches('"').to_lowercase() == exe.to_lowercase()
}

/// Byte pertama StartupApproved ganjil berarti dinonaktifkan lewat Task Manager.
fn startup_disabled(data: &[u8]) -> bool {
    matches!(data.first(), Some(b) if b % 2 == 1)
}

fn exe_path() -> Option<String> {
    std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned())
}

/// Baca nilai REG_SZ di HKCU. None bila nilai tidak ada.
fn read_sz(subkey: PCWSTR, name: &HSTRING) -> Option<String> {
    let mut bytes = 0u32;
    // SAFETY: a null buffer with a valid size pointer only queries the required byte count.
    let res = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, subkey, name, RRF_RT_REG_SZ, None, None, Some(&mut bytes))
    };
    if !res.is_ok() || bytes < 2 {
        return None;
    }
    let mut buf = vec![0u16; bytes as usize / 2];
    let mut size = bytes;
    // SAFETY: buf has exactly `size` bytes, and size is updated by the call.
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if !res.is_ok() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// True bila StartupApproved menandai nilai ini nonaktif.
fn approval_disabled(name: &HSTRING) -> bool {
    let mut buf = [0u8; APPROVED_LEN];
    let mut size = APPROVED_LEN as u32;
    // SAFETY: buf and size describe a valid byte buffer; size is updated by the call.
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED_KEY,
            name,
            RRF_RT_REG_BINARY,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    res.is_ok() && startup_disabled(&buf[..(size as usize).min(APPROVED_LEN)])
}

/// Nilai Run milik app ini ada, menunjuk exe ini, dan tidak dinonaktifkan.
pub fn is_enabled() -> bool {
    let Some(exe) = exe_path() else { return false };
    let name = HSTRING::from(VALUE_NAME);
    match read_sz(RUN_KEY, &name) {
        Some(value) => value_points_to(&value, &exe) && !approval_disabled(&name),
        None => false,
    }
}

/// Tombol kiri/kanan menu tray: aktifkan atau matikan start otomatis.
pub fn toggle(hwnd: HWND) {
    let ok = if is_enabled() { disable() } else { enable(hwnd) };
    if !ok {
        message(hwnd, "Gagal mengubah pengaturan start otomatis.", MB_ICONWARNING);
    }
}

fn disable() -> bool {
    let name = HSTRING::from(VALUE_NAME);
    // SAFETY: RUN_KEY and name are valid null-terminated wide strings.
    let res = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, &name) };
    if res.0 != 0 && res.0 != ERROR_FILE_NOT_FOUND.0 {
        return false;
    }
    // SAFETY: APPROVED_KEY and name are valid; a missing value is harmless.
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED_KEY, &name);
    }
    true
}

fn enable(hwnd: HWND) -> bool {
    let Some(exe) = exe_path() else { return false };
    let name = HSTRING::from(VALUE_NAME);
    let legacy_name = HSTRING::from(LEGACY_VALUE_NAME);
    let legacy_active = read_sz(RUN_KEY, &legacy_name).is_some()
        && !approval_disabled(&legacy_name);

    let data: Vec<u8> = quoted(&exe)
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let mut hkey = HKEY(std::ptr::null_mut());
    // SAFETY: RUN_KEY is valid; hkey receives an open handle that KeyGuard closes.
    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if !res.is_ok() {
        return false;
    }
    let _guard = KeyGuard(hkey);
    // SAFETY: hkey is open for writing; data is a valid UTF-16 buffer with terminator.
    let res = unsafe { RegSetValueExW(hkey, &name, None, REG_SZ, Some(data.as_slice())) };
    if !res.is_ok() {
        return false;
    }
    // SAFETY: APPROVED_KEY and name are valid; a missing value is harmless.
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED_KEY, &name);
    }
    if legacy_active {
        message(
            hwnd,
            "Aplikasi lama juga masih start otomatis. Supaya tidak jalan dua kali, matikan juga lewat menu tray aplikasi lama atau Task Manager, tab Startup.",
            MB_ICONINFORMATION,
        );
    }
    true
}

/// Menutup handle registry saat keluar dari scope.
struct KeyGuard(HKEY);

impl Drop for KeyGuard {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by RegCreateKeyExW and is closed exactly once here.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn message(hwnd: HWND, text: &str, icon: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE) {
    let body = HSTRING::from(text);
    // SAFETY: body and caption are valid null-terminated wide strings for the call.
    unsafe {
        MessageBoxW(Some(hwnd), &body, w!("See Task Reminder"), MB_OK | icon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_wraps_path() {
        assert_eq!(quoted("C:\\App Dir\\x.exe"), "\"C:\\App Dir\\x.exe\"");
    }

    #[test]
    fn value_points_to_ignores_case_and_quotes() {
        assert!(value_points_to("\"C:\\App\\See.exe\"", "c:\\app\\see.exe"));
        assert!(!value_points_to("\"C:\\Other\\See.exe\"", "C:\\App\\See.exe"));
    }

    #[test]
    fn startup_disabled_reads_first_byte_parity() {
        assert!(startup_disabled(&[3, 0, 0, 0]));
        assert!(!startup_disabled(&[2, 0, 0, 0]));
        assert!(!startup_disabled(&[]));
    }
}
