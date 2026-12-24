//! Data every feature reads. Features never call each other; they meet here.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use see_core::models::{AppCache, CardLayout, TaskItem};
use crate::features::{Link, NewTask};

use crate::settings::Settings;

/// How long an optimistic check/snooze survives a stale cache before reverting on failure.
const PENDING_TTL: Duration = Duration::from_secs(10);

pub const COLOR_IDS: [&str; 6] = ["amber", "blue", "coral", "plum", "sage", "teal"];
pub const COLOR_HEX: [u32; 6] = [0xf4d18c, 0xb7d4f6, 0xf3b9aa, 0xf4bdd3, 0xd9e3ac, 0xa7e3d6];
const ALL_FILL: u32 = 0xd9e3ac;
const COMPLETED_FILL: u32 = 0xcfd4dc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Urgency {
    None,
    Upcoming,
    Today,
    Overdue,
}

pub struct Tab {
    pub id: String,
    pub title: String,
    pub color: u32,
}

/// A local edit of one task (check box or title), before Google confirms it.
pub struct TaskChange {
    pub task_id: String,
    pub done: Option<bool>,
    pub title: Option<String>,
}

pub struct Shared {
    pub cache: AppCache,
    /// Local YYYY-MM-DD.
    pub today: String,
    /// Selected category: "all", "completed" or a project id.
    pub active: String,
    pub tabs: Vec<Tab>,
    pub status: String,
    pub dark: bool,
    /// Window state the drawing needs: pin button, dimmed notch, panel height (DIPs).
    pub pinned: bool,
    pub dim: bool,
    pub panel_h: f32,
    /// Height of the window; the panel is centred in it, `panel_y` below its top.
    pub win_h: f32,
    pub panel_y: f32,
    /// How long the current toast stays, for its countdown line.
    pub toast_ms: u32,
    /// The toast offers "Urungkan"; false for a plain notice.
    pub toast_undo: bool,
    pub needs_login: bool,
    /// Tab under a card being dragged.
    pub drop_hover: Option<String>,
    /// Card open in the text editor: the others are dimmed.
    pub editing_task: Option<String>,
    /// Task ids the last sync changed or added from somewhere else.
    pub changed: Vec<String>,
    /// Top of the notch inside the window (DIPs).
    pub notch_y: f32,
    /// How far the reminder card has grown out of the closed notch (0..1).
    pub card: f32,
    /// The quick-capture bar is up instead of the panel.
    pub capture: bool,
    /// Windows "Animation effects" is on (and not switched off in settings).
    pub animate: bool,
    pub settings: Settings,
    /// "system", "light" or "dark".
    pub theme_mode: String,
    /// The pointer rested long enough: draw the tooltip of the hovered hit.
    pub tooltip: bool,
    /// Progress of the hover fade-in, 0..1.
    pub hover_t: f32,
    pub done_today: usize,
    pub open_count: usize,
    pub urgency: Urgency,
    /// The work file in front and its notes ("Ingatan File").
    pub file: Option<crate::filemem::FileView>,
    /// Strength of that file's glow on the closed notch (0 = none).
    pub glow: f32,
    /// Notes linked to the app in front.
    pub app: Option<crate::filemem::FileView>,
    /// Linked files open in any window, front or not ("Masih terbuka").
    pub open: Vec<crate::filemem::FileView>,
    /// Unanswered deadline reminders, shown in the notch and the panel.
    pub reminder: Vec<crate::reminder::Alert>,
    /// Text of the undo toast; `None` = no toast.
    pub toast: Option<String>,
    /// The cache as received; `cache` is it minus `hidden`.
    source: AppCache,
    /// Tasks deleted here whose removal has not come back from the worker yet.
    hidden: Vec<String>,
    /// Tasks typed here, shown at once until the worker's copy arrives.
    adding: Vec<TaskItem>,
    added: u32,
    /// Ids of the worker's copies of those: already on screen, so no second entrance.
    pub settled: Vec<String>,
    /// The quick-add text box is open, so an empty report does not mean the user left it.
    pub drafting: bool,
    /// DIPs the draft editor has grown beyond one line.
    pub draft_extra: f32,
    /// Local check/snooze edits waiting for the worker to confirm, with expiry.
    pending_done: HashMap<String, (bool, Instant)>,
    pending_due: HashMap<String, (Option<String>, Instant)>,
    pending_time: HashMap<String, (Option<String>, Instant)>,
}

