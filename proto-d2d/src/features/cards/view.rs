//! Pure view logic for feed cards (no Win32).

use std::collections::{HashMap, HashSet};

use see_core::models::{CardLayout, OfflineOp, TaskItem};

use crate::data::{color_idx, Shared, TaskChange, Urgency};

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
    /// Google refused a change to this card or one of its subtasks.
    pub failed: bool,
}

pub fn card_copy_text(card: &Card) -> String {
    let mut out = card.title.clone();
    if !card.notes.is_empty() {
        out.push('\n');
        out.push_str(&card.notes);
    }
    for sub in &card.subs {
        out.push_str("\n- ");
        out.push_str(&sub.title);
    }
    out
}

pub fn card_edit_text(card: &Card) -> String {
    if card.notes.is_empty() {
        card.title.clone()
    } else {
        format!("{}\n{}", card.title, card.notes)
    }
}

pub fn apply_task_change(cards: &mut [Card], change: &TaskChange) {
    for c in cards {
        if c.id == change.task_id {
            if let Some(done) = change.done {
                c.done = done;
            }
            if let Some(title) = &change.title {
                c.title = title.clone();
            }
            return;
        }
        if let Some(s) = c.subs.iter_mut().find(|s| s.id == change.task_id) {
            if let Some(done) = change.done {
                s.done = done;
            }
            if let Some(title) = &change.title {
                s.title = title.clone();
            }
            return;
        }
    }
}

pub fn rebuild_cards(data: &Shared, visible_done: &HashSet<String>) -> Vec<Card> {
    let cache = &data.cache;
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

    let ordered: Vec<&TaskItem> = if data.active == "completed" {
        let mut list: Vec<&TaskItem> = top.into_iter().filter(|t| t.completed).collect();
        list.sort_by(|a, b| {
            let ta = a.completed_at.as_deref().unwrap_or("");
            let tb = b.completed_at.as_deref().unwrap_or("");
            tb.cmp(ta).then_with(|| a.title.cmp(&b.title))
        });
        list
    } else if data.active == "all" {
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
        let mine: Vec<&TaskItem> = top
            .into_iter()
            .filter(|t| t.project_id == data.active && (!t.completed || visible_done.contains(&t.id)))
            .collect();
        // a category shows its cards in the same relative order as "Semua"
        let ids: Vec<&str> = mine.iter().map(|t| t.id.as_str()).collect();
        merge_all_tab_order(&cache.all_tab_order, &ids)
            .into_iter()
            .filter_map(|id| mine.iter().find(|t| t.id == id).copied())
            .collect()
    };

    let failed: HashSet<&str> = cache
        .failed_ops
        .iter()
        .map(|f| match &f.op {
            OfflineOp::CreateTask { temp_id, .. } => temp_id.as_str(),
            OfflineOp::CompleteTask { task_id, .. }
            | OfflineOp::UncompleteTask { task_id, .. }
            | OfflineOp::DeleteTask { task_id, .. }
            | OfflineOp::UpdateTask { task_id, .. }
            | OfflineOp::MoveTask { task_id, .. } => task_id.as_str(),
        })
        .collect();

    let tomorrow = next_day(&data.today);
    let tab_layouts = cache.card_layouts.get(&data.active);

    ordered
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
                let time = cache.task_times.get(&t.id).map(String::as_str);
                format_due(t.due_date.as_deref(), &data.today, tomorrow.as_deref()).map(|d| with_time(d, time))
            } else {
                None
            };
            let days_left = if t.completed {
                days_until_auto_delete(t.completed_at.as_deref(), &data.today)
            } else {
                None
            };
            let children = subs_by_parent.remove(t.id.as_str()).unwrap_or_default();
            let failed = failed.contains(t.id.as_str()) || children.iter().any(|s| failed.contains(s.id.as_str()));
            let subs = children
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
                failed,
            }
        })
        .collect()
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

const LAYOUT_PRESETS: [(u8, u8); 4] = [(1, 1), (2, 1), (1, 2), (2, 2)];

/// Next size preset following `CARD_LAYOUT_PRESETS` in src/lib/tauriApi.ts.
pub fn next_layout_preset(col_span: u8, row_span: u8) -> CardLayout {
    let cur = (clamp_span(col_span), clamp_span(row_span));
    let idx = LAYOUT_PRESETS.iter().position(|&p| p == cur).unwrap_or(0);
    let (col_span, row_span) = LAYOUT_PRESETS[(idx + 1) % LAYOUT_PRESETS.len()];
    CardLayout { col_span, row_span }
}

