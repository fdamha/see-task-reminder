//! Card data, scroll, hover and hit testing. Coordinates are panel-local DIPs
//! (origin = panel top-left). No Win32 here.

use std::collections::HashSet;

use crate::ui::{PANEL_H, PANEL_W};

pub const PAD: f32 = 16.0;
pub const GAP: f32 = 10.0;
/// Cards scroll below this line; the header above it stays put.
pub const GRID_TOP: f32 = 62.0;

const CARD_HEADER_H: f32 = 48.0;
const ROW_H: f32 = 36.0;
const CARD_PAD_B: f32 = 10.0;
const CARD_MIN_H: f32 = 84.0;

pub struct Task {
    pub id: String,
    pub title: String,
    pub done: bool,
}

pub struct Card {
    pub project_id: String,
    pub title: String,
    pub accent: u32,
    pub tasks: Vec<Task>,
}

pub struct InTask {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Card(usize),
    Check { card: usize, task: usize },
    Title { card: usize, task: usize },
}

pub struct Model {
    pub cards: Vec<Card>,
    /// 0..=max_scroll()
    pub scroll: f32,
    pub hover: Option<Hit>,
    pub status: String,
}

fn card_height(tasks: usize) -> f32 {
    (CARD_HEADER_H + tasks as f32 * ROW_H + CARD_PAD_B).max(CARD_MIN_H)
}

impl Model {
    pub fn new() -> Self {
        Self {
            cards: Vec::new(),
            scroll: 0.0,
            hover: None,
            status: String::new(),
        }
    }

