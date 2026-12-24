//! SketchUp's own recent list, for models Windows keeps no shortcut of. Read only.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

type List = Vec<(PathBuf, SystemTime)>;

/// The preferences file last read, with its write time and what was in it.
static CACHE: Mutex<Option<(PathBuf, SystemTime, List)>> = Mutex::new(None);

/// Entries called `file` ("name.skp") in the list of the SketchUp version the title names.
pub fn recent(title: &str, file: &str) -> List {
    let mut list = load(title).unwrap_or_default();
    let wanted = file.to_lowercase();
    list.retain(|(p, _)| p.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase() == wanted));
    list
}

fn load(title: &str) -> Option<List> {
    let ver = version(title)?;
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join(format!(r"SketchUp\SketchUp {ver}\SketchUp\PrivatePreferences.json"));
    // taken before reading, so a write in between is read again next time
    let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, at, list)) = cache.as_ref() {
        if *p == path && *at == modified {
            return Some(list.clone());
        }
    }
    // a failed read (file locked) is not cached: its write time would not change
    let list = parse(&std::fs::read_to_string(&path).ok()?);
    *cache = Some((path, modified, list.clone()));
    Some(list)
}

fn version(title: &str) -> Option<&str> {
    let (_, app) = title.rsplit_once(" - ")?;
    let rest = app.strip_prefix("SketchUp ")?;
    // "SketchUp 2026" or "SketchUp Pro 2023"
    rest.split(' ').find(|w| w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit()))
}

fn parse(text: &str) -> List {
    let Ok(json) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else { return Vec::new() };
    let root = &json["This Computer Only"];
    let path = |s: &str| PathBuf::from(s.replace('/', "\\"));
    let time = |secs: &Value| UNIX_EPOCH.checked_add(Duration::from_secs(secs.as_u64().unwrap_or(0))).unwrap_or(UNIX_EPOCH);
    let timed = root["OpenedTimeForLocalRecentFiles"].as_object().into_iter().flatten().map(|(file, secs)| (path(file), time(secs)));
    let listed = root["RecentFiles"]["LocalFiles"].as_array().into_iter().flatten();
    let listed = listed.filter_map(|f| Some((path(f["path"].as_str()?), time(&f["timestamp"]))));
    // one entry per file (the two lists overlap), with its newest time
    let mut newest = BTreeMap::new();
    for (file, at) in timed.chain(listed) {
        let slot = newest.entry(file.to_string_lossy().to_lowercase()).or_insert((file, at));
        slot.1 = slot.1.max(at);
    }
    newest.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_recent_list() {
        let text = "\u{feff}".to_owned()
            + r#"{"This Computer Only": {
                "OpenedTimeForLocalRecentFiles": {"D:/Waduk Sari/a.skp": 1775531625},
                "RecentFiles": {"LocalFiles": [{"path": "D:\\RS TUV\\b.skp", "timestamp": 1775531700},
                    {"path": "D:\\Waduk Sari\\a.skp", "timestamp": 1775531800}]}}}"#;
        let at = |secs| UNIX_EPOCH + Duration::from_secs(secs);
        // one entry per file, with the newest time of the two lists
        let want = [(PathBuf::from(r"D:\RS TUV\b.skp"), at(1_775_531_700)), (PathBuf::from(r"D:\Waduk Sari\a.skp"), at(1_775_531_800))];
        assert_eq!(parse(&text), want);
    }

    #[test]
    fn broken_preferences_are_empty() {
        assert!(parse(r#"{"This Computer Only": {"RecentFiles": {"Loc"#).is_empty());
        assert!(parse(r#"{"This Computer Only": {"OpenedTimeForLocalRecentFiles": [1], "RecentFiles": 5}}"#).is_empty());
        assert!(parse("[]").is_empty());
        let absurd = r#"{"This Computer Only": {"OpenedTimeForLocalRecentFiles": {"a": 18446744073709551615, "b": -1}}}"#;
        assert!(parse(absurd).iter().all(|(_, at)| *at == UNIX_EPOCH));
    }

    #[test]
    fn the_version_comes_from_the_title() {
        assert_eq!(version("RS TUV - SketchUp 2026"), Some("2026"));
        assert_eq!(version("RS TUV - SketchUp 2026 (Not Responding)"), Some("2026"));
        assert_eq!(version("RS TUV - SketchUp Pro 2023"), Some("2023"));
        assert_eq!(version("RS TUV - SketchUp Pro"), None);
        assert_eq!(version("SketchUp 2026"), None);
    }
}