/// Move `dragged_id` to the position of `target_id`.
pub fn reorder_ids(ids: &[String], dragged_id: &str, target_id: &str) -> Vec<String> {
    let Some(from) = ids.iter().position(|id| id == dragged_id) else {
        return ids.to_vec();
    };
    let Some(to) = ids.iter().position(|id| id == target_id) else {
        return ids.to_vec();
    };
    if from == to {
        return ids.to_vec();
    }
    let mut next = ids.to_vec();
    let moved = next.remove(from);
    next.insert(to, moved);
    next
}

pub const SUB_ROW_GAP: f32 = 4.0;
pub const SUB_MORE_H: f32 = 14.0;

/// Minimum unit height for 2-row cards (matches `computeRowUnit` in tauriApi.ts).
pub fn row_unit(heights: &[f32]) -> f32 {
    let mut min_h = f32::INFINITY;
    for &h in heights {
        if h.is_finite() && h > 0.0 && h < min_h {
            min_h = h;
        }
    }
    if min_h.is_finite() { min_h.clamp(48.0, 80.0) } else { 56.0 }
}

/// Returns `(shown, hidden)`: how many full subtask rows fit in `avail_h`,
/// reserving one `more_h` line when not all fit.
pub fn fit_subtasks(heights: &[f32], avail_h: f32, gap: f32, more_h: f32) -> (usize, usize) {
    let total = heights.len();
    if total == 0 {
        return (0, 0);
    }
    let mut all_h = 0.0;
    for (i, &h) in heights.iter().enumerate() {
        if i > 0 {
            all_h += gap;
        }
        all_h += h;
    }
    if all_h <= avail_h {
        return (total, 0);
    }
    let mut used = 0.0;
    let mut shown = 0;
    for (i, &h) in heights.iter().enumerate() {
        let row_end = if i == 0 { h } else { used + gap + h };
        if row_end + gap + more_h <= avail_h {
            used = row_end;
            shown = i + 1;
        } else {
            break;
        }
    }
    (shown, total - shown)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    1.0 - inv * inv * inv
}

pub fn lerp_rect(from: [f32; 4], to: [f32; 4], t: f32) -> [f32; 4] {
    let e = ease_out_cubic(t);
    [
        from[0] + (to[0] - from[0]) * e,
        from[1] + (to[1] - from[1]) * e,
        from[2] + (to[2] - from[2]) * e,
        from[3] + (to[3] - from[3]) * e,
    ]
}