impl Shared {
    /// Whose notes the notch carries: the file before the app, and a lit one before an answered one.
    pub fn noted(&self) -> Option<&crate::filemem::FileView> {
        let noted = |v: &&crate::filemem::FileView| !v.notes.is_empty();
        let lit = |v: &&crate::filemem::FileView| noted(v) && v.glow != crate::filemem::Glow::Off;
        let (file, app) = (self.file.as_ref(), self.app.as_ref());
        file.filter(lit).or_else(|| app.filter(lit)).or_else(|| file.filter(noted))
    }

    pub fn new(panel_h: f32) -> Self {
        Self {
            cache: AppCache::default(),
            today: String::new(),
            active: "all".into(),
            tabs: Vec::new(),
            status: String::new(),
            dark: true,
            pinned: false,
            dim: false,
            panel_h,
            win_h: panel_h,
            panel_y: 0.0,
            toast_ms: 0,
            toast_undo: true,
            needs_login: false,
            drop_hover: None,
            editing_task: None,
            changed: Vec::new(),
            notch_y: (panel_h - crate::ui::NOTCH_H) * 0.5,
            capture: false,
            card: 0.0,
            animate: true,
            settings: Settings::default(),
            theme_mode: "system".into(),
            tooltip: false,
            hover_t: 1.0,
            done_today: 0,
            open_count: 0,
            urgency: Urgency::None,
            file: None,
            glow: 0.0,
            app: None,
            open: Vec::new(),
            reminder: Vec::new(),
            toast: None,
            source: AppCache::default(),
            hidden: Vec::new(),
            adding: Vec::new(),
            added: 0,
            settled: Vec::new(),
            drafting: false,
            draft_extra: 0.0,
            pending_done: HashMap::new(),
            pending_due: HashMap::new(),
            pending_time: HashMap::new(),
        }
    }

    // shortcut: a tick or delete on the stand-in before the worker answers is lost (about 1 s)
    pub fn add_pending(&mut self, new: &NewTask) {
        self.added += 1;
        let task = TaskItem {
            id: format!("tmp-add-{}", self.added),
            project_id: new.project_id.clone(),
            title: new.title.clone(),
            notes: new.notes.clone(),
            due_date: new.due.clone(),
            parent_id: None,
            completed: false,
            completed_at: None,
        };
        self.source.tasks.push(task.clone());
        self.adding.push(task);
        self.refresh();
    }

    /// The write was refused: take the oldest stand-in away.
    // shortcut: `app.rs` calls this without `raw`, so exact matching needs `raw` passed in.
    pub fn drop_pending(&mut self) {
        if !self.adding.is_empty() {
            let a = self.adding.remove(0);
            self.source.tasks.retain(|t| t.id != a.id);
            self.refresh();
        }
    }

    /// A write failed or was refused: the worker's copy wins again.
    pub fn forget_pending(&mut self) {
        self.pending_done.clear();
        self.pending_due.clear();
        self.pending_time.clear();
    }

    pub fn set_data(&mut self, cache: &AppCache, today: &str) {
        // only the stand-ins replaced by this very update skip their entrance
        self.settled.clear();
        let mut fresh: Vec<&TaskItem> = cache.tasks.iter().filter(|t| !self.source.tasks.iter().any(|o| o.id == t.id)).collect();
        let settled = &mut self.settled;
        self.adding.retain(|a| {
            let found = fresh.iter().position(|t| t.project_id == a.project_id && t.title.trim() == a.title.trim());
            if let Some(i) = found {
                settled.push(fresh.remove(i).id.clone());
            }
            found.is_none()
        });
        // local edits were already applied to `source`, so what differs came from outside
        self.changed = if self.source.tasks.is_empty() {
            Vec::new()
        } else {
            let old = &self.source.tasks;
            cache
                .tasks
                .iter()
                .filter(|t| {
                    old.iter().find(|o| o.id == t.id).is_none_or(|o| {
                        (&o.title, &o.notes, &o.due_date, o.completed) != (&t.title, &t.notes, &t.due_date, t.completed)
                    })
                })
                .map(|t| t.id.clone())
                .filter(|id| {
                    !self.settled.contains(id)
                        && !self.pending_done.contains_key(id)
                        && !self.pending_due.contains_key(id)
                })
                .collect()
        };
        self.source = cache.clone();
        // Keep optimistic check/snooze across a sync that started before the click.
        let now = Instant::now();
        self.pending_done.retain(|id, (want, until)| {
            if now >= *until {
                return false;
            }
            let Some(t) = self.source.tasks.iter_mut().find(|t| &t.id == id) else {
                return false;
            };
            if t.completed == *want {
                return false;
            }
            t.completed = *want;
            true
        });
        self.pending_due.retain(|id, (want, until)| {
            if now >= *until {
                return false;
            }
            let Some(t) = self.source.tasks.iter_mut().find(|t| &t.id == id) else {
                return false;
            };
            if t.due_date == *want {
                return false;
            }
            t.due_date = want.clone();
            true
        });
        let times = &mut self.source.task_times;
        self.pending_time.retain(|id, (want, until)| {
            if now >= *until || times.get(id) == want.as_ref() {
                return false;
            }
            match want {
                Some(t) => times.insert(id.clone(), t.clone()),
                None => times.remove(id),
            };
            true
        });
        self.source.tasks.extend(self.adding.iter().cloned());
        self.hidden.retain(|id| cache.tasks.iter().any(|t| &t.id == id));
        self.today = today.to_owned();
        self.refresh();
    }

