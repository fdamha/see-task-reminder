//! Data every feature reads. Features never call each other; they meet here.

use std::collections::{HashMap, HashSet};

use see_core::models::AppCache;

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
    pub done_today: usize,
    pub open_count: usize,
    pub urgency: Urgency,
}

impl Shared {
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
            done_today: 0,
            open_count: 0,
            urgency: Urgency::None,
        }
    }

    pub fn set_data(&mut self, cache: &AppCache, today: &str) {
        self.cache = cache.clone();
        self.today = today.to_owned();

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
        if let Some(t) = self.cache.tasks.iter_mut().find(|t| t.id == change.task_id) {
            if let Some(done) = change.done {
                t.completed = done;
            }
            if let Some(title) = &change.title {
                t.title = title.clone();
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
    use see_core::models::{Project, TaskItem};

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
}
