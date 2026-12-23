//! The card's other face: notes of the file in front, with "Sudah tahu", "Nanti" and "Set waktu".

use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use super::card::{self, RED};
use crate::data::Shared;
use crate::features::{Action, Face, FileAnswer, Frame, Hit};
use crate::filemem::{self, FileView};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, rect_f, rgba};
use crate::ui;

const INK: u32 = 0xf5f1e8;
pub const FIRST_HIT: u8 = 10;
const HIT_ACK: u8 = 10;
const HIT_LATER: u8 = 11;
const HIT_WHEN: u8 = 12;
/// The notes' one line under a deadline, and the deadline's one line above the notes.
const HIT_NOTES_LINE: u8 = 13;
const HIT_DEADLINE_LINE: u8 = 14;
const HIT_NOTE: u8 = 15;
const BUTTONS: [(Icon, &str); 3] = [(Icon::Eye, "Sudah tahu"), (Icon::Snooze, "Nanti 30 menit"), (Icon::Clock, "2x klik atau geser")];
/// Drag distance per quarter hour.
const STEP_PX: f32 = 6.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
const NOTE_H: f32 = 19.0;

fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// Colour of the project the first note belongs to.
pub fn color(data: &Shared, view: &FileView) -> u32 {
    let first = view.notes.first();
    first.and_then(|t| data.tabs.iter().find(|tab| tab.id == t.project_id)).map_or(INK, |tab| tab.color)
}

/// The folded line that stands for the notes while a deadline has the card.
pub fn row(f: &mut Frame, data: &Shared, view: &FileView, r: [f32; 4], a: f32) -> Result<()> {
    let fmt = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false, true)?;
    let tint = color(data, view);
    // SAFETY: f.brush is valid.
    unsafe { f.brush.SetColor(&rgba(tint, a)) };
    icons::draw(f.dc, &f.brush, Icon::Clip, r[0], (r[1] + r[3]) * 0.5 - 6.0, 12.0);
    let text = format!("{} · {}", view.notes.len(), view.name);
    draw_text(f.dc, &f.brush, &fmt, &text, rect_f(r[0] + 17.0, r[1], r[2], r[3]), rgba(tint, a));
    if data.card >= 1.0 {
        f.hit(HIT_NOTES_LINE, 0, 0, r);
    }
    Ok(())
}

#[derive(Default)]
pub struct Card {
    /// The notes were brought in front of a deadline.
    pub front: bool,
    /// "Set waktu" is held: where it started and how many quarter hours it was dragged.
    held: Option<(f32, u32)>,
    tapped: Option<Instant>,
    /// "Diingat 15.10", until the card closes.
    said: Option<String>,
    /// Task ids of the lines as drawn.
    ids: Vec<String>,
}

impl Card {
    pub fn closed(&mut self) {
        (self.front, self.held, self.said) = (false, None, None);
    }