    /// Remove a task and its subtasks from view until the delete lands or is undone.
    pub fn hide(&mut self, task_id: &str) {
        self.hidden.push(task_id.to_owned());
        self.refresh();
    }

    pub fn unhide(&mut self, task_id: &str) {
        self.hidden.retain(|id| id != task_id);
        self.refresh();
    }

    pub fn set_starred(&mut self, ids: &[String]) {
        for c in [&mut self.source, &mut self.cache] {
            c.starred_task_ids = ids.to_vec();
        }
    }

    /// `id`, or the only task with the same list and title once a temporary id was replaced.
    pub fn live_task_id(&self, id: &str, project_id: &str, title: &str) -> Option<String> {
        let tasks = &self.cache.tasks;
        if tasks.iter().any(|t| t.id == id) {
            return Some(id.to_owned());
        }
        let mut same = tasks.iter().filter(|t| t.project_id == project_id && t.title == title);
        match (same.next(), same.next()) {
            (Some(t), None) => Some(t.id.clone()),
            _ => None,
        }
    }

    /// Links ahead of the cache write.
    pub fn set_link(&mut self, task_id: &str, link: &Link) {
        for c in [&mut self.source, &mut self.cache] {
            match link {
                Link::File(file) => {
                    c.task_files.insert(task_id.to_owned(), file.clone());
                }
                Link::Folder(folder) => {
                    c.task_folders.insert(task_id.to_owned(), folder.clone());
                }
                Link::App(app) => {
                    c.task_apps.insert(task_id.to_owned(), app.clone());
                }
                Link::Clear => {
                    c.task_files.remove(task_id);
                    c.task_apps.remove(task_id);
                    c.task_folders.remove(task_id);
                }
            }
        }
    }

    pub fn set_color(&mut self, project_id: &str, color: &str) {
        self.source.project_colors.insert(project_id.to_owned(), color.to_owned());
        self.refresh();
    }

    pub fn set_due(&mut self, task_id: &str, due: Option<String>) {
        self.pending_due.insert(task_id.to_owned(), (due.clone(), Instant::now() + PENDING_TTL));
        for c in [&mut self.source, &mut self.cache] {
            if let Some(t) = c.tasks.iter_mut().find(|t| t.id == task_id) {
                t.due_date = due.clone();
            }
        }
        self.compute_stats();
    }

    /// Local reminder time, ahead of the cache write.
    pub fn set_time(&mut self, task_id: &str, time: Option<String>) {
        self.pending_time.insert(task_id.to_owned(), (time.clone(), Instant::now() + PENDING_TTL));
        for c in [&mut self.source, &mut self.cache] {
            match &time {
                Some(t) => c.task_times.insert(task_id.to_owned(), t.clone()),
                None => c.task_times.remove(task_id),
            };
        }
    }

    pub fn set_card(&mut self, task_id: &str, title: Option<&str>, notes: Option<&str>) {
        for c in [&mut self.source, &mut self.cache] {
            if let Some(t) = c.tasks.iter_mut().find(|t| t.id == task_id) {
                if let Some(title) = title {
                    t.title = title.to_owned();
                }
                if let Some(notes) = notes {
                    t.notes = (!notes.is_empty()).then(|| notes.to_owned());
                }
            }
        }
    }

