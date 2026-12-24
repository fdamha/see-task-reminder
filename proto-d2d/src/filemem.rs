//! File memory: which file is in front, which notes belong to it, and how the notch should glow.
//! The clock is passed in, so the rules are tested without waiting.

use chrono::{Duration, NaiveDate, NaiveDateTime};
use see_core::models::{AppCache, TaskItem};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::recent::{Found, Lookup};

/// Breathing stops after this long without mouse or keyboard input.
pub const IDLE_PAUSE_SEC: u64 = 60;
/// One breath.
pub const BREATH_SEC: f32 = 2.0;
/// After an answer the light stays on, still, for this long.
const STEADY_MIN: i64 = 5;
/// "Nanti".
const LATER_MIN: i64 = 30;
/// A project's light is one visit: looking away for longer than this ends it for the day.
const AWAY_MIN: i64 = 10;
/// Pictures carry file notes but never wake a project's.
const PICTURES: [&str; 3] = ["jpg", "jpeg", "png"];
/// "Nyala lagi tiap jam".
const RELIGHT_MIN: i64 = 60;
/// A linked file opened from a window that does not name it keeps the notch this long.
const RECENT_MIN: i64 = 10;
/// Looks a file must be missing from to count as closed: titles flicker while apps work.
const MISSES: u8 = 2;
const STAMP: &str = "%Y-%m-%dT%H:%M:%S";

/// Endings of the work files; any other dot belongs to the name.
const EXTS: [&str; 16] = ["skp", "dwg", "dxf", "pdf", "xlsx", "xls", "docx", "doc", "pptx", "ppt", "psd", "ai", "cdr", "jpg", "jpeg", "png"];
/// Apps whose titles quote file names people sent.
const CHATS: [&str; 6] = ["WhatsApp", "Discord", "Slack", "Microsoft Teams", "Telegram", "Claude"];
/// Names too many unrelated files carry.
const COMMON: [&str; 15] = ["denah", "gambar", "drawing", "drawing1", "model", "baru", "new", "file", "scan", "foto", "image", "layout", "book1", "document1", "presentation1"];

fn known_ext(e: &str) -> Option<&'static str> {
    EXTS.into_iter().find(|k| k.eq_ignore_ascii_case(e))
}

fn split_ext(file: &str) -> (&str, Option<&'static str>) {
    match file.rsplit_once('.').map(|(stem, e)| (stem, known_ext(e))) {
        Some((stem, Some(ext))) => (stem, Some(ext)),
        _ => (file, None),
    }
}

/// The file a window title shows.
pub struct Titled {
    /// Without extension.
    pub name: String,
    pub ext: &'static str,
    /// The extension is visible in the title.
    pub shown: bool,
    pub path: Option<PathBuf>,
    pub browser: bool,
}

fn full_path(s: &str) -> bool {
    s.starts_with(r"\\") || s.get(1..3) == Some(r":\") && s.starts_with(|c: char| c.is_ascii_alphabetic())
}

/// Where the last known ending of `text` starts (its dot), and which one it is.
fn last_ext(text: &str) -> Option<(usize, &'static str)> {
    // ASCII lowercasing keeps the byte positions
    let lower = text.to_ascii_lowercase();
    lower.rmatch_indices('.').find_map(|(i, _)| {
        let rest = &lower[i + 1..];
        let fits = |e: &&str| rest.strip_prefix(*e).is_some_and(|after| after.is_empty() || after.starts_with([' ', '*', '@', '[', '(', ':', ']']));
        EXTS.into_iter().find(fits).map(|e| (i, e))
    })
}

/// `None` = not a saved work file.
pub fn parse_title(title: &str) -> Option<Titled> {
    let title = title.strip_suffix(" (Not Responding)").unwrap_or(title);
    let last = title.rsplit_once(" - ");
    let own = last.and_then(|(head, app)| match app {
        a if a.starts_with("SketchUp") => Some((head, "skp")),
        a if a.starts_with("PDF-XChange") => Some((head, "pdf")),
        _ => None,
    });
    if let Some((head, ext)) = own {
        // a trailing "*" marks unsaved changes
        let name = head.trim().trim_end_matches('*').trim_end();
        if !full_path(name) {
            let (stem, e) = split_ext(name);
            let shown = e == Some(ext);
            let name = if shown { stem } else { name };
            return (!name.is_empty() && name != "Untitled").then(|| Titled { name: name.to_owned(), ext, shown, path: None, browser: false });
        }
    }
    // a folder listing and a mail subject carry file names without being the file
    if last.is_some_and(|(_, app)| app == "File Explorer" || app.contains("Outlook") || app.contains("Thunderbird")) {
        return None;
    }
    let app = last.map_or(title, |(_, app)| app);
    let app = app.rsplit(" | ").next().unwrap_or(app);
    if CHATS.iter().any(|c| app.strip_prefix(c).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '.']))) {
        return None;
    }
    // The app's own part is left out unless the file is in it, and so is what follows "@" (zoom, layer).
    // Within the rest the whole text is searched: file and folder names contain " - " themselves.
    let body = match last {
        Some((head, app)) if last_ext(app).is_none() => head,
        _ => title,
    };
    let body = body.split(" @ ").next().unwrap_or(body);
    let (dot, ext) = last_ext(body)?;
    let end = dot + 1 + ext.len();
    let mut head = &title[..dot];
    if let Some((_, inside)) = head.split_once(" - [") {
        head = inside;
    } else if let Some((_, after)) = head.split_once(" - ").filter(|_| head.starts_with("Corel")) {
        head = after;
    }
    let head = head.strip_prefix('[').unwrap_or(head).trim();
    let (name, path) = if full_path(head) {
        (head.rsplit('\\').next()?, Some(PathBuf::from(format!("{head}{}", &title[dot..end]))))
    } else if head.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']) {
        return None;
    } else {
        (head, None)
    };
    // Edge writes a zero-width space inside "Microsoft Edge", so only "Edge" is searched.
    let app = title[end..].rsplit(" - ").next().unwrap_or_default();
    let browser = ["Chrome", "Firefox", "Edge", "Brave", "Opera"].iter().any(|b| app.contains(b));
    (!name.is_empty() && name != "Untitled").then(|| Titled { name: name.to_owned(), ext, shown: true, path, browser })
}

