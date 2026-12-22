//! Category popover: name a new category, or recolor and delete an existing one.
//! Deleting removes the Google list, so it always takes two separate activations.

use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows_numerics::Vector2;

use crate::data::{Shared, COLOR_HEX, COLOR_IDS};
use crate::features::popover::{self, EDGE as MARGIN, HIT_BACKDROP};
use crate::features::{Action, Face, Feature, Frame, Hit, Key};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect};

const NEW_W: f32 = 220.0;
const PAD: f32 = 8.0;
const GAP: f32 = 8.0;
const LABEL_H: f32 = 16.0;
const INPUT_H: f32 = 28.0;
const BTN_H: f32 = 24.0;
const BTN_W: f32 = 60.0;
const DOT: f32 = 20.0;
const MAX_NAME: usize = 100;
/// A double click or double Enter must not reach the confirm button.
const ARM_DELAY: Duration = Duration::from_millis(500);
const ACCENT: u32 = 0xf4d18c;
const DELETE_BG: u32 = 0x991b1b;

const HIT_ITEM: u8 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    Cancel,
    Create,
    Rename,
    Color(usize),
    Delete,
    Confirm,
}

impl Item {
    fn to_ab(self) -> (usize, usize) {
        match self {
            Self::Cancel => (0, 0),
            Self::Create => (1, 0),
            Self::Color(i) => (2, i),
            Self::Delete => (3, 0),
            Self::Confirm => (4, 0),
            Self::Rename => (5, 0),
        }
    }

    fn from_ab(a: usize, b: usize) -> Option<Self> {
        match a {
            0 => Some(Self::Cancel),
            1 => Some(Self::Create),
            2 if b < COLOR_IDS.len() => Some(Self::Color(b)),
            3 => Some(Self::Delete),
            4 => Some(Self::Confirm),
            5 => Some(Self::Rename),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct Category {
    open: bool,
    /// `None` = new category.
    project: Option<String>,
    name: String,
    /// Initial title of the existing category, to skip no-op renames.
    orig_name: String,
    name_loaded: bool,
    /// When "Hapus kategori" was activated; `None` = not confirming.
    armed: Option<Instant>,
    focus: Option<usize>,
    cursor: (f32, f32),
}

impl Category {
    fn items(&self) -> Vec<Item> {
        // Buat/Simpan first: Tab and arrows land on it before Batal, so Enter never discards the name by accident
        if self.project.is_none() {
            return vec![Item::Create, Item::Cancel];
        }
        let mut out = Vec::new();
        if self.armed.is_none() {
            out.push(Item::Rename);
        }
        out.extend((0..COLOR_IDS.len()).map(Item::Color));
        if self.armed.is_some() {
            out.extend([Item::Cancel, Item::Confirm]);
        } else {
            out.push(Item::Delete);
        }
        out
    }

    fn height(&self) -> f32 {
        if self.project.is_none() {
            PAD * 2.0 + LABEL_H + GAP + INPUT_H + GAP + BTN_H
        } else if self.armed.is_none() {
            PAD * 2.0 + DOT + GAP * 2.0 + INPUT_H + GAP + BTN_H
        } else {
            PAD * 2.0 + DOT + GAP * 2.0 + LABEL_H * 2.0 + GAP + BTN_H
        }
    }

    fn activate(&mut self, item: Item, now: Instant) -> Option<Action> {
        match item {
            Item::Cancel => {
                if self.armed.take().is_some() {
                    self.focus = None;
                } else {
                    self.dismiss();
                }
                None
            }
            Item::Create => {
                let title = self.name.trim().to_owned();
                if title.is_empty() {
                    return None;
                }
                self.dismiss();
                Some(Action::CreateProject(title))
            }
            Item::Rename => {
                let project_id = self.project.clone()?;
                let title = self.name.trim().to_owned();
                if title.is_empty() {
                    return None;
                }
                let unchanged = title == self.orig_name.trim();
                self.dismiss();
                if unchanged {
                    return None;
                }
                Some(Action::RenameProject { project_id, title })
            }
            Item::Color(i) => {
                let project_id = self.project.clone()?;
                let color = (*COLOR_IDS.get(i)?).to_owned();
                self.dismiss();
                Some(Action::SetProjectColor { project_id, color })
            }
            Item::Delete => {
                self.armed = Some(now);
                // focus must be moved again before Enter can confirm
                self.focus = None;
                None
            }
            Item::Confirm => {
                if now.duration_since(self.armed?) < ARM_DELAY {
                    return None;
                }
                let id = self.project.clone()?;
                self.dismiss();
                Some(Action::DeleteProject(id))
            }
        }
    }

    fn draw_name_field(&self, f: &mut Frame, rect: [f32; 4]) -> Result<()> {
        let t = f.theme;
        let fmt_input = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_REGULAR,
            12.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            false,
        )?;
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(rect[0], rect[1], rect[2], rect[3], 8.0), &f.brush);
        }
        let (text, color) = if self.name.is_empty() {
            ("Nama kategori...".to_owned(), t.muted)
        } else {
            // show the end of a long name, where the typing happens
            let mut shown = format!("{}|", self.name);
            while measure_text(f.dw, &fmt_input, &shown, 4000.0)?.1 > rect[2] - rect[0] - 20.0 && shown.len() > 1 {
                if let Some(ch) = shown.chars().next() {
                    shown.drain(..ch.len_utf8());
                }
            }
            (shown, t.ink)
        };
        draw_text(
            f.dc,
            &f.brush,
            &fmt_input,
            &text,
            rect_f(rect[0] + 10.0, rect[1], rect[2] - 10.0, rect[3]),
            rgba(color, 1.0),
        );
        Ok(())
    }