    /// Local layout change, ahead of the cache write.
    pub fn set_layout(&mut self, tab: &str, task_id: &str, layout: Option<CardLayout>) {
        for c in [&mut self.source, &mut self.cache] {
            match layout.clone() {
                Some(l) => {
                    c.card_layouts.entry(tab.to_owned()).or_default().insert(task_id.to_owned(), l);
                }
                None => {
                    if let Some(m) = c.card_layouts.get_mut(tab) {
                        m.remove(task_id);
                    }
                }
            }
        }
    }

    /// `order` may be one category's cards: they trade places among themselves in the
    /// global order. Returns the whole order, which is what gets saved.
    pub fn set_order(&mut self, order: &[String]) -> Vec<String> {
        let known = &self.cache.all_tab_order;
        // unlisted cards are shown first, so that is where they sit
        let mut full: Vec<String> = self
            .cache
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none() && !t.completed && !known.contains(&t.id))
            .map(|t| t.id.clone())
            .collect();
        full.extend(known.iter().cloned());
        let mut next = order.iter();
        for slot in &mut full {
            if order.contains(slot) {
                if let Some(id) = next.next() {
                    *slot = id.clone();
                }
            }
        }
        full.extend(next.cloned());
        for c in [&mut self.source, &mut self.cache] {
            c.all_tab_order = full.clone();
        }
        full
    }

    /// The size to pin on the active tab when an edit would flip the card between
    /// note width and to-do width (old app's `getLayoutToLockOnTaskChange`).
    pub fn layout_to_lock(&self, task_id: &str, notes: Option<&str>, due: Option<Option<&str>>) -> Option<CardLayout> {
        if self.active == "completed" || self.cache.card_layouts.get(&self.active).is_some_and(|m| m.contains_key(task_id)) {
            return None;
        }
        let t = self.cache.tasks.iter().find(|t| t.id == task_id)?;
        if t.parent_id.is_some() {
            return None;
        }
        let note = |n: Option<&str>, d: Option<&str>| n.is_some_and(|n| !n.trim().is_empty()) && d.is_none();
        let before = note(t.notes.as_deref(), t.due_date.as_deref());
        let after = note(notes.or(t.notes.as_deref()), due.unwrap_or(t.due_date.as_deref()));
        (before != after).then_some(CardLayout { col_span: if before { 2 } else { 1 }, row_span: 1 })
    }

    fn refresh(&mut self) {
        self.cache = self.source.clone();
        let hidden = &self.hidden;
        self.cache.tasks.retain(|t| {
            !hidden.contains(&t.id) && !t.parent_id.as_ref().is_some_and(|p| hidden.contains(p))
        });
        let cache = &self.cache;

        let mut tabs = Vec::with_capacity(cache.projects.len() + 2);
        tabs.push(Tab { id: "all".into(), title: "Semua".into(), color: ALL_FILL });
        for (i, p) in cache.projects.iter().enumerate() {
            let color = COLOR_HEX[color_idx(&p.id, &cache.project_colors, i)];
            tabs.push(Tab { id: p.id.clone(), title: p.title.clone(), color });
        }
        tabs.push(Tab { id: "completed".into(), title: "Selesai".into(), color: COMPLETED_FILL });
        self.tabs = tabs;

        if !self.tabs.iter().any(|t| t.id == self.active) {
            self.active = "all".into();
        }
        self.compute_stats();
    }

    /// False when the id is unknown or already selected.
    pub fn select_tab(&mut self, id: &str) -> bool {
        if id == self.active || !self.tabs.iter().any(|t| t.id == id) {
            return false;
        }
        self.active = id.to_owned();
        true
    }

    /// Stats are refreshed by the next sync, not here.
    pub fn apply(&mut self, change: &TaskChange) {
        if let Some(done) = change.done {
            self.pending_done.insert(change.task_id.clone(), (done, Instant::now() + PENDING_TTL));
        }
        for c in [&mut self.source, &mut self.cache] {
            if let Some(t) = c.tasks.iter_mut().find(|t| t.id == change.task_id) {
                if let Some(done) = change.done {
                    t.completed = done;
                }
                if let Some(title) = &change.title {
                    t.title = title.clone();
                }
            }
        }
    }

    fn compute_stats(&mut self) {
        let tasks = &self.cache.tasks;
        let all_ids: HashSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
        let today = self.today.as_str();

        let (mut open, mut done_today, mut has_today, mut has_overdue) = (0, 0, false, false);
        for t in tasks {
            let is_top = t.parent_id.as_deref().is_none_or(|pid| !all_ids.contains(pid));
            if !t.completed {
                if is_top {
                    open += 1;
                }
                if let Some(due) = t.due_date.as_deref() {
                    if due < today {
                        has_overdue = true;
                    } else if due == today {
                        has_today = true;
                    }
                }
            } else if is_top && !today.is_empty() && t.completed_at.as_deref().is_some_and(|at| local_date(at) == today) {
                done_today += 1;
            }
        }

        self.open_count = open;
        self.done_today = done_today;
        self.urgency = if has_overdue {
            Urgency::Overdue
        } else if has_today {
            Urgency::Today
        } else {
            Urgency::None
        };
    }
}

