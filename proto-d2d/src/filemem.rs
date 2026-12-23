//! File memory: which file is in front, which notes belong to it, and how the notch should glow.
//! The clock is passed in, so the rules are tested without waiting.

use chrono::{Duration, NaiveDateTime};
use see_core::models::{AppCache, TaskItem};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::recent::Found;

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
        if ["ver", "versi", "rev", "revisi"].contains(&word) {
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
    /// Per note: the folder it was attached in, when that is not surely this file's.
    pub from: Vec<Option<String>>,
    pub glow: Glow,
}

impl FileView {
    /// "name · folder", so a wrong guess of the folder can be seen.
    pub fn label(&self) -> String {
        match &self.folder {
            Some(folder) => format!("{} · {folder}", self.name),
            None => self.name.clone(),
        }
    }
}

/// Answers are per note, keyed by task id.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Answer {
    at: String,
    /// "Nanti" or "Set waktu"; `None` = "Sudah tahu".
    until: Option<String>,
    /// Find the note again when the server gives it its real id.
    project: String,
    title: String,
}

fn folder_name(path: &str) -> Option<String> {
    Path::new(path).parent()?.file_name().map(|f| f.to_string_lossy().into_owned())
}

#[derive(Default)]
pub struct Memory {
    answers: BTreeMap<String, Answer>,
    path: Option<PathBuf>,
    /// Where the file of each window lives: (window, lowercase name, extension).
    folders: BTreeMap<(isize, String, &'static str), Found>,
}

impl Memory {
    pub fn load() -> Self {
        let path = see_core::storage::app_data_dir().ok().map(|d| d.join("files.json"));
        let answers = path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { answers, path, ..Self::default() }
    }

    /// Ask `find` where the file of this window is, and keep the answer.
    pub fn resolve(&mut self, win: isize, title: &str, find: impl Fn(&str, &str) -> Option<Found>) {
        let Some((name, ext)) = parse_title(title) else { return };
        let Some(mut new) = find(&name, ext) else { return };
        let slot = (win, name.to_lowercase(), ext);
        if let Some(old) = self.folders.get(&slot) {
            // a later shortcut replaces the folder, unless another window already took it
            let taken = self.folders.iter().any(|(s, f)| *s != slot && f.path == new.path && f.written >= new.written);
            if new.written <= old.written || taken {
                return;
            }
            new.fresh |= old.fresh && old.path == new.path;
        }
        self.folders.insert(slot, new);
    }

    /// `view` for a window, with what `resolve` last learnt about it.
    pub fn look(&self, cache: &AppCache, win: isize, title: &str, now: NaiveDateTime, hourly: bool) -> Option<FileView> {
        let (name, ext) = parse_title(title)?;
        let found = self.folders.get(&(win, name.to_lowercase(), ext));
        self.view(cache, &name, found.map(|f| f.path.as_path()), found.is_some_and(|f| f.fresh), now, hourly)
    }