    /// Replaces cards from synced data: one card per project in order (empty included).
    /// Keeps not-done tasks, and done tasks only if their id was already visible.
    pub fn set_data(&mut self, projects: &[(String, String, u32)], tasks: &[InTask]) {
        let visible: HashSet<&str> = self
            .cards
            .iter()
            .flat_map(|c| c.tasks.iter().map(|t| t.id.as_str()))
            .collect();

        let cards = projects
            .iter()
            .map(|(pid, title, accent)| {
                let card_tasks = tasks
                    .iter()
                    .filter(|t| t.project_id == *pid && (!t.done || visible.contains(t.id.as_str())))
                    .map(|t| Task {
                        id: t.id.clone(),
                        title: t.title.clone(),
                        done: t.done,
                    })
                    .collect();
                Card {
                    project_id: pid.clone(),
                    title: title.clone(),
                    accent: *accent,
                    tasks: card_tasks,
                }
            })
            .collect();

        self.cards = cards;
        self.hover = None;
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    /// Unscrolled [left, top, right, bottom] per card (shortest column first) and content bottom.
    fn layout(&self) -> (Vec<[f32; 4]>, f32) {
        let w = (PANEL_W - 2.0 * PAD - GAP) * 0.5;
        let mut col_y = [GRID_TOP, GRID_TOP];
        let mut rects = Vec::with_capacity(self.cards.len());
        for card in &self.cards {
            let col = if col_y[1] < col_y[0] { 1 } else { 0 };
            let h = card_height(card.tasks.len());
            let left = PAD + col as f32 * (w + GAP);
            let top = col_y[col];
            rects.push([left, top, left + w, top + h]);
            col_y[col] = top + h + GAP;
        }
        let bottom = if self.cards.is_empty() {
            GRID_TOP
        } else {
            col_y[0].max(col_y[1]) - GAP
        };
        (rects, bottom)
    }

    /// [left, top, right, bottom] of card `i` in the 2-column layout, after scrolling.
    pub fn card_rect(&self, i: usize) -> [f32; 4] {
        let [l, t, r, b] = self.layout().0[i];
        [l, t - self.scroll, r, b - self.scroll]
    }

    /// Center of the check circle of task `t` in card `i`, after scrolling.
    pub fn check_center(&self, i: usize, t: usize) -> (f32, f32) {
        let [left, top, _, _] = self.card_rect(i);
        (left + 19.0, top + CARD_HEADER_H + t as f32 * ROW_H + ROW_H * 0.5)
    }

    /// Where the title of task `t` in card `i` is drawn (and edited).
    pub fn title_rect(&self, i: usize, t: usize) -> [f32; 4] {
        let [_, _, right, _] = self.card_rect(i);
        let (cx, cy) = self.check_center(i, t);
        [cx + 13.0, cy - 14.0, right - 10.0, cy + 14.0]
    }

    /// Trims input; ignores blank or unchanged titles.
    pub fn rename(&mut self, card: usize, task: usize, title: &str) -> Option<(String, String, String)> {
        let title = title.trim();
        let c = self.cards.get_mut(card)?;
        let t = c.tasks.get_mut(task)?;
        if title.is_empty() || title == t.title {
            return None;
        }
        t.title = title.to_owned();
        Some((c.project_id.clone(), t.id.clone(), t.title.clone()))
    }

    pub fn max_scroll(&self) -> f32 {
        if self.cards.is_empty() {
            return 0.0;
        }
        let (_, bottom) = self.layout();
        (bottom + PAD - PANEL_H).max(0.0)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if y < GRID_TOP || y > PANEL_H {
            return None;
        }
        let (rects, _) = self.layout();
        for (i, card) in self.cards.iter().enumerate() {
            let [l, raw_t, r, raw_b] = rects[i];
            let t = raw_t - self.scroll;
            let b = raw_b - self.scroll;
            if x >= l && x <= r && y >= t && y <= b {
                for ti in 0..card.tasks.len() {
                    let cx = l + 19.0;
                    let cy = t + CARD_HEADER_H + ti as f32 * ROW_H + ROW_H * 0.5;
                    if (y - cy).abs() <= 16.0 {
                        return Some(if x <= cx + 13.0 {
                            Hit::Check { card: i, task: ti }
                        } else {
                            Hit::Title { card: i, task: ti }
                        });
                    }
                }
                return Some(Hit::Card(i));
            }
        }
        None
    }

    /// None = pointer left. Returns true if hover changed.
    pub fn set_hover(&mut self, pos: Option<(f32, f32)>) -> bool {
        let next = pos.and_then(|(x, y)| self.hit(x, y));
        let changed = next != self.hover;
        self.hover = next;
        changed
    }

    /// Toggles a task when its check circle is hit.
    pub fn click(&mut self, x: f32, y: f32) -> Option<(String, String, bool)> {
        if let Some(Hit::Check { card, task }) = self.hit(x, y) {
            let c = &mut self.cards[card];
            let t = &mut c.tasks[task];
            t.done = !t.done;
            return Some((c.project_id.clone(), t.id.clone(), t.done));
        }
        None
    }

    /// Positive = content moves up. Clamped. Returns true if changed.
    pub fn scroll_by(&mut self, delta: f32) -> bool {
        let next = (self.scroll + delta).clamp(0.0, self.max_scroll());
        let changed = next != self.scroll;
        self.scroll = next;
        changed
    }

    pub fn remaining(&self) -> usize {
        self.cards.iter().flat_map(|c| &c.tasks).filter(|t| !t.done).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model() -> Model {
        let mut m = Model::new();
        let projects: Vec<(String, String, u32)> = (0..12)
            .map(|i| (format!("p{i}"), format!("Proyek {i}"), 0x60A5FA))
            .collect();
        let mut tasks = Vec::new();
        for i in 0..12 {
            let count = if i % 3 == 0 { 0 } else { (i % 4) + 1 };
            for t in 0..count {
                tasks.push(InTask {
                    id: format!("p{i}-t{t}"),
                    project_id: format!("p{i}"),
                    title: format!("Tugas {i}.{t}"),
                    done: false,
                });
            }
        }
        m.set_data(&projects, &tasks);
        m
    }

    #[test]
    fn new_model_is_empty() {
        let m = Model::new();
        assert!(m.cards.is_empty());
        assert_eq!(m.scroll, 0.0);
        assert_eq!(m.max_scroll(), 0.0);
        assert_eq!(m.remaining(), 0);
        assert_eq!(m.status, "");
    }

    #[test]
    fn set_data_keeps_visible_done_and_empty_projects() {
        let mut m = Model::new();
        let projects = vec![
            ("p0".into(), "Satu".into(), 0x60A5FA),
            ("p1".into(), "Kosong".into(), 0x34D399),
        ];
        let tasks = vec![
            InTask { id: "t1".into(), project_id: "p0".into(), title: "Aktif".into(), done: false },
            InTask { id: "t2".into(), project_id: "p0".into(), title: "Selesai lama".into(), done: true },
        ];
        m.set_data(&projects, &tasks);
        assert_eq!(m.cards.len(), 2);
        assert_eq!(m.cards[0].tasks.len(), 1);
        assert_eq!(m.cards[0].tasks[0].id, "t1");
        assert!(m.cards[1].tasks.is_empty());

        let (cx, cy) = m.check_center(0, 0);
        assert_eq!(
            m.click(cx, cy),
            Some(("p0".into(), "t1".into(), true))
        );
        m.set_hover(Some((cx, cy)));
        assert!(m.hover.is_some());

        let updated = vec![
            InTask { id: "t1".into(), project_id: "p0".into(), title: "Aktif".into(), done: true },
            InTask { id: "t2".into(), project_id: "p0".into(), title: "Selesai lama".into(), done: true },
            InTask { id: "t3".into(), project_id: "p0".into(), title: "Baru".into(), done: false },
        ];
        m.set_data(&projects, &updated);
        assert_eq!(m.hover, None);
        let ids: Vec<&str> = m.cards[0].tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["t1", "t3"]);
    }

    #[test]
    fn shortest_column_placement() {
        let mut m = Model::new();
        let projects = vec![
            ("p0".into(), "Tinggi".into(), 0x60A5FA),
            ("p1".into(), "Pendek".into(), 0x34D399),
            ("p2".into(), "Berikutnya".into(), 0xFBBF24),
        ];
        let tasks = vec![
            InTask { id: "a".into(), project_id: "p0".into(), title: "1".into(), done: false },
            InTask { id: "b".into(), project_id: "p0".into(), title: "2".into(), done: false },
            InTask { id: "c".into(), project_id: "p0".into(), title: "3".into(), done: false },
        ];
        m.set_data(&projects, &tasks);
        let r0 = m.card_rect(0);
        let r1 = m.card_rect(1);
        let r2 = m.card_rect(2);
        assert_eq!(r0[3] - r0[1], 48.0 + 3.0 * 36.0 + 10.0);
        assert_eq!(r1[3] - r1[1], 84.0);
        // Card 2 goes under the shorter column (col 1).
        assert_eq!(r2[0], r1[0]);
        assert_eq!(r2[1], r1[3] + GAP);
    }

    #[test]
    fn scroll_is_clamped() {
        let mut m = sample_model();
        assert!(!m.scroll_by(-10.0));
        assert_eq!(m.scroll, 0.0);
        assert!(m.max_scroll() > 0.0);
        assert!(m.scroll_by(10_000.0));
        assert_eq!(m.scroll, m.max_scroll());
        let max_bottom = (0..m.cards.len())
            .map(|i| m.card_rect(i)[3])
            .fold(f32::NEG_INFINITY, f32::max);
        assert_eq!(max_bottom, PANEL_H - PAD);
    }

    #[test]
    fn check_click_toggles_task() {
        let mut m = sample_model();
        let before = m.remaining();
        let (cx, cy) = m.check_center(1, 1);
        assert_eq!(
            m.click(cx, cy),
            Some(("p1".into(), "p1-t1".into(), true))
        );
        assert!(m.cards[1].tasks[1].done);
        assert_eq!(m.remaining(), before - 1);
        assert_eq!(m.hit(cx + 80.0, cy), Some(Hit::Title { card: 1, task: 1 }));
        assert_eq!(
            m.click(cx, cy + 15.0),
            Some(("p1".into(), "p1-t1".into(), false))
        );
        assert!(!m.cards[1].tasks[1].done);
        assert_eq!(m.remaining(), before);
    }

    #[test]
    fn rename_trims_and_ignores_blank_or_unchanged() {
        let mut m = sample_model();
        assert_eq!(
            m.rename(1, 0, "  Baru  "),
            Some(("p1".into(), "p1-t0".into(), "Baru".into()))
        );
        assert_eq!(m.rename(1, 0, "   "), None);
        assert_eq!(m.rename(1, 0, "Baru"), None);
        assert_eq!(m.cards[1].tasks[0].title, "Baru");
    }

    #[test]
    fn header_click_is_ignored() {
        let mut m = sample_model();
        m.scroll_by(50.0);
        let (cx, cy) = m.check_center(1, 0);
        assert_eq!(m.hit(cx, GRID_TOP - 1.0), None);
        assert_eq!(m.click(cx, cy.min(GRID_TOP - 1.0)), None);
    }
}
