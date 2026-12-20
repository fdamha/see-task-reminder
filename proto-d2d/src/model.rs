//! Pure view model for the native panel (no Win32).

use std::collections::{HashMap, HashSet};

use see_core::models::{AppCache, TaskItem};

const ALL_FILL: u32 = 0xd9e3ac;
const COMPLETED_FILL: u32 = 0xcfd4dc;

const COLOR_IDS: [&str; 6] = ["amber", "blue", "coral", "plum", "sage", "teal"];
const COLOR_HEX: [u32; 6] = [0xf4d18c, 0xb7d4f6, 0xf3b9aa, 0xf4bdd3, 0xd9e3ac, 0xa7e3d6];
const CARD_SHADES: [[u32; 4]; 6] = [
    [0xf1c670, 0xf4d18c, 0xf6daa3, 0xf8e4bb],
    [0x9cc4f3, 0xb7d4f6, 0xcee2f9, 0xdfecfb],
    [0xefa38f, 0xf3b9aa, 0xf6cbc0, 0xf9ded7],
    [0xf0a3c2, 0xf4bdd3, 0xf8d3e2, 0xfae0eb],
    [0xcfdb95, 0xd9e3ac, 0xe2e9bf, 0xeaf0d2],
    [0x90dccb, 0xa7e3d6, 0xbae9df, 0xceefe8],
];
const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

