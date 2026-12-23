//! Where the file in front lives: window titles carry no folder, but Windows keeps a shortcut
//! with the full path for every document opened (the "Recent" folder). Read only.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

/// A shortcut written this recently marks the file that was just opened.
const FRESH: Duration = Duration::from_secs(120);

/// Full path of the document called `name`.`ext`; `None` when unknown or not certain.
pub fn find(name: &str, ext: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Recent");
    pick(&candidates(&dir, name, ext), SystemTime::now())
}

fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The path a shortcut points to, as stored: nothing is resolved, so a gone network drive cannot stall.
fn target(lnk: &Path) -> Option<PathBuf> {
    // SAFETY: every pointer is valid for its call; COM is started for this thread by `candidates`.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(lnk).as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

/// Targets called `name`.`ext` among the shortcuts in `dir`, with each shortcut's write time.
fn candidates(dir: &Path, name: &str, ext: &str) -> Vec<(PathBuf, SystemTime)> {
    // SAFETY: repeated calls on a thread only report that COM is already up.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let wanted = format!("{name}.{ext}").to_lowercase();
    let stem = name.to_lowercase();
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| {
            let file = e.file_name().to_string_lossy().to_lowercase();
            // "<name>.<ext>.lnk", sometimes with a " (2)" before an extension
            file.starts_with(&stem) && file.ends_with(".lnk")
        })
        .filter_map(|e| {
            let path = target(&e.path())?;
            let same = path.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase() == wanted);
            let written = e.metadata().ok()?.modified().ok()?;
            same.then_some((path, written))
        })
        .collect()
}

/// One folder: that one. Several: only a single freshly written shortcut settles it.
fn pick(found: &[(PathBuf, SystemTime)], now: SystemTime) -> Option<PathBuf> {
    let folder = |p: &Path| p.parent().map(|d| d.to_string_lossy().to_lowercase());
    let (first, _) = found.first()?;
    if found.iter().all(|(p, _)| folder(p) == folder(first)) {
        return Some(first.clone());
    }
    let mut fresh = found.iter().filter(|(_, at)| now.duration_since(*at).map_or(true, |age| age < FRESH));
    let one = fresh.next()?;
    fresh.all(|(p, _)| folder(p) == folder(&one.0)).then(|| one.0.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_folders_need_one_fresh_shortcut() {
        let now = SystemTime::now();
        let old = now - Duration::from_secs(3600);
        let at = |p: &str, t| (PathBuf::from(p), t);
        assert_eq!(pick(&[], now), None);
        assert_eq!(pick(&[at(r"C:\a\x.skp", old)], now), Some(PathBuf::from(r"C:\a\x.skp")));
        assert_eq!(pick(&[at(r"C:\a\x.skp", old), at(r"C:\b\x.skp", now)], now), Some(PathBuf::from(r"C:\b\x.skp")));
        assert_eq!(pick(&[at(r"C:\a\x.skp", old), at(r"C:\b\x.skp", old)], now), None);
        assert_eq!(pick(&[at(r"C:\a\x.skp", now), at(r"C:\b\x.skp", now)], now), None);
    }

    #[test]
    fn reads_the_path_out_of_a_shortcut() {
        let dir = std::env::temp_dir().join(format!("see-recent-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("Waduk Sari"));
        let doc = dir.join("Waduk Sari").join("Denah RS TUV.skp");
        std::fs::write(&doc, b"x").unwrap();
        // SAFETY: as in `target`.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(PCWSTR(wide(&doc).as_ptr())).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide(&dir.join("Denah RS TUV.skp.lnk")).as_ptr()), true).unwrap();
        }
        let found = candidates(&dir, "denah rs tuv", "skp");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0.file_name(), doc.file_name());
        assert!(candidates(&dir, "denah rs tuv", "pdf").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