/// A dialog or palette in front of the file: its title says nothing about which file that is.
fn passing(title: &str) -> bool {
    let title = title.strip_suffix(" (Not Responding)").unwrap_or(title);
    ["AutoCAD", "Layer", "Properties", "Save Drawing As", "AutoCAD Alert", "Opening", "Opening - Excel", "Opening - PowerPoint", "Opening - Word"].contains(&title)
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

/// (folder, name key, extension) of a stored link or of the file in front: a full path, or a bare name.
fn identity(id: &str) -> (Option<String>, String, Option<&'static str>) {
    let (folder, file) = match id.rsplit_once('\\') {
        Some((folder, file)) => (Some(folder.to_lowercase()), file),
        None => (None, id),
    };
    let (stem, ext) = split_ext(file);
    (folder, key(stem), ext)
}

/// A PDF goes with its drawing. A link without extension is v0.8.0 data, which knew only skp and pdf.
fn kinds(a: Option<&str>, b: Option<&str>) -> bool {
    let drawing = |e| matches!(e, Some("skp" | "dwg" | "dxf"));
    a == b
        || (a == Some("pdf") && drawing(b))
        || (b == Some("pdf") && drawing(a))
        || (a.is_none() && matches!(b, Some("skp" | "pdf")))
        || (b.is_none() && matches!(a, Some("skp" | "pdf")))
}

fn alike(a: &str, b: &str) -> bool {
    let ((_, ka, ea), (_, kb, eb)) = (identity(a), identity(b));
    ka == kb && kinds(ea, eb)
}

/// Alike, and the same folder when both are known. A PDF may sit one folder below its model
/// (the client's marked-up copy).
fn same_file(a: &str, b: &str) -> bool {
    let (fa, fb) = (identity(a).0, identity(b).0);
    let pdf = |id: &str| id.to_lowercase().ends_with(".pdf");
    let below = |child: &str, parent: &str| child.rsplit_once('\\').is_some_and(|(up, _)| up == parent);
    alike(a, b)
        && match (fa, fb) {
            (Some(fa), Some(fb)) => fa == fb || (pdf(a) && below(&fa, &fb)) || (pdf(b) && below(&fb, &fa)),
            _ => true,
        }
}

/// Whether `file` (a full path) lies in `folder` or below it.
fn inside(file: &str, folder: &str) -> bool {
    let folder = folder.trim_end_matches('\\').to_lowercase();
    !folder.is_empty() && file.to_lowercase().strip_prefix(&folder).is_some_and(|rest| rest.starts_with('\\'))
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
    /// Its full path, when surely known and the file wakes project notes.
    pub project: Option<String>,
    /// Notes of the file first, then notes of its project.
    pub notes: Vec<TaskItem>,
    /// Per note: the folder it was attached in, when that is not surely this file's.
    pub from: Vec<Option<String>>,
    pub glow: Glow,
    /// Full paths to pick from while the folder is unknown: at most 3, newest first.
    pub choices: Vec<String>,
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

/// (window, lowercase name, extension)
type Slot = (isize, String, &'static str);

/// Whole or not at all: a half-written file would forget everything in it.
fn save(path: &Path, value: &impl Serialize) {
    if let Ok(json) = serde_json::to_vec(value) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
struct Known {
    path: String,
    /// The user picked it, so it stays certain.
    chosen: bool,
}

/// A window showing a file with open notes.
struct Open {
    win: isize,
    /// Lowercase "name.ext".
    file: String,
    name: String,
    notes: Vec<String>,
    missed: u8,
}

/// These apps keep one file per window, so another file in the title means this one was closed.
/// Elsewhere (PDF, CAD, images) it may only be another tab.
fn one_file_per_window(title: &str) -> bool {
    title.rsplit_once(" - ").is_some_and(|(_, app)| app.starts_with("SketchUp") || ["Excel", "PowerPoint", "Word"].contains(&app))
}

/// Does a window that no longer shows a saved file still hold the one it showed? A new or start
/// tab says yes; only the bare app name, or a one-file app, says the file is gone.
fn still_holds(title: &str, file: &str) -> bool {
    if passing(title) {
        return true;
    }
    match parse_title(title) {
        Some(t) => format!("{}.{}", t.name, t.ext).to_lowercase() == file || !one_file_per_window(title),
        None => !one_file_per_window(title) && (title.contains(" - ") || title.contains('@')),
    }
}

/// What all open windows and the Recent list last showed.
#[derive(Default)]
struct Watch {
    open: Vec<Open>,
    /// Name and note ids of files just closed, waiting to be told.
    closed: Vec<(String, Vec<String>)>,
    /// Note id to the day it was told: once is enough.
    told: BTreeMap<String, NaiveDate>,
    /// A linked file opened lately that no window title names.
    recent: Option<(PathBuf, NaiveDateTime)>,
    /// Write time of the newest Recent shortcut already seen.
    mark: Option<SystemTime>,
}

fn titled(path: &Path) -> Option<Titled> {
    let file = path.to_str()?.rsplit('\\').next()?;
    let (stem, ext) = split_ext(file);
    Some(Titled { name: stem.to_owned(), ext: ext?, shown: true, path: Some(path.to_path_buf()), browser: false })
}

#[derive(Default)]
pub struct Memory {
    watch: Watch,
    answers: BTreeMap<String, Answer>,
    path: Option<PathBuf>,
    /// Where the file of each window lives.
    folders: BTreeMap<Slot, Found>,
    /// Lowercase "name.ext" to the full path it was last found at; kept across restarts.
    known: BTreeMap<String, Known>,
    /// Folders to choose from, for the slots still unsettled.
    asks: BTreeMap<Slot, Vec<String>>,
    /// The last title of each window that named a file.
    titles: BTreeMap<isize, String>,
    /// Lowercase project folder to when its notes were last in front, on the day they lit.
    projects: BTreeMap<String, String>,
    /// "Sedang kerjakan ini": the link the user picked. Never saved, so it ends when See closes.
    manual: Option<String>,
}

/// The files open notes are attached to, each once, in list order.
pub fn linked(cache: &AppCache) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for file in cache.tasks.iter().filter(|t| !t.completed).filter_map(|t| cache.task_files.get(&t.id)) {
        if !out.iter().any(|f| f.to_lowercase() == file.to_lowercase()) {
            out.push(file);
        }
    }
    out
}

impl Memory {
    pub fn load() -> Self {
        Self::at(see_core::storage::app_data_dir().ok().map(|d| d.join("files.json")))
    }

    fn at(path: Option<PathBuf>) -> Self {
        let answers = path.as_deref().map(read).unwrap_or_default();
        let known = path.as_ref().map(|p| read(&p.with_file_name("folders.json"))).unwrap_or_default();
        let projects = path.as_ref().map(|p| read(&p.with_file_name("projects.json"))).unwrap_or_default();
        Self { answers, known, projects, path, ..Self::default() }
    }

    fn chosen(&self, file: &str, path: &Path) -> bool {
        self.known.get(file).is_some_and(|k| k.chosen && path.to_string_lossy() == k.path.as_str())
    }

    fn remember(&mut self, file: String, path: &Path, chosen: bool) {
        let new = Known { path: path.to_string_lossy().into_owned(), chosen };
        if self.known.get(&file) != Some(&new) {
            self.known.insert(file, new);
            if let Some(p) = &self.path {
                save(&p.with_file_name("folders.json"), &self.known);
            }
        }
    }

    /// Ask `find` where the file of this window is, and keep the answer.
    pub fn resolve(&mut self, win: isize, title: &str, find: impl Fn(&Titled, &str) -> Lookup) {
        if passing(title) {
            return;
        }
        // "[Start]" or "Untitled": the file was closed, a later dialog must not bring it back
        let Some(t) = parse_title(title) else {
            self.titles.remove(&win);
            return;
        };
        self.titles.insert(win, title.to_owned());
        let Lookup { found, choices } = find(&t, title);
        let slot = (win, t.name.to_lowercase(), t.ext);
        let file = format!("{}.{}", slot.1, t.ext);
        if let Some(mut new) = found {
            if let Some(old) = self.folders.get(&slot) {
                // a later shortcut replaces the folder, unless another window already took it
                let taken = self.folders.iter().any(|(s, f)| *s != slot && f.path == new.path && f.written >= new.written);
                if new.written <= old.written || taken {
                    return;
                }
                new.fresh |= old.fresh && old.path == new.path;
            }
            let chosen = self.chosen(&file, &new.path);
            if !t.browser || new.fresh {
                self.remember(file, &new.path, chosen);
            }
            new.fresh |= chosen;
            self.asks.remove(&slot);
            self.folders.insert(slot, new);
        } else if !self.folders.contains_key(&slot) {
            if let Some(k) = self.known.get(&file) {
                let found = Found { path: k.path.as_str().into(), written: UNIX_EPOCH, fresh: k.chosen };
                self.asks.remove(&slot);
                self.folders.insert(slot, found);
            } else if choices.is_empty() {
                self.asks.remove(&slot);
            } else {
                self.asks.insert(slot, choices.iter().map(|p| p.to_string_lossy().into_owned()).collect());
            }
        }
    }

    /// `Some` = work on this file whatever is in front; `None` = back to recognising.
    pub fn set_manual(&mut self, link: Option<String>) {
        self.manual = link;
    }

    /// The hand-picked file if there is one, else `look` at the window in front.
    pub fn current(&self, cache: &AppCache, front: Option<(isize, &str)>, now: NaiveDateTime, hourly: bool) -> Option<FileView> {
        let Some(link) = &self.manual else {
            let (win, title) = front?;
            return self.look(cache, win, title, now, hourly);
        };
        let file = link.rsplit('\\').next().unwrap_or(link);
        let name = split_ext(file).0.to_owned();
        let titled = Titled { name: name.clone(), ext: "", shown: true, path: None, browser: false };
        // a name made of version words only has nothing to compare: still show it, so it can be stopped
        let bare = || FileView { id: link.clone(), name, folder: folder_name(link), project: None, notes: Vec::new(), from: Vec::new(), glow: Glow::Off, choices: Vec::new() };
        Some(self.view(cache, &titled, Some(Path::new(link)), true, now, hourly).unwrap_or_else(bare))
    }

    /// The user picked one of `view.choices`.
    pub fn choose(&mut self, view: &FileView, path: &str) {
        if !view.choices.iter().any(|c| c == path) {
            return;
        }
        let Some(file) = Path::new(path).file_name().map(|f| f.to_string_lossy().to_lowercase()) else { return };
        let slots: Vec<Slot> = self.asks.keys().filter(|s| format!("{}.{}", s.1, s.2) == file).cloned().collect();
        let written = SystemTime::now();
        for slot in slots {
            self.asks.remove(&slot);
            // the user said so: as certain as a file just opened
            self.folders.insert(slot, Found { path: path.into(), written, fresh: true });
        }
        self.remember(file, Path::new(path), true);
    }

    /// `view` for a window, with what `resolve` last learnt about it.
    pub fn look(&self, cache: &AppCache, win: isize, title: &str, now: NaiveDateTime, hourly: bool) -> Option<FileView> {
        let title = if passing(title) { self.titles.get(&win)? } else { title };
        let t = parse_title(title)?;
        let slot = (win, t.name.to_lowercase(), t.ext);
        let found = self.folders.get(&slot);
        let fresh = found.is_some_and(|f| f.fresh);
        // a browser tab shows any download: only the one just recorded is taken for the work file
        if t.browser && !fresh {
            return None;
        }
        let mut view = self.view(cache, &t, found.map(|f| f.path.as_path()), fresh, now, hourly)?;
        if found.is_none() {
            view.choices = self.asks.get(&slot).cloned().unwrap_or_default();
        }
        Some(view)
    }

    /// Linked files open in any of `windows` (every window, minimised too), and note which were closed.
    pub fn sweep(&mut self, cache: &AppCache, windows: &[(isize, String)], now: NaiveDateTime, hourly: bool) -> Vec<FileView> {
        let mut views: Vec<FileView> = Vec::new();
        let mut open: Vec<Open> = Vec::new();
        let mut named: Vec<String> = Vec::new();
        for (win, title) in windows {
            // a browser tab comes and goes with every click: not a work file being open
            if parse_title(title).is_some_and(|t| t.browser) {
                continue;
            }
            named.extend(parse_title(title).map(|t| format!("{}.{}", t.name, t.ext)));
            let shown = self.look(cache, *win, title, now, hourly).filter(|v| !v.notes.is_empty());
            let Some(view) = shown else { continue };
            let Some(t) = parse_title(if passing(title) { self.titles.get(win).map_or(title, String::as_str) } else { title }) else { continue };
            let notes = view.notes.iter().map(|n| n.id.clone()).collect();
            open.push(Open { win: *win, file: format!("{}.{}", t.name, t.ext).to_lowercase(), name: view.name.clone(), notes, missed: 0 });
            if views.iter().all(|v| v.id != view.id) {
                views.push(view);
            }
        }
        for mut old in std::mem::take(&mut self.watch.open) {
            if open.iter().any(|o| o.file == old.file) {
                continue;
            }
            let held = windows.iter().find(|(w, _)| *w == old.win).is_some_and(|(_, title)| still_holds(title, &old.file));
            old.missed = if held { 0 } else { old.missed + 1 };
            if old.missed < MISSES {
                open.push(old);
            } else {
                self.watch.closed.push((old.name, old.notes));
            }
        }
        self.watch.open = open;
        // once a title names it, the usual recognition has it
        if let Some((path, _)) = &self.watch.recent {
            if titled(path).is_some_and(|r| named.iter().any(|n| alike(n, &format!("{}.{}", r.name, r.ext)))) {
                self.watch.recent = None;
            }
        }
        views
    }

    /// What to say about files closed with notes still open; each note is told once a day.
    pub fn take_closed(&mut self, cache: &AppCache, today: NaiveDate) -> Option<String> {
        self.watch.told.retain(|_, day| *day == today);
        let mut said = Vec::new();
        for (name, ids) in std::mem::take(&mut self.watch.closed) {
            // still open elsewhere, ticked or unlinked since: nothing to say
            let due: Vec<&TaskItem> = cache
                .tasks
                .iter()
                .filter(|t| !t.completed && ids.contains(&t.id) && cache.task_files.contains_key(&t.id))
                .filter(|t| !self.watch.told.contains_key(&t.id) && !self.watch.open.iter().any(|o| o.notes.contains(&t.id)))
                .collect();
            let Some(first) = due.first() else { continue };
            let more = if due.len() > 1 { format!(" (+{} lagi)", due.len() - 1) } else { String::new() };
            said.push(format!("{name} ditutup, belum beres: {}{more}", first.title));
            self.watch.told.extend(due.iter().map(|t| (t.id.clone(), today)));
        }
        (!said.is_empty()).then(|| said.join("\n"))
    }

    pub fn recent_mark(&mut self) -> &mut Option<SystemTime> {
        &mut self.watch.mark
    }

    /// Files Windows just recorded as opened; the last one with notes is kept.
    pub fn opened(&mut self, cache: &AppCache, paths: &[PathBuf], now: NaiveDateTime) {
        for path in paths {
            let noted = titled(path).and_then(|t| self.view(cache, &t, Some(path), true, now, false)).is_some_and(|v| !v.notes.is_empty());
            if noted {
                self.watch.recent = Some((path.clone(), now));
            }
        }
    }

    /// The linked file opened lately from a window that does not name it.
    pub fn recent_view(&self, cache: &AppCache, now: NaiveDateTime, hourly: bool) -> Option<FileView> {
        let (path, _) = self.watch.recent.as_ref().filter(|(_, at)| now >= *at && now - *at < Duration::minutes(RECENT_MIN))?;
        self.view(cache, &titled(path)?, Some(path), true, now, hourly).filter(|v| !v.notes.is_empty())
    }

    /// Notes linked to the app in front (`key` as made by `system.rs` for the link).
    pub fn app_view(&self, cache: &AppCache, key: &str, now: NaiveDateTime, hourly: bool) -> Option<FileView> {
        let mut name = None;
        let notes: Vec<TaskItem> = cache
            .tasks
            .iter()
            .filter(|t| !t.completed)
            .filter(|t| {
                let link = cache.task_apps.get(&t.id).filter(|a| a.key == key);
                name = name.take().or_else(|| link.map(|a| a.name.clone()));
                link.is_some()
            })
            .cloned()
            .collect();
        let name = name?;
        let glows: Vec<Glow> = notes.iter().map(|n| self.glow(cache, n, now, hourly)).collect();
        let glow = [Glow::Breathe, Glow::Steady].into_iter().find(|g| glows.contains(g)).unwrap_or(Glow::Off);
        let from = vec![None; notes.len()];
        Some(FileView { id: key.to_owned(), name, folder: None, project: None, notes, from, glow, choices: Vec::new() })
    }

    fn answered(&self, cache: &AppCache, note: &TaskItem) -> Option<&Answer> {
        self.answers.get(&note.id).or_else(|| {
            let gone = |id: &str| !cache.tasks.iter().any(|t| t.id == id);
            let same = |a: &Answer| a.project == note.project_id && a.title == note.title;
            self.answers.iter().find(|(id, a)| same(a) && gone(id)).map(|(_, a)| a)
        })
    }

    fn glow(&self, cache: &AppCache, note: &TaskItem, now: NaiveDateTime, hourly: bool) -> Glow {
        let Some(a) = self.answered(cache, note) else { return Glow::Breathe };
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

    /// This project already had its light today, and that visit is over.
    fn spent(&self, folder: &str, now: NaiveDateTime) -> bool {
        let seen = self.projects.get(&folder.to_lowercase()).and_then(|s| NaiveDateTime::parse_from_str(s, STAMP).ok());
        seen.is_some_and(|s| s.date() == now.date() && now - s > Duration::minutes(AWAY_MIN))
    }

    /// A project note lights once a day; only a time the user asked for lights it again.
    fn project_glow(&self, cache: &AppCache, note: &TaskItem, folder: &str, now: NaiveDateTime) -> Glow {
        let parse = |s: &str| NaiveDateTime::parse_from_str(s, STAMP).ok();
        if let Some((a, at)) = self.answered(cache, note).and_then(|a| Some((a, parse(&a.at)?))) {
            if now >= at && now - at < Duration::minutes(STEADY_MIN) {
                return Glow::Steady;
            }
            match a.until.as_deref().and_then(parse) {
                Some(until) if now < until => return Glow::Off,
                Some(until) if until.date() == now.date() => return Glow::Breathe,
                None if at.date() == now.date() => return Glow::Off,
                _ => {}
            }
        }
        if self.spent(folder, now) { Glow::Off } else { Glow::Breathe }
    }

    /// The notch showed `view`: its projects have had today's light.
    pub fn project_seen(&mut self, cache: &AppCache, view: &FileView, now: NaiveDateTime) {
        if view.project.is_none() {
            return;
        }
        let stamp = now.format(STAMP).to_string();
        let mut changed = false;
        for folder in view.notes.iter().filter_map(|n| cache.task_folders.get(&n.id)) {
            if !inside(&view.id, folder) || self.spent(folder, now) {
                continue;
            }
            // on disk to the minute is enough
            let old = self.projects.insert(folder.to_lowercase(), stamp.clone());
            changed |= old.is_none_or(|o| o.get(..16) != stamp.get(..16));
        }
        if changed {
            if let Some(p) = &self.path {
                save(&p.with_file_name("projects.json"), &self.projects);
            }
        }
    }

    /// What the file in front asks to show. `file` comes from the window title, `path` is where
    /// it was opened from, if that could be found out; `certain` says the path is not a guess.
    pub fn view(
        &self,
        cache: &AppCache,
        file: &Titled,
        path: Option<&Path>,
        certain: bool,
        now: NaiveDateTime,
        hourly: bool,
    ) -> Option<FileView> {
        let wanted = key(&file.name);
        if wanted.is_empty() {
            return None;
        }
        let id = path.map_or_else(|| format!("{}.{}", file.name, file.ext), |p| p.to_string_lossy().into_owned());
        let folder = folder_name(&id);
        // A short or common bare name proves nothing: only a note attached to this very id counts.
        let vague = !file.shown && !certain && (wanted.chars().count() <= 2 || COMMON.contains(&wanted.as_str()));
        let exact = |f: &str| f.to_lowercase() == id.to_lowercase();
        let named: Vec<(&TaskItem, &String)> = cache
            .tasks
            .iter()
            .filter(|t| !t.completed)
            .filter_map(|t| Some((t, cache.task_files.get(&t.id)?)))
            .filter(|(_, f)| if vague { exact(f) } else { alike(f, &id) })
            .collect();
        // Only a certain folder may hide namesakes elsewhere, and only if it has notes of its own.
        let narrow = certain && named.iter().any(|(_, f)| same_file(f, &id));
        let shown = named.into_iter().filter(|(_, f)| !narrow || same_file(f, &id));
        let (mut notes, mut from): (Vec<TaskItem>, Vec<Option<String>>) = shown
            .map(|(t, f)| (t.clone(), folder_name(f).filter(|_| folder.is_none() || !same_file(f, &id))))
            .unzip();
        let mut glows: Vec<Glow> = notes.iter().map(|n| self.glow(cache, n, now, hourly)).collect();
        // a guessed folder says nothing about the project
        let project = id.rsplit_once('\\').filter(|_| certain && !split_ext(&id).1.is_some_and(|e| PICTURES.contains(&e))).map(|(dir, _)| dir.to_owned());
        if project.is_some() {
            for t in cache.tasks.iter().filter(|t| !t.completed) {
                let Some(dir) = cache.task_folders.get(&t.id).filter(|dir| inside(&id, dir)) else { continue };
                if !notes.iter().any(|n| n.id == t.id) {
                    glows.push(self.project_glow(cache, t, dir, now));
                    notes.push(t.clone());
                    from.push(None);
                }
            }
        }
        let glow = [Glow::Breathe, Glow::Steady].into_iter().find(|g| glows.contains(g)).unwrap_or(Glow::Off);
        Some(FileView { id, name: file.name.clone(), folder, project, notes, from, glow, choices: Vec::new() })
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
        if let Some(p) = &self.path {
            save(p, &self.answers);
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

    fn name(t: &str) -> Option<String> {
        parse_title(t).map(|t| format!("{}.{}", t.name, t.ext))
    }

    fn skp(name: &str) -> Titled {
        Titled { name: name.into(), ext: "skp", shown: false, path: None, browser: false }
    }

    #[test]
    fn reads_the_file_name_from_the_title() {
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
            let v = Memory::default().view(&c, &skp("Denah"), path.map(Path::new), true, dt("2026-12-24T10:00:00"), false).unwrap();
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
        let v = Memory::default().view(&c, &skp("Waduk Sari final"), None, true, dt("2026-12-24T10:00:00"), false).unwrap();
        assert_eq!(v.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a"]);
        assert_eq!(v.glow, Glow::Breathe);
        let empty = Memory::default().view(&c, &skp("Lain"), None, true, dt("2026-12-24T10:00:00"), false).unwrap();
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

    const SKP: &str = "Denah Blok A - SketchUp 2026";
    const IN_A: &str = r"D:\Waduk Sari\Denah Blok A.skp";
    const IN_B: &str = r"D:\RS TUV\Denah Blok A.skp";

    /// A shortcut to `path` written `secs` after some start.
    fn found(path: &str, secs: u64, fresh: bool) -> Lookup {
        let written = UNIX_EPOCH + std::time::Duration::from_secs(secs);
        Lookup { found: Some(Found { path: path.into(), written, fresh }), choices: Vec::new() }
    }

    fn unsure() -> Lookup {
        Lookup { found: None, choices: vec![IN_A.into(), IN_B.into()] }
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
        assert_eq!(v.label(), "Denah Blok A · Waduk Sari");
        m.resolve(2, SKP, |_, _| found(IN_A, 10, true));
        assert_eq!(ids(&see(&m, 2, SKP)), ["a"]);
    }

    #[test]
    fn a_moved_folder_still_finds_its_notes() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(r"D:\Arsip\Denah Blok A.skp", 10, true));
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
            m.resolve(1, SKP, |_, _| Lookup::default());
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
        let unsaved = "Denah Blok A* - SketchUp 2026";
        m.resolve(1, unsaved, |_, _| Lookup::default());
        assert_eq!((see(&m, 1, unsaved).folder.as_deref(), see(&m, 1, unsaved).glow), (Some("Waduk Sari"), Glow::Steady));
        // the server gave the task its real id
        let mut synced = cache(&[("real", IN_A, false)]);
        synced.tasks[0].title = "a".into();
        assert_eq!(m.look(&synced, 1, SKP, t0, false).unwrap().glow, Glow::Steady);
        // the same note seen without a folder is the same answer
        assert_eq!(m.view(&cache(&[("a", IN_A, false)]), &skp("Denah Blok A"), None, false, t0, false).unwrap().glow, Glow::Steady);
    }

    #[test]
    fn answers_dim_after_five_minutes_and_come_back() {
        let c = cache(&[("a", "Waduk Sari", false)]);
        let title = "Waduk Sari";
        let t0 = dt("2026-12-24T10:00:00");
        let glow = |m: &Memory, c: &AppCache, at: &str, hourly| m.view(c, &skp(title), None, true, dt(at), hourly).unwrap().glow;
        let mut m = Memory::default();
        let v = m.view(&c, &skp(title), None, true, t0, false).unwrap();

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

    #[test]
    fn reads_titles_of_every_proven_app() {
        for (title, file) in [
            ("nama.xlsx - Excel", "nama.xlsx"),
            ("nama.pptx - PowerPoint", "nama.pptx"),
            ("nama - PDF-XChange Editor", "nama.pdf"),
            ("Autodesk AutoCAD 2024 - [nama.dxf]", "nama.dxf"),
            ("Autodesk AutoCAD 2024 - [nama.dwg]", "nama.dwg"),
            ("nama - SketchUp 2026", "nama.skp"),
            ("nama* - SketchUp 2026", "nama.skp"),
        ] {
            assert_eq!(name(title).as_deref(), Some(file), "{title}");
        }
        for title in ["Autodesk AutoCAD 2024 - [Start]", "Untitled - SketchUp 2026", "Welcome to SketchUp"] {
            assert_eq!(name(title), None, "{title}");
        }
    }

    #[test]
    fn a_hung_window_keeps_its_file() {
        assert_eq!(name("nama - SketchUp 2026 (Not Responding)").as_deref(), Some("nama.skp"));
        assert_eq!(name("Autodesk AutoCAD 2024 - [nama.dwg] (Not Responding)").as_deref(), Some("nama.dwg"));
        assert_eq!(name("nama.xlsx - Excel (Not Responding)").as_deref(), Some("nama.xlsx"));
    }

    #[test]
    fn only_known_endings_are_cut() {
        assert_eq!(name("RS v2.1 - SketchUp 2026").as_deref(), Some("RS v2.1.skp"));
        assert_eq!(name("denah.rev2 - SketchUp 2026").as_deref(), Some("denah.rev2.skp"));
        assert_eq!(name("Autodesk AutoCAD 2024 - [denah.rev2.dwg]").as_deref(), Some("denah.rev2.dwg"));
        assert_eq!(identity(r"D:\RS TUV\RS v2.1"), (Some(r"d:\rs tuv".into()), key("RS v2.1"), None));
    }

    #[test]
    fn a_title_with_a_full_path_gives_the_folder() {
        let path = |t: &str| parse_title(t).and_then(|t| Some((t.name, t.path?.to_string_lossy().into_owned())));
        let logo = ("logo".to_owned(), r"D:\Proyek\Waduk - Sari\logo.cdr".to_owned());
        assert_eq!(path(r"CorelDRAW 2024 - D:\Proyek\Waduk - Sari\logo.cdr"), Some(logo));
        let unc = ("nama".to_owned(), r"\\nas\RS TUV\nama.dwg".to_owned());
        assert_eq!(path(r"Autodesk AutoCAD 2024 - [\\nas\RS TUV\nama.dwg]"), Some(unc));
        let marked = ("nama".to_owned(), r"D:\RS TUV\nama.pdf".to_owned());
        assert_eq!(path(r"D:\RS TUV\nama.pdf * - PDF-XChange Editor"), Some(marked));
        assert_eq!(name("Waduk Sari - tapak.xlsx - Excel").as_deref(), Some("Waduk Sari - tapak.xlsx"));
        assert_eq!(name("nama.psd @ 50% (RGB/8) *").as_deref(), Some("nama.psd"));
    }

    #[test]
    fn browser_explorer_and_mail_titles() {
        let browser = |t: &str| parse_title(t).map(|t| t.browser);
        assert_eq!(browser("nama.pdf - Google Chrome"), Some(true));
        assert_eq!(browser("nama.pdf - Personal - Microsoft\u{200b} Edge"), Some(true));
        assert_eq!(browser("nama.pdf - File Explorer"), None);
        assert_eq!(browser("Re: denah.pdf - Outlook"), None);
        assert_eq!(browser("[Detail Edge.dwg]"), Some(false));
    }

    #[test]
    fn a_browser_file_shows_only_when_just_recorded() {
        let title = "nama.pdf - Google Chrome";
        let mut m = Memory::default();
        let seen = |m: &Memory| m.look(&AppCache::default(), 1, title, dt("2026-12-24T10:00:00"), false).is_some();
        assert!(!seen(&m));
        m.resolve(1, title, |_, _| found(r"D:\RS TUV\nama.pdf", 10, false));
        assert!(!seen(&m));
        m.resolve(1, title, |_, _| found(r"D:\RS TUV\nama.pdf", 20, true));
        assert!(seen(&m));
    }

    #[test]
    fn a_dialog_title_keeps_the_file() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        for title in ["AutoCAD", "Layer", "Properties", "Save Drawing As", "AutoCAD Alert", "Opening", "Opening - PowerPoint"] {
            m.resolve(1, title, |_, _| found(IN_B, 20, true));
            assert_eq!(see(&m, 1, title).id, IN_A, "{title}");
        }
        let now = dt("2026-12-24T10:00:00");
        assert!(m.look(&twins(), 1, "Autodesk AutoCAD 2024 - [Start]", now, false).is_none());
        assert!(m.look(&twins(), 2, "Layer", now, false).is_none());
        // a closed file stays closed, and a hung dialog is still a dialog
        assert!(m.look(&twins(), 1, "AutoCAD (Not Responding)", now, false).is_some());
        m.resolve(1, "Autodesk AutoCAD 2024 - [Start]", |_, _| Lookup::default());
        assert!(m.look(&twins(), 1, "Layer", now, false).is_none());
        assert!(parse_title("Waduk Sari.pdf - Outlook").is_none());
    }

    #[test]
    fn links_from_the_last_version_still_match() {
        assert!(alike("Waduk Sari", "Waduk Sari.skp"));
        assert!(alike("Waduk Sari", r"D:\RS TUV\Waduk Sari.pdf"));
        assert!(!alike("Waduk Sari", "Waduk Sari.dwg"));
        assert!(!alike("Waduk Sari", "Waduk Sari.xlsx"));
    }

    #[test]
    fn only_pdf_crosses_kinds() {
        for e in ["skp", "dwg", "dxf"] {
            assert!(alike("Waduk Sari.pdf", &format!("Waduk Sari.{e}")));
            assert!(alike(&format!("Waduk Sari.{e}"), "Waduk Sari.pdf"));
        }
        for (a, b) in [("pdf", "xlsx"), ("dwg", "dxf"), ("skp", "dwg")] {
            assert!(!alike(&format!("Waduk Sari.{a}"), &format!("Waduk Sari.{b}")), "{a} {b}");
        }
    }

    #[test]
    fn common_names_need_proof() {
        let c = cache(&[("bare", "denah", false), ("full", r"D:\RS TUV\denah.skp", false)]);
        let seen = |title: &str, path: Option<&str>, fresh| {
            let v = Memory::default().view(&c, &parse_title(title).unwrap(), path.map(Path::new), fresh, dt("2026-12-24T10:00:00"), false).unwrap();
            v.notes.into_iter().map(|n| n.id).collect::<Vec<_>>()
        };
        let title = "denah - SketchUp 2026";
        assert!(seen(title, None, false).is_empty());
        assert_eq!(seen(title, Some(r"d:\rs tuv\Denah.skp"), false), ["full"]);
        assert_eq!(seen("denah.skp - SketchUp 2026", None, false), ["bare", "full"]);
        assert_eq!(seen(title, Some(r"D:\RS TUV\denah.skp"), true), ["bare", "full"]);
    }

    #[test]
    fn the_id_is_a_path_or_name_with_ending() {
        let id = |path: Option<&str>| {
            let t = parse_title("Autodesk AutoCAD 2024 - [Waduk Sari.DWG]").unwrap();
            Memory::default().view(&AppCache::default(), &t, path.map(Path::new), false, dt("2026-12-24T10:00:00"), false).unwrap().id
        };
        assert_eq!(id(None), "Waduk Sari.dwg");
        assert_eq!(id(Some(r"D:\RS TUV\Waduk Sari.dwg")), r"D:\RS TUV\Waduk Sari.dwg");
    }

    #[test]
    fn asks_once_for_the_folder() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| unsure());
        m.resolve(2, SKP, |_, _| unsure());
        let v = see(&m, 1, SKP);
        assert_eq!(v.choices, [IN_A, IN_B]);
        m.choose(&v, r"D:\Lain\Denah Blok A.skp");
        assert_eq!(see(&m, 1, SKP).folder, None);
        m.choose(&v, IN_B);
        for win in [1, 2, 3] {
            m.resolve(win, SKP, |_, _| unsure());
            let v = see(&m, win, SKP);
            assert_eq!((v.folder.as_deref(), v.choices.len()), (Some("RS TUV"), 0), "window {win}");
        }
        // the answer also sorts out the twins, and leaves a settled window alone
        assert_eq!(ids(&see(&m, 1, SKP)), ["b"]);
        m.resolve(4, SKP, |_, _| found(IN_A, 10, true));
        m.resolve(5, SKP, |_, _| unsure());
        let mut n = Memory::default();
        n.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        n.resolve(2, SKP, |_, _| unsure());
        n.known.clear();
        n.resolve(3, SKP, |_, _| unsure());
        n.choose(&see(&n, 3, SKP), IN_B);
        assert_eq!(see(&n, 1, SKP).folder.as_deref(), Some("Waduk Sari"));
    }

    #[test]
    fn a_known_folder_is_not_asked_when_the_shortcut_ages() {
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        m.resolve(1, SKP, |_, _| unsure());
        let v = see(&m, 1, SKP);
        assert_eq!((v.folder.as_deref(), v.choices.len()), (Some("Waduk Sari"), 0));
    }

    #[test]
    fn the_answer_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("see-folders-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = || Memory::at(Some(dir.join("files.json")));
        std::fs::write(dir.join("folders.json"), "{broken").unwrap();
        let mut m = start();
        m.resolve(1, SKP, |_, _| unsure());
        let v = see(&m, 1, SKP);
        m.choose(&v, IN_B);
        let mut again = start();
        again.resolve(7, SKP, |_, _| unsure());
        let v = see(&again, 7, SKP);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((v.folder.as_deref(), v.choices.len()), (Some("RS TUV"), 0));
    }

    #[test]
    fn a_file_called_opening_is_not_a_dialog() {
        let name = parse_title("Opening Ceremony.pptx - PowerPoint").map(|t| t.name);
        assert_eq!(name.as_deref(), Some("Opening Ceremony"));
        assert!(!passing("Opening Ceremony.pptx - PowerPoint"));
    }

    #[test]
    fn the_answer_still_tells_twins_apart_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("see-chosen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = || Memory::at(Some(dir.join("files.json")));
        let mut m = start();
        m.resolve(1, SKP, |_, _| unsure());
        let v = see(&m, 1, SKP);
        m.choose(&v, IN_B);
        let mut again = start();
        again.resolve(7, SKP, |_, _| unsure());
        assert_eq!(ids(&see(&again, 7, SKP)), ["b"]);
        // a single old shortcut to the same place does not undo what the user said
        let mut later = start();
        later.resolve(8, SKP, |_, _| found(IN_B, 10, false));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(ids(&see(&later, 8, SKP)), ["b"]);
    }

    #[test]
    fn chat_windows_are_not_files() {
        for title in ["foto.jpg - Discord", "Claude.ai", "foto.jpg - WhatsApp", "denah.pdf - Slack", "denah.pdf | Microsoft Teams", "denah.pdf - Telegram", "denah.pdf - Claude"] {
            assert!(parse_title(title).is_none(), "{title}");
        }
        assert_eq!(parse_title("Autodesk AutoCAD 2024 - [Claude.dwg]").map(|t| t.name).as_deref(), Some("Claude"));
    }

    #[test]
    fn the_last_ending_before_the_app_wins() {
        let read = |title: &str| parse_title(title).map(|t| format!("{}.{}", t.name, t.ext));
        assert_eq!(read("Dr.ai Clinic.xlsx - Excel").as_deref(), Some("Dr.ai Clinic.xlsx"));
        assert_eq!(read("poster.psd @ 50% (logo.png, RGB/8) *").as_deref(), Some("poster.psd"));
        assert_eq!(read(r"CorelDRAW 2024 - D:\Proyek\Export.pdf (2026)\logo.cdr").as_deref(), Some("logo.cdr"));
    }

    const SHEET: &str = "Anggaran.xlsx - Excel";

    fn sweep(m: &mut Memory, c: &AppCache, windows: &[(isize, &str)]) -> Vec<String> {
        let windows: Vec<(isize, String)> = windows.iter().map(|(w, t)| (*w, (*t).to_owned())).collect();
        m.sweep(c, &windows, dt("2026-12-24T10:00:00"), false).into_iter().map(|v| v.name).collect()
    }

    fn told(m: &mut Memory, c: &AppCache) -> Option<String> {
        m.take_closed(c, dt("2026-12-24T10:00:00").date())
    }

    #[test]
    fn closing_tells_once_and_minimising_is_not_closing() {
        let c = cache(&[("a", "Anggaran.xlsx", false), ("b", "Anggaran.xlsx", false)]);
        let mut m = Memory::default();
        // a minimised window is still enumerated with its title
        assert_eq!(sweep(&mut m, &c, &[(1, SHEET), (2, "Berkas")]), ["Anggaran"]);
        for _ in 0..3 {
            assert_eq!(sweep(&mut m, &c, &[(1, SHEET)]), ["Anggaran"]);
            assert_eq!(told(&mut m, &c), None);
        }
        sweep(&mut m, &c, &[]);
        assert_eq!(told(&mut m, &c), None);
        sweep(&mut m, &c, &[]);
        assert_eq!(told(&mut m, &c).as_deref(), Some("Anggaran ditutup, belum beres: a (+1 lagi)"));
        // opened and closed again the same day: silent
        for windows in [&[(3, SHEET)][..], &[], &[], &[]] {
            sweep(&mut m, &c, windows);
            assert_eq!(told(&mut m, &c), None);
        }
    }

    #[test]
    fn a_tab_switch_or_a_twin_window_is_not_closing() {
        let c = cache(&[("a", "denah blok.pdf", false), ("x", "Anggaran.xlsx", false)]);
        let pdf = "denah blok - PDF-XChange Editor";
        let mut m = Memory::default();
        sweep(&mut m, &c, &[(1, pdf), (2, SHEET), (3, SHEET)]);
        for _ in 0..3 {
            sweep(&mut m, &c, &[(1, "lain - PDF-XChange Editor"), (3, SHEET)]);
        }
        assert_eq!(told(&mut m, &c), None);
        // a workbook replaced in its own window is closed
        for _ in 0..2 {
            sweep(&mut m, &c, &[(1, pdf), (3, "Lain.xlsx - Excel")]);
        }
        assert_eq!(told(&mut m, &c).as_deref(), Some("Anggaran ditutup, belum beres: x"));
        for _ in 0..2 {
            sweep(&mut m, &c, &[(1, "PDF-XChange Editor")]);
        }
        assert_eq!(told(&mut m, &c).as_deref(), Some("denah blok ditutup, belum beres: a"));
    }

    #[test]
    fn a_start_or_untitled_tab_is_not_closing() {
        for (file, shown, other) in [
            ("denah.dwg", "Autodesk AutoCAD 2024 - [denah.dwg]", "Autodesk AutoCAD 2024 - [Start]"),
            ("denah.psd", "denah.psd @ 50% (RGB/8)", "Untitled-1 @ 100% (RGB/8)"),
            ("denah.cdr", r"CorelDRAW 2024 - D:\RS TUV\denah.cdr", "CorelDRAW 2024 - Untitled-1"),
        ] {
            let c = cache(&[("a", file, false)]);
            let mut m = Memory::default();
            assert_eq!(sweep(&mut m, &c, &[(1, shown)]), ["denah"], "{file}");
            for _ in 0..3 {
                sweep(&mut m, &c, &[(1, other)]);
            }
            assert_eq!(told(&mut m, &c), None, "{file}");
            for _ in 0..2 {
                sweep(&mut m, &c, &[]);
            }
            assert!(told(&mut m, &c).is_some(), "{file}");
        }
        for (title, gone) in [("Excel", true), ("Adobe Photoshop 2025", true), ("Untitled - SketchUp 2026", true), ("Book1 - Excel", true)] {
            assert_eq!(!still_holds(title, "a.xlsx"), gone, "{title}");
        }
    }

    #[test]
    fn a_ticked_note_is_not_told() {
        let mut c = cache(&[("a", "Anggaran.xlsx", false)]);
        let mut m = Memory::default();
        sweep(&mut m, &c, &[(1, SHEET)]);
        sweep(&mut m, &c, &[]);
        c.tasks[0].completed = true;
        sweep(&mut m, &c, &[]);
        assert_eq!(told(&mut m, &c), None);
    }

    #[test]
    fn a_recent_file_lights_until_a_title_names_it() {
        let c = cache(&[("a", r"D:\RS TUV\denah.psd", false)]);
        let t0 = dt("2026-12-24T10:00:00");
        let mut m = Memory::default();
        m.opened(&c, &[r"D:\Lain\poster.psd".into(), r"D:\RS TUV".into()], t0);
        assert!(m.recent_view(&c, t0, false).is_none());
        // a common name is proven by having just been opened
        m.opened(&c, &[r"D:\RS TUV\denah.psd".into()], t0);
        let v = m.recent_view(&c, t0, false).unwrap();
        assert_eq!((ids(&v), v.glow), (vec!["a"], Glow::Breathe));
        assert!(m.recent_view(&c, t0 + Duration::minutes(RECENT_MIN), false).is_none());
        sweep(&mut m, &c, &[(1, "Adobe Photoshop 2025")]);
        assert!(m.recent_view(&c, t0, false).is_some());
        sweep(&mut m, &c, &[(1, "denah.psd @ 50% (RGB/8)")]);
        assert!(m.recent_view(&c, t0, false).is_none());
    }

    #[test]
    fn a_linked_app_shows_its_notes_and_answers_like_a_file() {
        let mut c = cache(&[]);
        c.tasks = vec![note("a", false), note("b", true), note("c", false)];
        for (id, key) in [("a", "whatsapp.root.exe"), ("b", "whatsapp.root.exe"), ("c", "excel.exe")] {
            c.task_apps.insert(id.into(), see_core::models::AppLink { key: key.into(), name: "WhatsApp".into() });
        }
        let t0 = dt("2026-12-24T10:00:00");
        let mut m = Memory::default();
        let v = m.app_view(&c, "whatsapp.root.exe", t0, false).unwrap();
        assert_eq!((v.name.as_str(), ids(&v), v.glow), ("WhatsApp", vec!["a"], Glow::Breathe));
        assert!(m.app_view(&c, "notepad.exe", t0, false).is_none());
        m.later(&v, t0);
        let at = |min| m.app_view(&c, "whatsapp.root.exe", t0 + Duration::minutes(min), false).unwrap().glow;
        assert_eq!((at(1), at(10), at(31)), (Glow::Steady, Glow::Off, Glow::Breathe));
    }

    #[test]
    fn a_hand_picked_file_wins_until_stopped() {
        let now = dt("2026-12-24T10:00:00");
        let mut c = twins();
        c.tasks.push(note("c", false));
        c.task_files.insert("c".into(), "logo.psd".into());
        let mut m = Memory::default();
        m.resolve(1, SKP, |_, _| found(IN_A, 10, true));
        let now_on = |m: &Memory, front| m.current(&c, front, now, false);

        m.set_manual(Some("logo.psd".into()));
        for front in [Some((1, SKP)), Some((2, "Berita - Mozilla Firefox")), None] {
            let v = now_on(&m, front).unwrap();
            assert_eq!((v.id.as_str(), ids(&v), v.glow), ("logo.psd", vec!["c"], Glow::Breathe));
        }
        m.set_manual(None);
        assert_eq!(ids(&now_on(&m, Some((1, SKP))).unwrap()), ["a"]);
        assert!(now_on(&m, None).is_none());
        // a hand-picked file wakes its project; a picture never does
        let project = in_project(&["p"]);
        for (file, want) in [(r"D:\RS TUV\tapak.dwg", vec!["p"]), (r"D:\RS TUV\foto.jpg", vec![])] {
            m.set_manual(Some(file.into()));
            assert_eq!(ids(&m.current(&project, None, now, false).unwrap()), want, "{file}");
        }
        // a file whose name leaves nothing to compare can still be picked, and so stopped
        m.set_manual(Some("final v2.psd".into()));
        assert!(now_on(&m, None).unwrap().notes.is_empty());
    }

    #[test]
    fn linked_files_are_listed_once_and_only_for_open_notes() {
        let c = cache(&[("a", "Waduk Sari.skp", false), ("b", "waduk sari.SKP", false), ("c", "lama.pdf", true), ("d", "logo.psd", false)]);
        assert_eq!(linked(&c), ["Waduk Sari.skp", "logo.psd"]);
    }

    #[test]
    fn a_link_made_with_the_clip_on_a_common_name_shows() {
        let c = cache(&[("a", "denah.skp", false)]);
        let v = Memory::default().view(&c, &parse_title("denah - SketchUp 2026").unwrap(), None, false, dt("2026-12-24T10:00:00"), false).unwrap();
        assert_eq!(ids(&v), ["a"]);
    }

    const PROJECT: &str = r"D:\RS TUV";

    fn in_project(notes: &[&str]) -> AppCache {
        let mut c = AppCache::default();
        for id in notes {
            c.tasks.push(note(id, false));
            c.task_folders.insert((*id).into(), PROJECT.into());
        }
        c
    }

    fn at_path(m: &Memory, c: &AppCache, path: &str, certain: bool, at: &str) -> FileView {
        let title = format!("Autodesk AutoCAD 2024 - [{}]", path.rsplit('\\').next().unwrap());
        m.view(c, &parse_title(&title).unwrap(), Some(Path::new(path)), certain, dt(at), true).unwrap()
    }

    #[test]
    fn a_project_note_follows_its_folder_and_subfolders() {
        let c = in_project(&["p"]);
        let m = Memory::default();
        let shown = |path: &str, certain| !at_path(&m, &c, path, certain, "2026-12-24T10:00:00").notes.is_empty();
        assert!(shown(r"D:\RS TUV\tapak.dwg", true));
        assert!(shown(r"d:\rs tuv\struktur\lt 2\kolom.dwg", true));
        assert!(!shown(r"D:\RS TUV 2\tapak.dwg", true));
        assert!(!shown(r"D:\tapak.dwg", true));
        // a guessed folder keeps quiet
        assert!(!shown(r"D:\RS TUV\tapak.dwg", false));
        assert!(!shown(r"D:\RS TUV\foto lapangan.jpg", true));
        assert!(inside(r"D:\a.dwg", r"D:\"));
    }

    #[test]
    fn file_notes_come_before_project_notes() {
        let mut c = in_project(&["p", "both"]);
        c.tasks.push(note("f", false));
        c.task_files.insert("f".into(), r"D:\RS TUV\tapak.dwg".into());
        c.task_files.insert("both".into(), r"D:\RS TUV\tapak.dwg".into());
        let v = at_path(&Memory::default(), &c, r"D:\RS TUV\tapak.dwg", true, "2026-12-24T10:00:00");
        assert_eq!((ids(&v), v.from.len()), (vec!["both", "f", "p"], 3));
        assert_eq!(v.project.as_deref(), Some(PROJECT));
    }

    #[test]
    fn a_project_lights_once_a_day() {
        let dir = std::env::temp_dir().join(format!("see-project-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = || Memory::at(Some(dir.join("files.json")));
        let c = in_project(&["p"]);
        let file = r"D:\RS TUV\tapak.dwg";
        let glow = |m: &mut Memory, at: &str| {
            let v = at_path(m, &c, file, true, at);
            m.project_seen(&c, &v, dt(at));
            v.glow
        };
        let mut m = start();
        assert_eq!(glow(&mut m, "2026-12-24T09:00:00"), Glow::Breathe);
        // a short look elsewhere is the same visit
        assert_eq!(glow(&mut m, "2026-12-24T09:08:00"), Glow::Breathe);
        assert_eq!(glow(&mut m, "2026-12-24T11:00:00"), Glow::Off);
        assert_eq!(glow(&mut m, "2026-12-24T11:00:02"), Glow::Off);
        assert_eq!(glow(&mut start(), "2026-12-24T15:00:00"), Glow::Off);
        assert_eq!(glow(&mut m, "2026-12-25T08:00:00"), Glow::Breathe);

        // "Nanti" asks for it again, "Sudah tahu" does not, even with the hourly setting on
        let v = at_path(&m, &c, file, true, "2026-12-25T08:00:00");
        m.later(&v, dt("2026-12-25T08:00:00"));
        assert_eq!(glow(&mut m, "2026-12-25T08:20:00"), Glow::Off);
        assert_eq!(glow(&mut m, "2026-12-25T13:00:00"), Glow::Breathe);
        m.acknowledge(&v, dt("2026-12-25T13:00:00"));
        assert_eq!(glow(&mut m, "2026-12-25T15:00:00"), Glow::Off);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