pub struct Sub {
    pub id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Urgency {
    None,
    Upcoming,
    Today,
    Overdue,
}

pub struct Card {
    pub id: String,
    pub project_id: String,
    pub label: String,
    pub color: u32,
    pub title: String,
    pub notes: String,
    pub done: bool,
    pub is_note: bool,
    pub due: Option<(String, Urgency)>,
    pub subs: Vec<Sub>,
    pub starred: bool,
    pub col_span: u8,
    pub row_span: u8,
    pub days_left: Option<u32>,
}

/// Row of the "Fokus hari ini" section (starred, not done).
pub struct Focus {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub swatch: u32,
}

pub struct Tab {
    pub id: String,
    pub title: String,
    pub color: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Sync,
    Close,
    Pin,
    Tab(usize),
    Card(usize),
    Check(usize),
    Title(usize),
    SubCheck(usize, usize),
    SubTitle(usize, usize),
    FocusCheck(usize),
}

pub struct Model {
    pub tabs: Vec<Tab>,
    pub active: String,
    pub cards: Vec<Card>,
    pub focus: Vec<Focus>,
    pub scroll: f32,
    pub tab_scroll: f32,
    /// Set after a tab switch: the next draw scrolls it into view.
    pub tab_reveal: bool,
    pub hover: Option<Hit>,
    pub status: String,
    pub dark: bool,
    /// Window state the drawing needs: pin button, dimmed notch, panel height (DIPs).
    pub pinned: bool,
    pub dim: bool,
    pub panel_h: f32,
    pub done_today: usize,
    pub open_count: usize,
    pub urgency: Urgency,
    cache: AppCache,
    today: String,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: "all".into(),
            cards: Vec::new(),
            focus: Vec::new(),
            scroll: 0.0,
            tab_scroll: 0.0,
            tab_reveal: false,
            hover: None,
            status: String::new(),
            dark: true,
            pinned: false,
            dim: false,
            panel_h: crate::ui::PANEL_H,
            done_today: 0,
            open_count: 0,
            urgency: Urgency::None,
            cache: AppCache::default(),
            today: String::new(),
        }
    }

    pub fn set_data(&mut self, cache: &AppCache, today: &str) {
        let visible_done: HashSet<String> = if self.active == "completed" {
            HashSet::new()
        } else {
            self.cards
                .iter()
                .filter(|c| c.done)
                .map(|c| c.id.clone())
                .collect()
        };

        self.cache = cache.clone();
        self.today = today.to_owned();

        let mut tabs = Vec::with_capacity(cache.projects.len() + 2);
        tabs.push(Tab {
            id: "all".into(),
            title: "Semua".into(),
            color: ALL_FILL,
        });
        for (i, p) in cache.projects.iter().enumerate() {
            let ci = color_idx(&p.id, &cache.project_colors, i);
            tabs.push(Tab {
                id: p.id.clone(),
                title: p.title.clone(),
                color: COLOR_HEX[ci],
            });
        }
        tabs.push(Tab {
            id: "completed".into(),
            title: "Selesai".into(),
            color: COMPLETED_FILL,
        });
        self.tabs = tabs;

        if !self.tabs.iter().any(|t| t.id == self.active) {
            self.active = "all".into();
        }

        self.compute_stats();
        self.focus = cache
            .starred_task_ids
            .iter()
            .filter_map(|id| cache.tasks.iter().find(|t| t.id == *id && !t.completed))
            .map(|t| Focus {
                id: t.id.clone(),
                project_id: t.project_id.clone(),
                title: t.title.clone(),
                swatch: self.tabs.iter().find(|tab| tab.id == t.project_id).map_or(COLOR_HEX[0], |tab| tab.color),
            })
            .collect();
        self.rebuild_cards(&visible_done);
        self.hover = None;
    }

    pub fn set_tab(&mut self, index: usize) -> bool {
        let Some(tab) = self.tabs.get(index) else {
            return false;
        };
        if tab.id == self.active {
            return false;
        }
        self.active = tab.id.clone();
        self.scroll = 0.0;
        self.tab_reveal = true;
        self.hover = None;
        self.rebuild_cards(&HashSet::new());
        true
    }

    pub fn toggle(&mut self, hit: Hit) -> Option<(String, String, bool)> {
        let (pid, tid, done) = match hit {
            Hit::Check(ci) => {
                let c = self.cards.get_mut(ci)?;
                c.done = !c.done;
                (c.project_id.clone(), c.id.clone(), c.done)
            }
            Hit::SubCheck(ci, si) => {
                let c = self.cards.get_mut(ci)?;
                let s = c.subs.get_mut(si)?;
                s.done = !s.done;
                (c.project_id.clone(), s.id.clone(), s.done)
            }
            Hit::FocusCheck(i) => {
                if i >= self.focus.len() {
                    return None;
                }
                let f = self.focus.remove(i);
                if let Some(c) = self.cards.iter_mut().find(|c| c.id == f.id) {
                    c.done = true;
                }
                (f.project_id, f.id, true)
            }
            _ => return None,
        };
        if let Some(t) = self.cache.tasks.iter_mut().find(|t| t.id == tid) {
            t.completed = done;
        }
        Some((pid, tid, done))
    }

    pub fn text_of(&self, hit: Hit) -> Option<&str> {
        match hit {
            Hit::Title(ci) => self.cards.get(ci).map(|c| c.title.as_str()),
            Hit::SubTitle(ci, si) => self.cards.get(ci)?.subs.get(si).map(|s| s.title.as_str()),
            _ => None,
        }
    }

    pub fn rename(&mut self, hit: Hit, title: &str) -> Option<(String, String, String)> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let (pid, tid) = match hit {
            Hit::Title(ci) => {
                let c = self.cards.get_mut(ci)?;
                if title == c.title {
                    return None;
                }
                c.title = title.to_owned();
                (c.project_id.clone(), c.id.clone())
            }
            Hit::SubTitle(ci, si) => {
                let c = self.cards.get_mut(ci)?;
                let s = c.subs.get_mut(si)?;
                if title == s.title {
                    return None;
                }
                s.title = title.to_owned();
                (c.project_id.clone(), s.id.clone())
            }
            _ => return None,
        };
        if let Some(t) = self.cache.tasks.iter_mut().find(|t| t.id == tid) {
            t.title = title.to_owned();
        }
        Some((pid, tid, title.to_owned()))
    }

    fn compute_stats(&mut self) {
        let tasks = &self.cache.tasks;
        let all_ids: HashSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
        let today = self.today.as_str();

        let mut open = 0;
        let mut done_today = 0;
        let mut has_today = false;
        let mut has_overdue = false;

        for t in tasks {
            let is_top = t
                .parent_id
                .as_deref()
                .is_none_or(|pid| !all_ids.contains(pid));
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
            } else if is_top && !today.is_empty() {
                if t.completed_at
                    .as_deref()
                    .is_some_and(|at| local_date(at) == today)
                {
                    done_today += 1;
                }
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

    fn rebuild_cards(&mut self, visible_done: &HashSet<String>) {
        let cache = &self.cache;
        let all_ids: HashSet<&str> = cache.tasks.iter().map(|t| t.id.as_str()).collect();
        let starred: HashSet<&str> = cache.starred_task_ids.iter().map(String::as_str).collect();
        let meta: HashMap<&str, (&str, usize)> = cache
            .projects
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (
                    p.id.as_str(),
                    (p.title.as_str(), color_idx(&p.id, &cache.project_colors, i)),
                )
            })
            .collect();

        let mut top: Vec<&TaskItem> = Vec::new();
        let mut subs_by_parent: HashMap<&str, Vec<&TaskItem>> = HashMap::new();
        for t in &cache.tasks {
            if let Some(pid) = t.parent_id.as_deref().filter(|p| all_ids.contains(*p)) {
                subs_by_parent.entry(pid).or_default().push(t);
            } else {
                top.push(t);
            }
        }

        let ordered: Vec<&TaskItem> = if self.active == "completed" {
            let mut list: Vec<&TaskItem> = top.into_iter().filter(|t| t.completed).collect();
            list.sort_by(|a, b| {
                let ta = a.completed_at.as_deref().unwrap_or("");
                let tb = b.completed_at.as_deref().unwrap_or("");
                tb.cmp(ta).then_with(|| a.title.cmp(&b.title))
            });
            list
        } else if self.active == "all" {
            let active_top: Vec<&TaskItem> = top
                .into_iter()
                .filter(|t| !t.completed || visible_done.contains(&t.id))
                .collect();
            let by_id: HashMap<&str, &TaskItem> =
                active_top.iter().map(|t| (t.id.as_str(), *t)).collect();
            let base_ids: Vec<&str> = active_top.iter().map(|t| t.id.as_str()).collect();
            merge_all_tab_order(&cache.all_tab_order, &base_ids)
                .into_iter()
                .filter_map(|id| by_id.get(id).copied())
                .collect()
        } else {
            top.into_iter()
                .filter(|t| {
                    t.project_id == self.active && (!t.completed || visible_done.contains(&t.id))
                })
                .collect()
        };

        let tomorrow = next_day(&self.today);
        let tab_layouts = cache.card_layouts.get(&self.active);

        self.cards = ordered
            .into_iter()
            .map(|t| {
                let (label, ci) = meta
                    .get(t.project_id.as_str())
                    .copied()
                    .unwrap_or(("Tugas", 0));
                let is_note = is_note_task(t);
                let (col_span, row_span) = tab_layouts
                    .and_then(|m| m.get(&t.id))
                    .map(|l| (clamp_span(l.col_span), clamp_span(l.row_span)))
                    .unwrap_or((if is_note { 2 } else { 1 }, 1));
                let due = if !t.completed {
                    format_due(t.due_date.as_deref(), &self.today, tomorrow.as_deref())
                } else {
                    None
                };
                let days_left = if t.completed {
                    days_until_auto_delete(t.completed_at.as_deref(), &self.today)
                } else {
                    None
                };
                let subs = subs_by_parent
                    .remove(t.id.as_str())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|s| Sub {
                        id: s.id.clone(),
                        title: s.title.clone(),
                        done: s.completed,
                    })
                    .collect();

                Card {
                    id: t.id.clone(),
                    project_id: t.project_id.clone(),
                    label: label.to_owned(),
                    color: card_color(ci, &t.id),
                    title: t.title.clone(),
                    notes: t.notes.as_deref().unwrap_or("").trim().to_owned(),
                    done: t.completed,
                    is_note,
                    due,
                    subs,
                    starred: !t.completed && starred.contains(t.id.as_str()),
                    col_span,
                    row_span,
                    days_left,
                }
            })
            .collect();
    }
}