/// Palette index of a project: the saved color, else by position.
pub fn color_idx(project_id: &str, colors: &HashMap<String, String>, fallback: usize) -> usize {
    colors
        .get(project_id)
        .and_then(|saved| COLOR_IDS.iter().position(|&id| id == saved))
        .unwrap_or(fallback % COLOR_IDS.len())
}

/// Local YYYY-MM-DD of an RFC 3339 timestamp (Google sends UTC).
fn local_date(at: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(at)
        .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use see_core::models::Project;

    fn task(id: &str, parent: Option<&str>, due: Option<&str>, done_at: Option<&str>) -> TaskItem {
        TaskItem {
            id: id.into(),
            project_id: "p1".into(),
            title: id.into(),
            notes: None,
            due_date: due.map(Into::into),
            parent_id: parent.map(Into::into),
            completed: done_at.is_some(),
            completed_at: done_at.map(Into::into),
        }
    }

    #[test]
    fn a_replaced_task_id_is_found_again() {
        let mut d = Shared::new(700.0);
        let task = |id: &str, title: &str| TaskItem { project_id: "p1".into(), title: title.into(), ..task(id, None, None, None) };
        d.cache.tasks = vec![task("real-1", "Denah"), task("a", "Kembar"), task("b", "Kembar")];
        assert_eq!(d.live_task_id("real-1", "p1", "lain").as_deref(), Some("real-1"));
        assert_eq!(d.live_task_id("offline-1", "p1", "Denah").as_deref(), Some("real-1"));
        assert_eq!(d.live_task_id("offline-1", "p2", "Denah"), None);
        assert_eq!(d.live_task_id("offline-1", "p1", "Kembar"), None);
    }

    #[test]
    fn links_show_at_once() {
        let mut d = Shared::new(700.0);
        let app = see_core::models::AppLink { key: "excel.exe".into(), name: "Excel".into() };
        d.set_link("t1", &Link::File("a.skp".into()));
        d.set_link("t1", &Link::App(app.clone()));
        d.set_link("t1", &Link::File("b.skp".into()));
        d.refresh();
        assert_eq!(d.cache.task_files.get("t1").map(String::as_str), Some("b.skp"));
        assert_eq!(d.cache.task_apps.get("t1"), Some(&app));
        d.set_link("t1", &Link::Clear);
        d.refresh();
        assert!(d.cache.task_files.is_empty() && d.cache.task_apps.is_empty());
    }

    #[test]
    fn tabs_stats_and_selection() {
        let mut cache = AppCache::default();
        cache.projects = vec![Project { id: "p1".into(), title: "Kerja".into() }];
        cache.tasks = vec![
            task("t1", None, Some("2026-12-19"), None),
            task("s1", Some("t1"), None, None),
            task("o1", Some("missing"), None, None),
            task("d1", None, None, Some("2026-12-20T05:00:00Z")),
        ];
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        assert_eq!(d.tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["all", "p1", "completed"]);
        assert_eq!((d.open_count, d.done_today, d.urgency), (2, 1, Urgency::Overdue));
        assert!(d.select_tab("p1"));
        assert!(!d.select_tab("p1") && !d.select_tab("nope"));
    }

    #[test]
    fn lock_only_when_width_would_flip() {
        let mut cache = AppCache::default();
        cache.tasks = vec![task("t1", None, None, None)];
        cache.tasks[0].notes = Some("isi".into());
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        let wide = Some(CardLayout { col_span: 2, row_span: 1 });
        assert_eq!(d.layout_to_lock("t1", Some(""), None), wide);
        assert_eq!(d.layout_to_lock("t1", None, Some(Some("2026-12-21"))), wide);
        assert_eq!(d.layout_to_lock("t1", Some("lain"), None), None);
        d.set_layout("all", "t1", wide.clone());
        assert_eq!(d.layout_to_lock("t1", Some(""), None), None);
    }

    #[test]
    fn typed_task_shows_at_once_and_is_replaced_not_doubled() {
        let mut d = Shared::new(600.0);
        d.set_data(&AppCache::default(), "2026-01-01");
        let new = NewTask { project_id: "p".into(), title: "Baru".into(), notes: None, due: None, time: None, file: None, subtasks: Vec::new(), raw: "Baru".into(), starred: false };
        d.add_pending(&new);
        assert_eq!(d.cache.tasks.len(), 1);
        // an unrelated update keeps it
        d.set_data(&AppCache::default(), "2026-01-01");
        assert_eq!(d.cache.tasks.len(), 1);
        let mut cache = AppCache::default();
        let mut real = task("real", None, None, None);
        real.project_id = "p".into();
        real.title = "Baru".into();
        cache.tasks = vec![real];
        d.set_data(&cache, "2026-01-01");
        assert_eq!(d.cache.tasks.len(), 1);
        assert_eq!(d.cache.tasks[0].id, "real");
        assert_eq!(d.settled, ["real"]);
    }

    #[test]
    fn hide_survives_sync_until_gone() {
        let mut cache = AppCache::default();
        cache.tasks = vec![task("t1", None, None, None), task("s1", Some("t1"), None, None)];
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        d.hide("t1");
        assert!(d.cache.tasks.is_empty());
        d.set_data(&cache, "2026-12-20");
        assert!(d.cache.tasks.is_empty());
        d.unhide("t1");
        assert_eq!(d.cache.tasks.len(), 2);
        d.hide("t1");
        d.set_data(&AppCache::default(), "2026-12-20");
        d.set_data(&cache, "2026-12-20");
        assert_eq!(d.cache.tasks.len(), 2);
    }

    #[test]
    fn pending_done_and_due_survive_stale_sync() {
        let mut cache = AppCache::default();
        cache.tasks = vec![task("t1", None, Some("2026-12-20"), None)];
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        d.apply(&TaskChange { task_id: "t1".into(), done: Some(true), title: None });
        d.set_due("t1", Some("2026-12-22".into()));
        d.set_data(&cache, "2026-12-20");
        assert!(d.cache.tasks[0].completed);
        assert_eq!(d.cache.tasks[0].due_date.as_deref(), Some("2026-12-22"));
        assert!(d.changed.is_empty());
        // matching cache clears the overrides
        let mut confirmed = cache.clone();
        confirmed.tasks[0].completed = true;
        confirmed.tasks[0].due_date = Some("2026-12-22".into());
        d.set_data(&confirmed, "2026-12-20");
        assert!(d.pending_done.is_empty());
        assert!(d.pending_due.is_empty());
    }

    #[test]
    fn pending_time_survives_stale_sync() {
        let mut cache = AppCache::default();
        cache.tasks = vec![task("t1", None, Some("2026-12-20"), None)];
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        d.set_time("t1", Some("14:00".into()));
        d.set_data(&cache, "2026-12-20");
        assert_eq!(d.cache.task_times.get("t1").map(String::as_str), Some("14:00"));
    }

    #[test]
    fn drop_pending_removes_only_oldest_stand_in() {
        let mut d = Shared::new(600.0);
        d.set_data(&AppCache::default(), "2026-01-01");
        let mk = |title: &str| NewTask {
            project_id: "p".into(),
            title: title.into(),
            notes: None,
            due: None,
            time: None,
            file: None,
            subtasks: Vec::new(),
            raw: title.into(),
            starred: false,
        };
        d.add_pending(&mk("Satu"));
        d.add_pending(&mk("Dua"));
        d.drop_pending();
        assert_eq!(d.cache.tasks.len(), 1);
        assert_eq!(d.cache.tasks[0].title, "Dua");
    }
}