    fn button(&self, f: &mut Frame, item: Item, label: &str, r: [f32; 4], bg: u32, fg: u32) -> Result<()> {
        let fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            11.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;
        let (a, b) = item.to_ab();
        let hovered = f.hovered() == Some((HIT_ITEM, a, b));
        f.hit(HIT_ITEM, a, b, r);
        let rr = rrect(r[0], r[1], r[2], r[3], 8.0);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(bg, 1.0));
            f.dc.FillRoundedRectangle(&rr, &f.brush);
            if hovered || self.focus.and_then(|i| self.items().get(i).copied()) == Some(item) {
                f.brush.SetColor(&rgba(f.theme.ink, 1.0));
                f.dc.DrawRoundedRectangle(&rr, &f.brush, if hovered { 1.0 } else { 2.0 }, None);
            }
        }
        draw_text(f.dc, &f.brush, &fmt, label, rect_f(r[0], r[1], r[2], r[3]), rgba(fg, 1.0));
        Ok(())
    }
}

impl Feature for Category {
    fn open_category(&mut self, project_id: Option<String>, x: f32, y: f32) {
        *self = Self { open: true, project: project_id, cursor: (x, y), ..Self::default() };
    }

    fn modal(&self) -> bool {
        self.open
    }

    fn holds_open(&self) -> bool {
        self.open
    }

    fn min_height(&self) -> f32 {
        if self.open {
            self.height() + MARGIN * 2.0
        } else {
            0.0
        }
    }

    fn dismiss(&mut self) {
        *self = Self::default();
    }

    fn data_changed(&mut self, data: &Shared) {
        if self.project.as_ref().is_some_and(|id| !data.cache.projects.iter().any(|p| &p.id == id)) {
            self.dismiss();
        }
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        if !self.open {
            return Ok(());
        }
        let t = f.theme;
        if !self.name_loaded {
            if let Some(id) = self.project.as_deref() {
                if let Some(project) = data.cache.projects.iter().find(|p| p.id == id) {
                    self.name = project.title.clone();
                    self.orig_name = project.title.clone();
                }
            }
            self.name_loaded = true;
        }
        let w = NEW_W;
        let h = self.height();
        let left = self.cursor.0.min(f.x1 + 10.0 - MARGIN - w).max(f.x0 - 10.0 + MARGIN);
        let top = self.cursor.1.min(data.panel_h - MARGIN - h).max(MARGIN);
        let (l, r) = (left + PAD, left + w - PAD);
        let mut y = top + PAD;

        let rect = [left, top, left + w, top + h];
        popover::hit_frame(f, rect);
        popover::draw_box(f, rect, 1.0);

        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let fmt_label = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, lead, mid, false, true)?;

