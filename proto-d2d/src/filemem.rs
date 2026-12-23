//! File memory: which file is in front, which notes belong to it, and how the notch should glow.
//! The clock is passed in, so the rules are tested without waiting.

use chrono::{Duration, NaiveDateTime};
use see_core::models::{AppCache, TaskItem};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Breathing stops after this long without mouse or keyboard input.
pub const IDLE_PAUSE_SEC: u64 = 60;
/// One breath.
pub const BREATH_SEC: f32 = 2.0;
/// After an answer the light stays on, still, for this long.
const STEADY_MIN: i64 = 5;
/// "Nanti".
const LATER_MIN: i64 = 30;
/// "Nyala lagi tiap jam".
const RELIGHT_MIN: i64 = 60;
const STAMP: &str = "%Y-%m-%dT%H:%M:%S";

/// Name and extension of the file a window title of the supported apps shows; `None` = not a saved work file.
pub fn parse_title(title: &str) -> Option<(String, &'static str)> {
    let (head, app) = title.rsplit_once(" - ")?;
    let ext = match app {
        a if a.starts_with("SketchUp") => "skp",
        a if a.starts_with("PDF-XChange") => "pdf",
        _ => return None,
    };
    // a trailing "*" marks unsaved changes
    let name = head.trim().trim_end_matches('*').trim_end();
    let name = match name.rsplit_once('.') {
        Some((stem, e)) if e.eq_ignore_ascii_case(ext) => stem,
        _ => name,
    };
    (!name.is_empty() && name != "Untitled").then(|| (name.to_owned(), ext))
}

/// What two names must share to be the same file: versions and markup words are ignored,
/// other numbers (floors) are kept.
pub fn key(name: &str) -> String {
    let chars: Vec<char> = name.to_lowercase().chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let text: String = chars
        .iter()
        .enumerate()
        .map(|(i, &c)| match c {
            // "v2.1" stays one word, "denah.rev2" becomes two
            '.' if !(i > 0 && digit(i - 1) && digit(i + 1)) => ' ',
            '_' | '-' | '(' | ')' | '[' | ']' => ' ',
            c => c,
        })
        .collect();
    let number = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit() || c == '.');
    let mut out: Vec<&str> = Vec::new();
    let mut after_version = false;
    for word in text.split_whitespace() {
        if std::mem::take(&mut after_version) && number(word) {
            continue;
        }
        if ["v", "ver", "versi", "rev", "revisi"].contains(&word) {
            after_version = true;
        } else if !(["final", "fix", "coretan", "klien", "client", "markup", "koreksi", "komentar", "comment", "comments"].contains(&word)
            || ["revisi", "rev", "versi", "ver", "final", "fix", "v"].iter().any(|p| word.strip_prefix(p).is_some_and(number)))
        {
            out.push(word);
        }
    }
    out.join(" ")
}

/// (folder, name key) of a stored link or of the file in front: a full path, or a bare name.
fn identity(id: &str) -> (Option<String>, String) {
    match id.rsplit_once('\\') {
        Some((folder, file)) => {
            let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
            (Some(folder.to_lowercase()), key(stem))
        }
        None => (None, key(id)),
    }
}