    fn glow(&self, cache: &AppCache, note: &TaskItem, now: NaiveDateTime, hourly: bool) -> Glow {
        let answer = self.answers.get(&note.id).or_else(|| {
            let gone = |id: &str| !cache.tasks.iter().any(|t| t.id == id);
            let same = |a: &Answer| a.project == note.project_id && a.title == note.title;
            self.answers.iter().find(|(id, a)| same(a) && gone(id)).map(|(_, a)| a)
        });
        let Some(a) = answer else { return Glow::Breathe };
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

    /// What the file in front asks to show. `name` comes from the window title, `path` is where
    /// it was opened from, if that could be found out; `certain` says the path is not a guess.
    pub fn view(
        &self,
        cache: &AppCache,
        name: &str,
        path: Option<&Path>,
        certain: bool,
        now: NaiveDateTime,
        hourly: bool,
    ) -> Option<FileView> {
        let wanted = key(name);
        if wanted.is_empty() {
            return None;
        }
        let id = path.map_or_else(|| name.to_owned(), |p| p.to_string_lossy().into_owned());
        let folder = folder_name(&id);
        let named: Vec<(&TaskItem, &String)> = cache
            .tasks
            .iter()
            .filter(|t| !t.completed)
            .filter_map(|t| Some((t, cache.task_files.get(&t.id)?)))
            .filter(|(_, f)| identity(f).1 == wanted)
            .collect();
        // Only a certain folder may hide namesakes elsewhere, and only if it has notes of its own.
        let narrow = certain && named.iter().any(|(_, f)| same_file(f, &id));
        let shown = named.into_iter().filter(|(_, f)| !narrow || same_file(f, &id));
        let (notes, from): (Vec<TaskItem>, Vec<Option<String>>) = shown
            .map(|(t, f)| (t.clone(), folder_name(f).filter(|_| folder.is_none() || !same_file(f, &id))))
            .unzip();
        let glows: Vec<Glow> = notes.iter().map(|n| self.glow(cache, n, now, hourly)).collect();
        let glow = [Glow::Breathe, Glow::Steady].into_iter().find(|g| glows.contains(g)).unwrap_or(Glow::Off);
        Some(FileView { id, name: name.to_owned(), folder, notes, from, glow })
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
        for n in &view.notes {
            let answer = Answer { at: stamp(now), until: until.map(stamp), project: n.project_id.clone(), title: n.title.clone() };
            self.answers.insert(n.id.clone(), answer);
        }
        // yesterday's "Sudah tahu" says nothing any more
        let today = now.date().format("%Y-%m-%d").to_string();
        let ahead = stamp(now);
        self.answers.retain(|_, a| a.at.starts_with(&today) || a.until.as_ref().is_some_and(|u| *u > ahead));
        if let (Some(p), Ok(json)) = (&self.path, serde_json::to_vec(&self.answers)) {
            // whole or not at all: a half-written file would forget every answer
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }
}

/// Where "Tahan dan Geser" lands `steps` quarter hours from the start (1 = the first quarter at
/// least 15 minutes away); past 23:45 it is tomorrow 09:00.
pub fn dragged(now: NaiveDateTime, steps: u32) -> NaiveDateTime {
    let soon = now + Duration::minutes(15);
    let quarter = 15 * 60;
    let secs = soon.and_utc().timestamp();
    let first = soon + Duration::seconds((quarter - secs.rem_euclid(quarter)) % quarter);
    today_or_tomorrow(now, first + Duration::minutes(15 * i64::from(steps.max(1) - 1)))
}

/// Double click: two hours on.
pub fn in_two_hours(now: NaiveDateTime) -> NaiveDateTime {
    today_or_tomorrow(now, now + Duration::minutes(120))
}

fn today_or_tomorrow(now: NaiveDateTime, at: NaiveDateTime) -> NaiveDateTime {
    match now.date().succ_opt() {
        Some(tomorrow) if at.date() > now.date() => tomorrow.and_hms_opt(9, 0, 0).unwrap_or(at),
        _ => at,
    }
}

/// "15.10", or "bsk 09.00".
pub fn when_label(now: NaiveDateTime, at: NaiveDateTime) -> String {
    let day = if at.date() > now.date() { "bsk " } else { "" };
    format!("{day}{}", at.format("%H.%M"))
}

/// Strength of the breathing glow `t` seconds into it: 0.25..1.
pub fn breath(t: f32) -> f32 {
    0.625 - 0.375 * (t / BREATH_SEC * std::f32::consts::TAU).cos()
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
            let v = Memory::default().view(&c, "Denah", path.map(Path::new), true, dt("2026-12-24T10:00:00"), false).unwrap();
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
        // a lone "V" can be the name of a floor or a block
        assert_ne!(key("RS TUV Lantai V"), key("RS TUV Lantai"));
        assert_ne!(key("Blok V 3"), key("Blok"));
    }

    #[test]
    fn only_open_notes_of_this_file_are_shown() {
        let c = cache(&[("a", "Waduk Sari V1", false), ("b", "Waduk Sari", true), ("c", "RS TUV", false)]);
        let v = Memory::default().view(&c, "Waduk Sari final", None, true, dt("2026-12-24T10:00:00"), false).unwrap();
        assert_eq!(v.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a"]);
        assert_eq!(v.glow, Glow::Breathe);
        let empty = Memory::default().view(&c, "Lain", None, true, dt("2026-12-24T10:00:00"), false).unwrap();
        assert!(empty.notes.is_empty() && empty.glow == Glow::Off);
    }

    #[test]
    fn dragging_counts_quarter_hours_and_rolls_to_tomorrow() {
        let at = |t: NaiveDateTime, now| when_label(now, t);
        let now = dt("2026-12-24T14:10:00");
        assert_eq!(at(dragged(now, 1), now), "14.30");
        assert_eq!(at(dragged(now, 3), now), "15.00");
        assert_eq!(at(in_two_hours(now), now), "16.10");
        assert_eq!(at(dragged(now, 99), now), "bsk 09.00");
        let late = dt("2026-12-24T23:00:00");
        assert_eq!(at(in_two_hours(late), late), "bsk 09.00");
        assert_eq!(at(dragged(dt("2026-12-24T14:15:00"), 1), now), "14.30");
    }

    const SKP: &str = "Denah - SketchUp 2026";
    const IN_A: &str = r"D:\Waduk Sari\Denah.skp";
    const IN_B: &str = r"D:\RS TUV\Denah.skp";

    /// A shortcut to `path` written `secs` after some start.
    fn found(path: &str, secs: u64, fresh: bool) -> Option<Found> {
        let written = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        Some(Found { path: path.into(), written, fresh })
    }

    fn twins() -> AppCache {
        cache(&[("a", IN_A, false), ("b", IN_B, false)])
    }

    fn ids(v: &FileView) -> Vec<&str> {
        v.notes.iter().map(|n| n.id.as_str()).collect()
    }

    fn see(m: &Memory, win: isize, title: &str) -> FileView {
        m.look(&twins(), win, title, dt("2026-12-24T10:00:00"), false).unwrap()
    }

    #[test]
    fn a_newer_shortcut_moves_the_window_to_the_other_folder() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        assert_eq!(see(&m, 1, SKP).folder.as_deref(), Some("Waduk Sari"));
        m.resolve(1, SKP, |_, _| found(IN_B, 20, true));
        assert_eq!(see(&m, 1, SKP).folder.as_deref(), Some("RS TUV"));
    }

    #[test]
    fn another_window_keeps_its_own_folder() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        m.resolve(2, SKP, |_, _| found(IN_B, 20, true));
        m.resolve(1, SKP, |_, _| found(IN_B, 20, true));
        assert_eq!(see(&m, 1, SKP).folder.as_deref(), Some("Waduk Sari"));
        assert_eq!(see(&m, 2, SKP).folder.as_deref(), Some("RS TUV"));
    }