fn color_idx(project_id: &str, colors: &HashMap<String, String>, fallback: usize) -> usize {
    if let Some(saved) = colors.get(project_id) {
        if let Some(pos) = COLOR_IDS.iter().position(|&id| id == saved) {
            return pos;
        }
    }
    fallback % COLOR_IDS.len()
}

fn hash_task_id(task_id: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for unit in task_id.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

fn card_color(color_index: usize, task_id: &str) -> u32 {
    let shades = CARD_SHADES[color_index % CARD_SHADES.len()];
    shades[(hash_task_id(task_id) as usize) % shades.len()]
}

fn is_note_task(t: &TaskItem) -> bool {
    t.notes.as_deref().is_some_and(|n| !n.trim().is_empty()) && t.due_date.is_none()
}

fn clamp_span(v: u8) -> u8 {
    if v >= 2 { 2 } else { 1 }
}

fn merge_all_tab_order<'a>(all_tab_order: &'a [String], visible: &[&'a str]) -> Vec<&'a str> {
    if all_tab_order.is_empty() {
        return visible.to_vec();
    }
    let visible_set: HashSet<&str> = visible.iter().copied().collect();
    let mut known_in_order = Vec::new();
    let mut known_set = HashSet::new();
    for id in all_tab_order {
        let s = id.as_str();
        if visible_set.contains(s) && known_set.insert(s) {
            known_in_order.push(s);
        }
    }
    let mut out: Vec<&str> = visible
        .iter()
        .copied()
        .filter(|id| !known_set.contains(*id))
        .collect();
    out.extend(known_in_order);
    out
}

fn format_due(
    due_date: Option<&str>,
    today: &str,
    tomorrow: Option<&str>,
) -> Option<(String, Urgency)> {
    let due = due_date?;
    if due < today {
        return Some(("Terlewat".into(), Urgency::Overdue));
    }
    if due == today {
        return Some(("Hari ini".into(), Urgency::Today));
    }
    if tomorrow == Some(due) {
        return Some(("Besok".into(), Urgency::Upcoming));
    }
    let label = parse_ymd(due)
        .and_then(|(_, m, d)| SHORT_MONTHS.get((m as usize).checked_sub(1)?).map(|mon| format!("{d} {mon}")))
        .unwrap_or_else(|| due.to_owned());
    Some((label, Urgency::Upcoming))
}

/// Local YYYY-MM-DD of an RFC 3339 timestamp (Google sends UTC).
fn local_date(at: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(at)
        .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn days_until_auto_delete(completed_at: Option<&str>, today: &str) -> Option<u32> {
    let raw = completed_at?.trim();
    if raw.len() < 10 {
        return None;
    }
    let (cy, cm, cd) = parse_ymd(&raw[..10])?;
    let (ty, tm, td) = parse_ymd(today)?;
    let elapsed = (ymd_to_days(ty, tm, td) - ymd_to_days(cy, cm, cd)).max(0);
    Some((7 - elapsed).max(1) as u32)
}

fn parse_ymd(s: &str) -> Option<(i32, u32, u32)> {
    let mut it = s.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    (1..=12).contains(&m).then_some(())?;
    (1..=31).contains(&d).then_some(())?;
    Some((y, m, d))
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap(y) { 29 } else { 28 },
        _ => 30,
    }
}

fn next_day(today: &str) -> Option<String> {
    let (mut y, mut m, mut d) = parse_ymd(today)?;
    d += 1;
    if d > days_in_month(y, m) {
        d = 1;
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

// Howard Hinnant's days_from_civil.
fn ymd_to_days(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

#[cfg(test)]
mod tests {
    use super::*;
    use see_core::models::{CardLayout, Project};

    fn task(id: &str, pid: &str, title: &str) -> TaskItem {
        TaskItem {
            id: id.into(),
            project_id: pid.into(),
            title: title.into(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        }
    }

    fn sample_cache() -> AppCache {
        let mut cache = AppCache::default();
        cache.projects = vec![
            Project { id: "p1".into(), title: "Kerja".into() },
            Project { id: "p2".into(), title: "Pribadi".into() },
        ];
        cache.tasks = vec![
            TaskItem { due_date: Some("2026-12-19".into()), ..task("t1", "p1", "Overdue") },
            TaskItem { notes: Some("isi catatan".into()), ..task("t2", "p1", "Catatan") },
            TaskItem { parent_id: Some("t1".into()), ..task("s1", "p1", "Sub 1") },
            TaskItem { parent_id: Some("missing".into()), ..task("o1", "p2", "Yatim") },
            TaskItem {
                completed: true,
                completed_at: Some("2026-12-20T09:00:00Z".into()),
                ..task("d1", "p1", "Selesai baru")
            },
            TaskItem {
                completed: true,
                completed_at: Some("2026-12-18T09:00:00Z".into()),
                ..task("d2", "p2", "Selesai lama")
            },
        ];
        cache.all_tab_order = vec!["t2".into(), "t1".into()];
        cache.card_layouts.insert(
            "all".into(),
            HashMap::from([("t1".into(), CardLayout { col_span: 2, row_span: 2 })]),
        );
        cache.starred_task_ids = vec!["t2".into()];
        cache
    }

    #[test]
    fn order_tabs_and_stats() {
        let mut m = Model::new();
        assert_eq!(m.active, "all");
        assert!(m.dark);

        m.set_data(&sample_cache(), "2026-12-20");
        assert_eq!(
            m.tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["all", "p1", "p2", "completed"]
        );
        // Unknown id (orphan o1) precedes all_tab_order [t2, t1].
        let ids: Vec<&str> = m.cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["o1", "t2", "t1"]);
        assert_eq!(m.open_count, 3);
        assert_eq!(m.done_today, 1);
        assert_eq!(m.urgency, Urgency::Overdue);
        assert_eq!(m.cards[1].col_span, 2);
        assert!(m.cards[1].is_note && m.cards[1].starred);
        assert_eq!(m.cards[2].col_span, 2);
        assert_eq!(m.cards[2].row_span, 2);
        assert_eq!(m.cards[2].due, Some(("Terlewat".into(), Urgency::Overdue)));
        assert_eq!(m.cards[2].subs.len(), 1);
        assert_eq!(m.cards[2].subs[0].id, "s1");
    }

    #[test]
    fn tab_filter_and_completed_sort() {
        let mut m = Model::new();
        m.set_data(&sample_cache(), "2026-12-20");
        assert!(m.set_tab(2));
        assert_eq!(m.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["o1"]);
        assert!(m.set_tab(3));
        assert_eq!(
            m.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            vec!["d1", "d2"]
        );
        assert_eq!(m.cards[0].days_left, Some(7));
        assert_eq!(m.cards[1].days_left, Some(5));
        assert!(!m.set_tab(3));
    }

    #[test]
    fn toggle_rename_and_keep_visible_done() {
        let mut m = Model::new();
        let mut cache = sample_cache();
        m.set_data(&cache, "2026-12-20");

        assert_eq!(m.toggle(Hit::Check(2)), Some(("p1".into(), "t1".into(), true)));
        assert_eq!(m.toggle(Hit::SubCheck(2, 0)), Some(("p1".into(), "s1".into(), true)));
        assert_eq!(m.text_of(Hit::Title(2)), Some("Overdue"));
        assert_eq!(m.text_of(Hit::SubTitle(2, 0)), Some("Sub 1"));
        assert_eq!(m.rename(Hit::Title(2), "  Baru  "), Some(("p1".into(), "t1".into(), "Baru".into())));
        assert_eq!(m.rename(Hit::Title(2), "   "), None);
        assert_eq!(m.rename(Hit::Title(2), "Baru"), None);
        assert_eq!(
            m.rename(Hit::SubTitle(2, 0), "Sub baru"),
            Some(("p1".into(), "s1".into(), "Sub baru".into()))
        );

        // Sync marks t1 completed; it stays visible on the active tab until tab switch.
        cache.tasks[0].completed = true;
        m.set_data(&cache, "2026-12-20");
        assert!(m.cards.iter().any(|c| c.id == "t1" && c.done));

        assert!(m.set_tab(1));
        assert!(!m.cards.iter().any(|c| c.id == "t1"));
    }
}