/// Same name apart from versions, and the same folder when both are known. A PDF may sit one
/// folder below its model (the client's marked-up copy).
fn same_file(a: &str, b: &str) -> bool {
    let ((fa, ka), (fb, kb)) = (identity(a), identity(b));
    let pdf = |id: &str| id.to_lowercase().ends_with(".pdf");
    let below = |child: &str, parent: &str| child.rsplit_once('\\').is_some_and(|(up, _)| up == parent);
    ka == kb
        && match (fa, fb) {
            (Some(fa), Some(fb)) => fa == fb || (pdf(a) && below(&fa, &fb)) || (pdf(b) && below(&fb, &fa)),
            _ => true,
        }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glow {
    Off,
    Breathe,
    Steady,
}

/// The file in front, with the open tasks attached to it (may be none).
#[derive(Clone, PartialEq, Debug)]
pub struct FileView {
    /// What a new note is attached to: the full path when known, else the name.
    pub id: String,
    pub name: String,
    /// Name of the folder it was opened from.
    pub folder: Option<String>,
    pub notes: Vec<TaskItem>,
    pub glow: Glow,
}

/// Answers are per file: folder and name, whatever the version.
fn answer_key(id: &str) -> String {
    let (folder, name) = identity(id);
    format!("{}|{name}", folder.unwrap_or_default())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Answer {
    at: String,
    /// "Nanti" or "Set waktu"; `None` = "Sudah tahu".
    until: Option<String>,
    /// Notes there were then: a new one lights up again.
    seen: Vec<String>,
}

#[derive(Default)]
pub struct Memory {
    answers: BTreeMap<String, Answer>,
    path: Option<PathBuf>,
}

impl Memory {
    pub fn load() -> Self {
        let path = see_core::storage::app_data_dir().ok().map(|d| d.join("files.json"));
        let answers = path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { answers, path }
    }

    fn glow(&self, key: &str, notes: &[TaskItem], now: NaiveDateTime, hourly: bool) -> Glow {
        if notes.is_empty() {
            return Glow::Off;
        }
        let Some(a) = self.answers.get(key).filter(|a| notes.iter().all(|n| a.seen.contains(&n.id))) else {
            return Glow::Breathe;
        };
        let parse = |s: &str| NaiveDateTime::parse_from_str(s, STAMP).ok();
        let Some(at) = parse(&a.at) else { return Glow::Breathe };
        let since = now - at;
        if since >= Duration::zero() && since < Duration::minutes(STEADY_MIN) {
            return Glow::Steady;
        }
        let quiet = match a.until.as_deref().and_then(parse) {
            Some(until) => now < until,
            None => now.date() == at.date() && !(hourly && since >= Duration::minutes(RELIGHT_MIN)),
        };
        if quiet { Glow::Off } else { Glow::Breathe }
    }

    /// What the file in front asks to show. `name` comes from the window title, `path` is
    /// where it was opened from, if that could be found out.
    pub fn view(&self, cache: &AppCache, name: &str, path: Option<&Path>, now: NaiveDateTime, hourly: bool) -> Option<FileView> {
        if key(name).is_empty() {
            return None;
        }
        let id = path.map_or_else(|| name.to_owned(), |p| p.to_string_lossy().into_owned());
        let folder = path.and_then(|p| p.parent()?.file_name()).map(|f| f.to_string_lossy().into_owned());
        let notes: Vec<TaskItem> = cache
            .tasks
            .iter()
            .filter(|t| !t.completed && cache.task_files.get(&t.id).is_some_and(|f| same_file(f, &id)))
            .cloned()
            .collect();
        let glow = self.glow(&answer_key(&id), &notes, now, hourly);
        Some(FileView { id, name: name.to_owned(), folder, notes, glow })
    }

    /// "Sudah tahu": quiet until tomorrow, or a new note.
    pub fn acknowledge(&mut self, view: &FileView, now: NaiveDateTime) {
        self.answer(view, now, None);
    }

    /// "Nanti".
    pub fn later(&mut self, view: &FileView, now: NaiveDateTime) {
        self.answer(view, now, Some(now + Duration::minutes(LATER_MIN)));
    }

    /// "Set waktu".
    pub fn until(&mut self, view: &FileView, now: NaiveDateTime, at: NaiveDateTime) {
        self.answer(view, now, Some(at));
    }

    fn answer(&mut self, view: &FileView, now: NaiveDateTime, until: Option<NaiveDateTime>) {
        let stamp = |t: NaiveDateTime| t.format(STAMP).to_string();
        self.answers.insert(
            answer_key(&view.id),
            Answer { at: stamp(now), until: until.map(stamp), seen: view.notes.iter().map(|n| n.id.clone()).collect() },
        );
        // yesterday's "Sudah tahu" says nothing any more
        let today = now.date().format("%Y-%m-%d").to_string();
        let ahead = stamp(now);
        self.answers.retain(|_, a| a.at.starts_with(&today) || a.until.as_ref().is_some_and(|u| *u > ahead));
        if let (Some(p), Ok(json)) = (&self.path, serde_json::to_vec(&self.answers)) {
            let _ = std::fs::write(p, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, STAMP).unwrap()
    }

    fn note(id: &str, done: bool) -> TaskItem {
        TaskItem { id: id.into(), project_id: "p".into(), title: id.into(), notes: None, due_date: None, parent_id: None, completed: done, completed_at: None }
    }

    fn cache(notes: &[(&str, &str, bool)]) -> AppCache {
        let mut c = AppCache::default();
        for (id, file, done) in notes {
            c.tasks.push(note(id, *done));
            c.task_files.insert((*id).into(), (*file).into());
        }
        c
    }

    #[test]
    fn reads_the_file_name_from_the_title() {
        let name = |t: &str| parse_title(t).map(|(n, e)| format!("{n}.{e}"));
        assert_eq!(name("RS TUV Lantai 2 - SketchUp 2026").as_deref(), Some("RS TUV Lantai 2.skp"));
        assert_eq!(name("Waduk Sari - tapak.pdf * - PDF-XChange Editor").as_deref(), Some("Waduk Sari - tapak.pdf"));
        assert_eq!(name("Untitled - SketchUp 2026"), None);
        assert_eq!(name("PDF-XChange Editor"), None);
        assert_eq!(name("Berita - Mozilla Firefox"), None);
    }

    #[test]
    fn the_folder_tells_twins_apart() {
        let model = r"D:\Waduk Sari\Denah.skp";
        assert!(same_file(model, r"d:\waduk sari\Denah v2.skp"));
        assert!(!same_file(model, r"D:\RS TUV\Denah.skp"));
        assert!(same_file(model, "Denah"));
        assert!(same_file(model, r"D:\Waduk Sari\Klien\Denah coretan.pdf"));
        assert!(!same_file(model, r"D:\Waduk Sari\Lama\Denah.skp"));
        let c = cache(&[("a", model, false), ("b", r"D:\RS TUV\Denah.skp", false)]);
        let ids = |path: Option<&str>| {
            let v = Memory::default().view(&c, "Denah", path.map(Path::new), dt("2026-12-24T10:00:00"), false).unwrap();
            (v.folder, v.notes.into_iter().map(|n| n.id).collect::<Vec<_>>())
        };
        assert_eq!(ids(Some(model)), (Some("Waduk Sari".into()), vec!["a".into()]));
        // folder unknown: every twin's notes show, each with its project label
        assert_eq!(ids(None), (None, vec!["a".into(), "b".into()]));
    }

    #[test]
    fn versions_are_ignored_and_floors_are_kept() {
        let base = key("RS TUV Lantai 2");
        for same in ["rs tuv lantai 2 V3", "RS_TUV_Lantai_2_rev3", "RS TUV Lantai 2 rev 3 final", "RS TUV Lantai 2 v2.1", "RS TUV Lantai 2 coretan klien", "RS TUV-Lantai 2 (final2)"] {
            assert_eq!(key(same), base, "{same}");
        }
        assert_ne!(key("RS TUV Lantai 3"), base);
        assert_ne!(key("RS TUV Lt.3"), key("RS TUV Lt.2"));
        assert_eq!(key("final v2"), "");
    }

    #[test]
    fn only_open_notes_of_this_file_are_shown() {
        let c = cache(&[("a", "Waduk Sari V1", false), ("b", "Waduk Sari", true), ("c", "RS TUV", false)]);
        let v = Memory::default().view(&c, "Waduk Sari final", None, dt("2026-12-24T10:00:00"), false).unwrap();
        assert_eq!(v.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a"]);
        assert_eq!(v.glow, Glow::Breathe);
        let empty = Memory::default().view(&c, "Lain", None, dt("2026-12-24T10:00:00"), false).unwrap();
        assert!(empty.notes.is_empty() && empty.glow == Glow::Off);
    }

    #[test]
    fn answers_dim_after_five_minutes_and_come_back() {
        let c = cache(&[("a", "Waduk Sari", false)]);
        let title = "Waduk Sari";
        let t0 = dt("2026-12-24T10:00:00");
        let glow = |m: &Memory, c: &AppCache, at: &str, hourly| m.view(c, title, None, dt(at), hourly).unwrap().glow;
        let mut m = Memory::default();
        let v = m.view(&c, title, None, t0, false).unwrap();

        m.acknowledge(&v, t0);
        assert_eq!(glow(&m, &c, "2026-12-24T10:04:59", false), Glow::Steady);
        assert_eq!(glow(&m, &c, "2026-12-24T10:05:00", false), Glow::Off);
        assert_eq!(glow(&m, &c, "2026-12-24T23:59:00", false), Glow::Off);
        assert_eq!(glow(&m, &c, "2026-12-25T08:00:00", false), Glow::Breathe);
        assert_eq!(glow(&m, &c, "2026-12-24T11:00:00", true), Glow::Breathe);

        let more = cache(&[("a", "Waduk Sari", false), ("b", "Waduk Sari", false)]);
        assert_eq!(glow(&m, &more, "2026-12-24T12:00:00", false), Glow::Breathe);

        m.later(&v, t0);
        assert_eq!(glow(&m, &c, "2026-12-24T10:29:00", true), Glow::Off);
        assert_eq!(glow(&m, &c, "2026-12-24T10:30:00", false), Glow::Breathe);

        m.until(&v, t0, dt("2026-12-25T09:00:00"));
        assert_eq!(glow(&m, &c, "2026-12-25T08:59:00", false), Glow::Off);
        assert_eq!(glow(&m, &c, "2026-12-25T09:00:00", false), Glow::Breathe);
    }
}