    pub fn click(&mut self, hit: Hit, _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_ACK => Some(Action::File(FileAnswer::Ack)),
            HIT_LATER => Some(Action::File(FileAnswer::Later)),
            HIT_NOTE => Some(Action::ShowTask(self.ids.get(hit.a)?.clone())),
            HIT_NOTES_LINE => {
                self.front = true;
                None
            }
            HIT_DEADLINE_LINE => {
                self.front = false;
                None
            }
            _ => None,
        }
    }

    pub fn press(&mut self, hit: Hit, y: f32) -> bool {
        if hit.kind != HIT_WHEN {
            return false;
        }
        (self.held, self.said) = (Some((y, 0)), None);
        true
    }

    pub fn drag(&mut self, y: f32) -> bool {
        let Some((from, steps)) = self.held.as_mut() else { return false };
        // either direction counts: further is later
        let next = ((y - *from).abs() / STEP_PX) as u32;
        let changed = next != *steps;
        *steps = next;
        changed
    }

    /// Letting go: the dragged time, or two hours on the second click, or nothing.
    pub fn release(&mut self) -> Option<Action> {
        let (_, steps) = self.held.take()?;
        let now = now();
        let at = if steps > 0 {
            filemem::dragged(now, steps)
        } else if self.tapped.take().is_some_and(|t| t.elapsed() <= DOUBLE_CLICK) {
            filemem::in_two_hours(now)
        } else {
            self.tapped = Some(Instant::now());
            return None;
        };
        self.said = Some(format!("Diingat {}", filemem::when_label(now, at)));
        Some(Action::File(FileAnswer::Until(at)))
    }

    pub fn content(&mut self, f: &mut Frame, data: &Shared, view: &FileView, a: f32) -> Result<()> {
        self.ids.clear();
        let a = a * ((data.card - 0.5) * 2.0).clamp(0.0, 1.0);
        if a <= 0.0 {
            return Ok(());
        }
        let left = ui::WIN_W - ui::PANEL_W;
        let top = data.notch_y + ui::NOTCH_FILLET;
        let (x0, x1) = (left + 48.0, ui::WIN_W - 16.0);
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let head = f.format(Face::Display, DWRITE_FONT_WEIGHT_BOLD, 12.0, lead, mid, false, true)?;
        let side = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, DWRITE_TEXT_ALIGNMENT_TRAILING, mid, false, true)?;
        let line = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 12.0, lead, mid, false, true)?;
        let hov = f.hovered();
        let tint = color(data, view);
        let ready = data.card >= 1.0;

        let mut y = top + 10.0;
        if let Some(first) = data.reminder.first() {
            // SAFETY: f.brush is valid.
            unsafe { f.brush.SetColor(&rgba(RED, a)) };
            icons::draw(f.dc, &f.brush, Icon::Clock, x0, top + 11.0, 12.0);
            let text = format!("{} · {}", first.label, first.title);
            let r = [x0, top + 8.0, x1, top + 26.0];
            draw_text(f.dc, &f.brush, &line, &text, rect_f(x0 + 18.0, r[1], r[2], r[3]), rgba(RED, a));
            if ready {
                f.hit(HIT_DEADLINE_LINE, 0, 0, r);
            }
            y = top + 29.0;
        }

        // SAFETY: f.brush is valid.
        unsafe { f.brush.SetColor(&rgba(tint, a)) };
        icons::draw(f.dc, &f.brush, Icon::Clip, x0, y + 4.0, 13.0);
        draw_text(f.dc, &f.brush, &head, &view.name, rect_f(x0 + 20.0, y, x0 + 168.0, y + 21.0), rgba(INK, a));
        // where the project name sits: the time being chosen, the answer, or the button's name
        let time = self.held.filter(|h| h.1 > 0).map(|h| {
            let now = now();
            filemem::when_label(now, filemem::dragged(now, h.1))
        });
        let named = hov.and_then(|(kind, ..)| BUTTONS.get(kind.checked_sub(FIRST_HIT)? as usize)).map(|b| b.1.to_owned());
        let project = view.notes.first().and_then(|t| data.tabs.iter().find(|tab| tab.id == t.project_id));
        let right = time
            .or_else(|| self.said.clone())
            .or(named)
            .map(|text| (text, INK))
            .or_else(|| project.map(|p| (p.title.clone(), tint)));
        if let Some((text, color)) = right {
            draw_text(f.dc, &f.brush, &side, &text, rect_f(x0 + 172.0, y, x1, y + 21.0), rgba(color, a));
        }

        y += 24.0;
        let room = ((top + ui::NOTCH_BODY_H - 4.0 - y) / NOTE_H) as usize;
        // the last line says how many more there are
        let shown = if view.notes.len() > room { room.saturating_sub(1) } else { view.notes.len() };
        for (i, note) in view.notes.iter().take(shown).enumerate() {
            let r = [x0, y, x1, y + NOTE_H];
            let alpha = if hov == Some((HIT_NOTE, i, 0)) { a * (1.0 - 0.2 * data.hover_t) } else { a };
            let mut title_end = r[2];
            if let Some(from) = view.from.get(i).and_then(Option::as_deref) {
                let tab = data.tabs.iter().find(|tab| tab.id == note.project_id);
                let tag = tab.map_or_else(|| from.to_owned(), |p| format!("{from} · {}", p.title));
                title_end -= 106.0;
                let color = tab.map_or(INK, |p| p.color);
                draw_text(f.dc, &f.brush, &side, &tag, rect_f(title_end + 6.0, r[1], r[2], r[3]), rgba(color, a));
            }
            draw_text(f.dc, &f.brush, &line, &note.title, rect_f(r[0], r[1], title_end, r[3]), rgba(INK, alpha));
            if ready {
                f.hit(HIT_NOTE, i, 0, r);
            }
            self.ids.push(note.id.clone());
            y += NOTE_H;
        }
        if view.notes.len() > shown {
            let text = format!("+{} lagi", view.notes.len() - shown);
            draw_text(f.dc, &f.brush, &line, &text, rect_f(x0, y, x1, y + NOTE_H), rgba(tint, a));
        }

        for (i, ((icon, _), dy)) in BUTTONS.iter().zip(card::BTN_YS).enumerate() {
            let kind = FIRST_HIT + i as u8;
            let on = hov.is_some_and(|h| h.0 == kind) || (kind == HIT_WHEN && self.held.is_some());
            let color = if i == 0 { tint } else { INK };
            card::button(f, data, *icon, (left + 20.0, top + dy), color, on, a);
            if ready {
                f.hit(kind, i, 0, [left, top + dy - 16.0, left + 40.0, top + dy + 16.0]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_time_needs_a_drag_or_a_second_click() {
        let when = Hit { owner: 0, kind: HIT_WHEN, a: 2, b: 0 };
        let mut c = Card::default();
        assert!(!c.press(Hit { kind: HIT_ACK, ..when }, 0.0));
        // dragged back to where it started: nothing
        assert!(c.press(when, 100.0));
        assert!(c.drag(70.0) && c.drag(101.0));
        assert!(c.release().is_none());
        // the second click in time
        c.press(when, 100.0);
        assert!(matches!(c.release(), Some(Action::File(FileAnswer::Until(_)))));
        assert!(c.said.as_deref().is_some_and(|s| s.starts_with("Diingat ")));
        c.press(when, 100.0);
        c.drag(118.0);
        assert!(matches!(c.release(), Some(Action::File(FileAnswer::Until(_)))));
    }
}
