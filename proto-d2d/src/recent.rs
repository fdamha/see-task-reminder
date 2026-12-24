//! Where the file in front lives: window titles carry no folder, but Windows keeps a shortcut
//! with the full path for every document opened (the "Recent" folder). Read only.
//! SketchUp's own recent list is merged in for models.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

use crate::filemem::Titled;
use crate::sketchup;

/// A shortcut written this recently marks the file that was just opened.
const FRESH: Duration = Duration::from_secs(120);

/// A shortcut to the file in front.
pub struct Found {
    pub path: PathBuf,
    pub written: SystemTime,
    /// Written just now: this is the file that was opened, not a namesake from another day.
    pub fresh: bool,
}

/// Where the file may be: settled (`found`), or the folders to choose from.
#[derive(Default)]
pub struct Lookup {
    pub found: Option<Found>,
    pub choices: Vec<PathBuf>,
}

pub fn find(t: &Titled, title: &str) -> Lookup {
    let now = SystemTime::now();
    // the title's own path beats any recent list
    if let Some(path) = &t.path {
        return Lookup { found: Some(Found { path: path.clone(), written: now, fresh: true }), choices: Vec::new() };
    }
    let mut list = std::env::var_os("APPDATA")
        .map(|d| candidates(&PathBuf::from(d).join(r"Microsoft\Windows\Recent"), &t.name, t.ext))
        .unwrap_or_default();
    if t.ext == "skp" {
        list.extend(sketchup::recent(title, &format!("{}.{}", t.name, t.ext)));
    }
    settle(list, now)
}

/// Files opened since the last call: targets of shortcuts written after `mark`, oldest first.
/// Only shortcuts written in the last two minutes count.
pub fn opened(mark: &mut Option<SystemTime>) -> Vec<PathBuf> {
    let Some(dir) = std::env::var_os("APPDATA") else { return Vec::new() };
    written_after(&PathBuf::from(dir).join(r"Microsoft\Windows\Recent"), mark, SystemTime::now())
}

fn written_after(dir: &Path, mark: &mut Option<SystemTime>, now: SystemTime) -> Vec<PathBuf> {
    let oldest = now.checked_sub(FRESH).unwrap_or(SystemTime::UNIX_EPOCH);
    let after = mark.map_or(oldest, |m| m.max(oldest));
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    // the listing already carries the write times: only new shortcuts are opened
    let mut new: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(at, p)| *at > after && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .collect();
    new.sort();
    let Some(newest) = new.last().map(|n| n.0) else { return Vec::new() };
    *mark = Some(newest);
    // SAFETY: repeated calls on a thread only report that COM is already up.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    new.iter().filter_map(|(_, lnk)| target(lnk)).collect()
}

/// `pick`, else up to 3 folders to choose from, newest first.
fn settle(mut list: Vec<(PathBuf, SystemTime)>, now: SystemTime) -> Lookup {
    let found = pick(&list, now);
    let mut choices = Vec::new();
    if found.is_none() {
        list.sort_by(|a, b| b.1.cmp(&a.1));
        let mut seen = std::collections::HashSet::new();
        list.retain(|(p, _)| seen.insert(p.parent().map(|d| d.to_string_lossy().to_lowercase())));
        choices = list.into_iter().take(3).map(|(p, _)| p).collect();
    }
    Lookup { found, choices }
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

/// One folder: its newest shortcut. Several: only a single freshly written one settles it.
fn pick(found: &[(PathBuf, SystemTime)], now: SystemTime) -> Option<Found> {
    let folder = |p: &Path| p.parent().map(|d| d.to_string_lossy().to_lowercase());
    let is_fresh = |at: SystemTime| now.duration_since(at).map_or(true, |age| age < FRESH);
    let newest = found.iter().max_by_key(|(_, at)| *at)?;
    let one_folder = found.iter().all(|(p, _)| folder(p) == folder(&newest.0));
    let chosen = one_folder || found.iter().filter(|(_, at)| is_fresh(*at)).all(|(p, _)| folder(p) == folder(&newest.0)) && is_fresh(newest.1);
    chosen.then(|| Found { path: newest.0.clone(), written: newest.1, fresh: is_fresh(newest.1) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_folders_need_one_fresh_shortcut() {
        let now = SystemTime::now();
        let old = now - Duration::from_secs(3600);
        let at = |p: &str, t| (PathBuf::from(p), t);
        let got = |list: &[(PathBuf, SystemTime)]| pick(list, now).map(|f| (f.path.to_string_lossy().into_owned(), f.fresh));
        assert_eq!(got(&[]), None);
        // one old shortcut names a path, but not surely the file in front
        assert_eq!(got(&[at(r"C:\a\x.skp", old)]), Some((r"C:\a\x.skp".into(), false)));
        assert_eq!(got(&[at(r"C:\a\x.skp", old), at(r"C:\b\x.skp", now)]), Some((r"C:\b\x.skp".into(), true)));
        assert_eq!(got(&[at(r"C:\a\x.skp", old), at(r"C:\b\x.skp", old)]), None);
        assert_eq!(got(&[at(r"C:\a\x.skp", now), at(r"C:\b\x.skp", now)]), None);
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

    #[test]
    fn a_shortcut_is_reported_once() {
        let dir = std::env::temp_dir().join(format!("see-opened-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("Denah RS TUV.skp");
        std::fs::write(&doc, b"x").unwrap();
        // SAFETY: as in `target`.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(PCWSTR(wide(&doc).as_ptr())).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide(&dir.join("Denah RS TUV.skp.lnk")).as_ptr()), true).unwrap();
        }
        let now = SystemTime::now();
        let mut mark = None;
        let first = written_after(&dir, &mut mark, now);
        let again = written_after(&dir, &mut mark, now);
        let old = written_after(&dir, &mut None, now + Duration::from_secs(3600));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(first.iter().map(|p| p.file_name()).collect::<Vec<_>>(), [doc.file_name()]);
        assert!(again.is_empty() && old.is_empty());
    }

    #[test]
    fn several_old_folders_become_choices() {
        let now = SystemTime::now();
        let at = |p: &str, age| (PathBuf::from(p), now - Duration::from_secs(age));
        let list = vec![at(r"C:\a\x.skp", 4000), at(r"C:\b\x.skp", 1000), at(r"C:\B\x.skp", 9000), at(r"C:\c\x.skp", 2000), at(r"C:\d\x.skp", 8000)];
        let got = settle(list, now);
        assert!(got.found.is_none());
        assert_eq!(got.choices, [r"C:\b\x.skp", r"C:\c\x.skp", r"C:\a\x.skp"].map(PathBuf::from));
        assert!(settle(vec![at(r"C:\a\x.skp", 4000)], now).choices.is_empty());
    }

    #[test]
    fn a_path_in_the_title_wins() {
        let title = r"Autodesk AutoCAD 2024 - [D:\Waduk Sari\nama.dwg]";
        let got = find(&crate::filemem::parse_title(title).unwrap(), title);
        let found = got.found.unwrap();
        assert_eq!((found.path, found.fresh), (PathBuf::from(r"D:\Waduk Sari\nama.dwg"), true));
        assert!(got.choices.is_empty());
    }
}