        let Some(id) = self.project.as_deref() else {
            draw_text(f.dc, &f.brush, &fmt_label, "Kategori baru", rect_f(l, y, r, y + LABEL_H), rgba(t.ink, 1.0));
            y += LABEL_H + GAP;
            self.draw_name_field(f, [l, y, r, y + INPUT_H])?;
            y += INPUT_H + GAP;
            self.button(f, Item::Create, "Buat", [r - BTN_W, y, r, y + BTN_H], ACCENT, t.on_card)?;
            let cx = r - BTN_W - 6.0;
            return self.button(f, Item::Cancel, "Batal", [cx - BTN_W, y, cx, y + BTN_H], t.surface_hover, t.ink);
        };

        let Some(project) = data.cache.projects.iter().find(|p| p.id == id) else {
            return Ok(());
        };
        let current = data.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.color);
        let focused = self.focus.and_then(|i| self.items().get(i).copied());
        let step = (r - l - DOT) / (COLOR_HEX.len() - 1) as f32;
        for (i, &hex) in COLOR_HEX.iter().enumerate() {
            let x = l + i as f32 * step;
            let item = Item::Color(i);
            let (a, b) = item.to_ab();
            let hovered = f.hovered() == Some((HIT_ITEM, a, b));
            f.hit(HIT_ITEM, a, b, [x, y, x + DOT, y + DOT]);
            let point = Vector2 { X: x + DOT * 0.5, Y: y + DOT * 0.5 };
            let radius = DOT * 0.5 + if hovered { 1.0 } else { 0.0 };
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(hex, 1.0));
                f.dc.FillEllipse(&D2D1_ELLIPSE { point, radiusX: radius, radiusY: radius }, &f.brush);
                f.brush.SetColor(&rgba(t.ink, 1.0));
                if current == Some(hex) {
                    f.dc.DrawEllipse(&D2D1_ELLIPSE { point, radiusX: radius + 1.0, radiusY: radius + 1.0 }, &f.brush, 2.0, None);
                }
                if focused == Some(item) {
                    f.dc.DrawEllipse(&D2D1_ELLIPSE { point, radiusX: radius + 3.0, radiusY: radius + 3.0 }, &f.brush, 1.0, None);
                }
            }
        }
        y += DOT + GAP;
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1));
            f.dc.DrawLine(Vector2 { X: l, Y: y + 0.5 }, Vector2 { X: r, Y: y + 0.5 }, &f.brush, 1.0, None);
        }
        y += GAP;

        if self.armed.is_none() {
            let ir = r - BTN_W - 6.0;
            self.draw_name_field(f, [l, y, ir, y + INPUT_H])?;
            self.button(f, Item::Rename, "Simpan", [r - BTN_W, y, r, y + INPUT_H], ACCENT, t.on_card)?;
            y += INPUT_H + GAP;
            return self.button(f, Item::Delete, "Hapus kategori", [l, y, r, y + BTN_H], t.surface_hover, t.st_danger);
        }
        let fmt_note = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 10.5, lead, mid, false, true)?;
        let question = format!("Hapus \"{}\"?", project.title);
        let count = data.cache.tasks.iter().filter(|task| task.project_id == id).count();
        let note = format!("{count} item di dalamnya ikut terhapus.");
        draw_text(f.dc, &f.brush, &fmt_label, &question, rect_f(l, y, r, y + LABEL_H), rgba(t.ink, 1.0));
        y += LABEL_H;
        draw_text(f.dc, &f.brush, &fmt_note, &note, rect_f(l, y, r, y + LABEL_H), rgba(t.muted, 1.0));
        y += LABEL_H + GAP;
        self.button(f, Item::Cancel, "Batal", [l, y, l + BTN_W, y + BTN_H], t.surface_hover, t.ink)?;
        self.button(f, Item::Confirm, "Yakin hapus", [l + BTN_W + 6.0, y, r, y + BTN_H], DELETE_BG, 0xffffff)
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_BACKDROP => {
                self.dismiss();
                None
            }
            HIT_ITEM => Item::from_ab(hit.a, hit.b).and_then(|item| self.activate(item, Instant::now())),
            _ => None,
        }
    }

    fn context(&mut self, hit: Hit, _data: &Shared) -> Option<Action> {
        if hit.kind == HIT_BACKDROP {
            self.dismiss();
        }
        None
    }

    fn wheel(&mut self, _y: f32, _notches: f32, _horizontal: bool) -> Option<bool> {
        self.open.then_some(false)
    }

    fn char_input(&mut self, c: char, _data: &Shared) -> Option<Option<Action>> {
        if !self.open {
            return None;
        }
        if self.project.is_none() || self.armed.is_none() {
            // typing returns focus to the field, so the next Enter saves instead of pressing a stale button
            // Tab also arrives here as a character: only real edits drop the button focus
            if c == '\u{8}' || c == '\u{16}' || !c.is_control() {
                self.focus = None;
            }
            if c == '\u{8}' {
                self.name.pop();
            } else if c == '\u{16}' {
                let clip = crate::menu::paste(HWND::default());
                let room = MAX_NAME.saturating_sub(self.name.chars().count());
                self.name.extend(clip.chars().filter(|ch| !ch.is_control()).take(room));
            } else if !c.is_control() && self.name.chars().count() < MAX_NAME {
                self.name.push(c);
            }
        }
        Some(None)
    }

    fn key(&mut self, key: Key, _data: &Shared) -> Option<Option<Action>> {
        if !self.open {
            return None;
        }
        let items = self.items();
        let len = items.len();
        let focused = self.focus.and_then(|i| items.get(i).copied());
        match key {
            Key::Escape => self.dismiss(),
            Key::Down | Key::Right => self.focus = Some(self.focus.map_or(0, |i| (i + 1) % len)),
            Key::Up | Key::Left => self.focus = Some(self.focus.map_or(len - 1, |i| (i + len - 1) % len)),
            Key::Enter => {
                // in a name field, Enter without a focused button saves
                let default_item = if self.project.is_none() {
                    Some(Item::Create)
                } else if self.armed.is_none() {
                    Some(Item::Rename)
                } else {
                    None
                };
                let item = focused.or(default_item);
                return Some(item.and_then(|item| self.activate(item, Instant::now())));
            }
            // while naming, Space is a character (it arrives through char_input)
            Key::Space if self.armed.is_some() => {
                return Some(focused.and_then(|item| self.activate(item, Instant::now())));
            }
            _ => {}
        }
        Some(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_needs_two_separate_activations() {
        let mut c = Category::default();
        c.open_category(Some("p1".into()), 0.0, 0.0);
        let t0 = Instant::now();
        assert!(c.activate(Item::Confirm, t0).is_none(), "not armed");
        assert!(c.activate(Item::Delete, t0).is_none());
        assert!(c.focus.is_none());
        assert!(c.activate(Item::Confirm, t0 + Duration::from_millis(100)).is_none(), "double click");
        assert!(matches!(c.activate(Item::Confirm, t0 + ARM_DELAY), Some(Action::DeleteProject(id)) if id == "p1"));
        assert!(!c.open);
    }

    #[test]
    fn rename_emits_only_for_non_empty_change() {
        let mut c = Category::default();
        c.open_category(Some("p1".into()), 0.0, 0.0);
        c.name = "Lama".into();
        c.orig_name = "Lama".into();
        c.name_loaded = true;
        let t0 = Instant::now();
        assert!(c.activate(Item::Rename, t0).is_none(), "unchanged title");
        assert!(!c.open);

        c.open_category(Some("p1".into()), 0.0, 0.0);
        c.name = "   ".into();
        c.orig_name = "Lama".into();
        c.name_loaded = true;
        assert!(c.activate(Item::Rename, t0).is_none(), "blank title");
        assert!(c.open);

        c.name = "  Baru  ".into();
        assert!(matches!(
            c.activate(Item::Rename, t0),
            Some(Action::RenameProject { project_id, title }) if project_id == "p1" && title == "Baru"
        ));
        assert!(!c.open);
    }
}