pub fn rect_moved(a: [f32; 4], b: [f32; 4]) -> bool {
    (a[0] - b[0]).abs() > 0.5
        || (a[1] - b[1]).abs() > 0.5
        || (a[2] - b[2]).abs() > 0.5
        || (a[3] - b[3]).abs() > 0.5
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

/// "Besok" and "09:30" give "Besok 09.30"; an overdue chip stays one word.
fn with_time((label, urgency): (String, Urgency), time: Option<&str>) -> (String, Urgency) {
    match time {
        Some(t) if urgency != Urgency::Overdue => (format!("{label} {}", t.replace(':', ".")), urgency),
        _ => (label, urgency),
    }
}

fn days_until_auto_delete(completed_at: Option<&str>, today: &str) -> Option<u32> {
    let raw = completed_at?.trim();
    if raw.len() < 10 {
        return None;
    }
    let (cy, cm, cd) = parse_ymd(raw.get(..10)?)?;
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
    use crate::features::cards::Cards;
    use crate::features::Feature;
    use see_core::models::{AppCache, CardLayout, Project};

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
    fn order_and_card_fields() {
        let mut d = Shared::new(700.0);
        d.set_data(&sample_cache(), "2026-12-20");
        let cards = rebuild_cards(&d, &HashSet::new());

        // Unknown id (orphan o1) precedes all_tab_order [t2, t1].
        let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["o1", "t2", "t1"]);
        assert_eq!(cards[1].col_span, 2);
        assert!(cards[1].is_note && cards[1].starred);
        assert_eq!(cards[2].col_span, 2);
        assert_eq!(cards[2].row_span, 2);
        assert_eq!(cards[2].due, Some(("Terlewat".into(), Urgency::Overdue)));
        assert_eq!(cards[2].subs.len(), 1);
        assert_eq!(cards[2].subs[0].id, "s1");
        assert!(!cards[2].failed);

        // a refused change to a subtask marks its parent's card
        d.cache.failed_ops.push(see_core::models::FailedOp {
            op: OfflineOp::DeleteTask { project_id: "p1".into(), task_id: "s1".into() },
            reason: String::new(),
            failed_at: String::new(),
        });
        let cards = rebuild_cards(&d, &HashSet::new());
        assert_eq!(cards.iter().map(|c| c.failed).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn date_chip_shows_the_time() {
        let mut d = Shared::new(700.0);
        let mut cache = AppCache::default();
        for (id, due) in [("a", "2026-12-20"), ("b", "2026-12-21"), ("c", "2026-12-24"), ("d", "2026-12-19"), ("e", "2026-12-20")] {
            cache.tasks.push(TaskItem { due_date: Some(due.into()), ..task(id, "p1", id) });
        }
        cache.tasks[4].completed = true;
        for (id, time) in [("a", "14:00"), ("b", "09:30"), ("c", "14:00"), ("d", "08:00"), ("e", "10:00")] {
            cache.task_times.insert(id.into(), time.into());
        }
        d.set_data(&cache, "2026-12-20");
        let chips = |d: &Shared| -> Vec<Option<String>> {
            rebuild_cards(d, &HashSet::from(["e".to_owned()])).into_iter().map(|c| c.due.map(|x| x.0)).collect()
        };
        let want = [Some("Hari ini 14.00"), Some("Besok 09.30"), Some("24 Des 14.00"), Some("Terlewat"), None];
        assert_eq!(chips(&d), want.map(|w| w.map(String::from)));
    }

    #[test]
    fn tab_filter_and_completed_sort() {
        let mut d = Shared::new(700.0);
        d.set_data(&sample_cache(), "2026-12-20");

        assert!(d.select_tab("p2"));
        let cards = rebuild_cards(&d, &HashSet::new());
        assert_eq!(cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["o1"]);

        assert!(d.select_tab("completed"));
        let cards = rebuild_cards(&d, &HashSet::new());
        assert_eq!(
            cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            vec!["d1", "d2"]
        );
        assert_eq!(cards[0].days_left, Some(7));
        assert_eq!(cards[1].days_left, Some(5));
    }

    #[test]
    fn toggle_rename_and_keep_visible_done() {
        let mut d = Shared::new(700.0);
        let mut cache = sample_cache();
        d.set_data(&cache, "2026-12-20");
        let mut cards = Cards::default();
        cards.data_changed(&d);

        cards.task_changed(&TaskChange { task_id: "t1".into(), done: Some(true), title: None });
        cards.task_changed(&TaskChange { task_id: "s1".into(), done: Some(true), title: None });
        cards.task_changed(&TaskChange { task_id: "t1".into(), done: None, title: Some("Baru".into()) });
        cards.task_changed(&TaskChange { task_id: "s1".into(), done: None, title: Some("Sub baru".into()) });
        assert!(cards.cards[2].done);
        assert_eq!(cards.cards[2].title, "Baru");
        assert!(cards.cards[2].subs[0].done);
        assert_eq!(cards.cards[2].subs[0].title, "Sub baru");

        // Sync marks t1 completed; it stays visible on the active tab until tab switch.
        cache.tasks[0].completed = true;
        d.set_data(&cache, "2026-12-20");
        cards.data_changed(&d);
        assert!(cards.cards.iter().any(|c| c.id == "t1" && c.done));

        assert!(d.select_tab("p1"));
        cards.tab_changed(&d);
        assert!(!cards.cards.iter().any(|c| c.id == "t1"));
    }

    #[test]
    fn copy_and_edit_text() {
        let mut c = Card {
            id: "t1".into(),
            project_id: "p1".into(),
            label: "Kerja".into(),
            color: 0xf4d18c,
            title: "Judul".into(),
            notes: String::new(),
            done: false,
            is_note: false,
            due: None,
            subs: Vec::new(),
            starred: false,
            col_span: 1,
            row_span: 1,
            days_left: None,
            failed: false,
        };
        assert_eq!(card_edit_text(&c), "Judul");
        assert_eq!(card_copy_text(&c), "Judul");

        c.notes = "Catatan".into();
        assert_eq!(card_edit_text(&c), "Judul\nCatatan");
        assert_eq!(card_copy_text(&c), "Judul\nCatatan");

        c.subs.push(Sub { id: "s1".into(), title: "Sub A".into(), done: false });
        c.subs.push(Sub { id: "s2".into(), title: "Sub B".into(), done: true });
        assert_eq!(card_edit_text(&c), "Judul\nCatatan");
        assert_eq!(card_copy_text(&c), "Judul\nCatatan\n- Sub A\n- Sub B");

        c.notes.clear();
        assert_eq!(card_copy_text(&c), "Judul\n- Sub A\n- Sub B");
    }

    #[test]
    fn layout_preset_cycles_in_order() {
        assert_eq!(next_layout_preset(1, 1), CardLayout { col_span: 2, row_span: 1 });
        assert_eq!(next_layout_preset(2, 1), CardLayout { col_span: 1, row_span: 2 });
        assert_eq!(next_layout_preset(1, 2), CardLayout { col_span: 2, row_span: 2 });
        assert_eq!(next_layout_preset(2, 2), CardLayout { col_span: 1, row_span: 1 });
        // Out-of-range spans clamp before cycling.
        assert_eq!(next_layout_preset(0, 5), CardLayout { col_span: 2, row_span: 2 });
    }

    #[test]
    fn reorder_ids_moves_and_ignores_invalid() {
        let ids: Vec<String> = ["a", "b", "c", "d"].into_iter().map(String::from).collect();
        assert_eq!(reorder_ids(&ids, "a", "c"), ["b", "c", "a", "d"]);
        assert_eq!(reorder_ids(&ids, "d", "b"), ["a", "d", "b", "c"]);
        assert_eq!(reorder_ids(&ids, "b", "b"), ids);
        assert_eq!(reorder_ids(&ids, "x", "b"), ids);
        assert_eq!(reorder_ids(&ids, "a", "y"), ids);
    }

    #[test]
    fn ease_and_lerp_rect_bounds() {
        let a = [0.0, 10.0, 100.0, 50.0];
        let b = [100.0, 60.0, 200.0, 150.0];
        assert_eq!(lerp_rect(a, b, -0.5), a);
        assert_eq!(lerp_rect(a, b, 0.0), a);
        assert_eq!(lerp_rect(a, b, 1.0), b);
        assert_eq!(lerp_rect(a, b, 2.0), b);
        let mid = lerp_rect(a, b, 0.5);
        // ease_out_cubic(0.5) = 0.875
        assert!((mid[0] - 87.5).abs() < 1e-4);
        assert!(!rect_moved(a, [0.4, 10.0, 100.0, 50.0]));
        assert!(rect_moved(a, [0.6, 10.0, 100.0, 50.0]));
    }

    #[test]
    fn row_unit_clamps_and_defaults() {
        assert_eq!(row_unit(&[]), 56.0);
        assert_eq!(row_unit(&[0.0, -10.0, f32::NAN]), 56.0);
        assert_eq!(row_unit(&[32.0, 60.0]), 48.0);
        assert_eq!(row_unit(&[64.0, 72.0]), 64.0);
        assert_eq!(row_unit(&[120.0, 95.0]), 80.0);
    }

    #[test]
    fn fit_subtasks_cases() {
        // 0 subtasks
        assert_eq!(fit_subtasks(&[], 100.0, 4.0, 14.0), (0, 0));
        assert_eq!(fit_subtasks(&[], 0.0, 4.0, 14.0), (0, 0));
        // All fit (exact and generous)
        assert_eq!(fit_subtasks(&[16.0, 16.0, 16.0], 56.0, 4.0, 14.0), (3, 0));
        assert_eq!(fit_subtasks(&[16.0, 16.0], 80.0, 4.0, 14.0), (2, 0));
        // Partial fit: reserves room for "+N lagi"
        assert_eq!(fit_subtasks(&[16.0, 16.0, 16.0], 54.0, 4.0, 14.0), (2, 1));
        assert_eq!(fit_subtasks(&[16.0, 16.0, 16.0], 40.0, 4.0, 14.0), (1, 2));
        // None fit: room for only "+N lagi" or less
        assert_eq!(fit_subtasks(&[16.0, 16.0], 14.0, 4.0, 14.0), (0, 2));
        assert_eq!(fit_subtasks(&[16.0, 16.0], 30.0, 4.0, 14.0), (0, 2));
        assert_eq!(fit_subtasks(&[16.0, 16.0], 10.0, 4.0, 14.0), (0, 2));
    }
}