    #[test]
    fn an_uncertain_folder_hides_no_twin() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, false));
        let v = see(&m, 1, SKP);
        assert_eq!(ids(&v), ["a", "b"]);
        assert_eq!(v.from, [None, Some("RS TUV".into())]);
        assert_eq!(v.label(), "Denah · Waduk Sari");
        m.resolve(2, SKP, |_, _| found(IN_A, 10, true));
        assert_eq!(ids(&see(&m, 2, SKP)), ["a"]);
    }

    #[test]
    fn a_moved_folder_still_finds_its_notes() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(r"D:\Arsip\Denah.skp", 10, true));
        let v = see(&m, 1, SKP);
        assert_eq!(ids(&v), ["a", "b"]);
        assert_eq!(v.from, [Some("Waduk Sari".into()), Some("RS TUV".into())]);
    }

    #[test]
    fn redraws_do_not_use_up_the_lookup() {
        let mut m = Memory::default();
        for _ in 0..30 {
            assert_eq!(see(&m, 1, SKP).folder, None);
        }
        for _ in 0..30 {
            m.resolve(1, SKP, |_, _| None);
        }
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        assert_eq!(see(&m, 1, SKP).folder.as_deref(), Some("Waduk Sari"));
    }

    #[test]
    fn an_answer_survives_unsaved_marks_and_the_real_task_id() {
        let t0 = dt("2026-12-24T10:00:00");
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        let v = see(&m, 1, SKP);
        m.acknowledge(&v, t0);
        let unsaved = "Denah* - SketchUp 2026";
        m.resolve(1, unsaved, |_, _| None);
        assert_eq!((see(&m, 1, unsaved).folder.as_deref(), see(&m, 1, unsaved).glow), (Some("Waduk Sari"), Glow::Steady));
        // the server gave the task its real id
        let mut synced = cache(&[("real", IN_A, false)]);
        synced.tasks[0].title = "a".into();
        assert_eq!(m.look(&synced, 1, SKP, t0, false).unwrap().glow, Glow::Steady);
        // the same note seen without a folder is the same answer
        assert_eq!(m.view(&cache(&[("a", IN_A, false)]), "Denah", None, false, t0, false).unwrap().glow, Glow::Steady);
    }

    #[test]
    fn answers_dim_after_five_minutes_and_come_back() {
        let c = cache(&[("a", "Waduk Sari", false)]);
        let title = "Waduk Sari";
        let t0 = dt("2026-12-24T10:00:00");
        let glow = |m: &Memory, c: &AppCache, at: &str, hourly| m.view(c, title, None, true, dt(at), hourly).unwrap().glow;
        let mut m = Memory::default();
        let v = m.view(&c, title, None, true, t0, false).unwrap();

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
