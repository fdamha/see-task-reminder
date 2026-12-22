//! Command palette (Ctrl+K): task search, or commands after ">". Port of CommandPalette.tsx.

use std::time::Instant;

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::anim::Smooth;
use crate::data::Shared;
use crate::features::{Action, Face, Feature, FocusPick, Frame, Hit, Key};
use crate::paint::{clip_rect, draw_text, measure_text, rect_f, rgba, rrect};

const HIT_BACKDROP: u8 = 0;
const HIT_BOX: u8 = 1;
const HIT_ESC: u8 = 2;
const HIT_ROW: u8 = 3;

const WANT_H: f32 = 480.0;
const MIN_OPEN_H: f32 = 360.0;
const PAD: f32 = 10.0;
const BOX_TOP: f32 = 36.0;
const INPUT_H: f32 = 34.0;
const FOOT_H: f32 = 22.0;
const LIST_PAD: f32 = 6.0;
const ROW_H: f32 = 28.0;
const NOTE_ROW_H: f32 = 40.0;
const EMPTY_H: f32 = 48.0;
const TASK_LIMIT: usize = 12;
const MAX_QUERY: usize = 200;

struct Row {
    label: String,
    /// Right-aligned: category of a task, or a command hint.
    hint: String,
    notes: Option<String>,
    color: Option<u32>,
    done: bool,
    act: Action,
}

impl Row {
    fn height(&self) -> f32 {
        if self.notes.is_some() { NOTE_ROW_H } else { ROW_H }
    }
}

/// (is command mode, lowercase query).
fn parse_query(raw: &str) -> (bool, String) {
    let s = raw.trim();
    match s.strip_prefix('>') {
        Some(rest) => (true, rest.trim().to_lowercase()),
        None => (false, s.to_lowercase()),
    }
}

/// Sort rank of a task for a lowercase query; `None` = no match.
fn task_rank(title: &str, notes: Option<&str>, done: bool, query: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(if done { 2 } else { 0 });
    }
    let in_title = title.to_lowercase().contains(query);
    if !in_title && !notes.is_some_and(|n| n.to_lowercase().contains(query)) {
        return None;
    }
    Some(if done { 4 } else { 0 } + u8::from(!in_title))
}

/// Every word of the query appears in the label or the keywords.
fn command_matches(label: &str, keywords: &str, query: &str) -> bool {
    let hay = format!("{label} {keywords}").to_lowercase();
    query.split_whitespace().all(|w| hay.contains(w))
}

fn task_rows(query: &str, data: &Shared) -> Vec<Row> {
    let tasks = &data.cache.tasks;
    let mut found: Vec<_> = tasks
        .iter()
        .filter(|t| !t.parent_id.as_ref().is_some_and(|p| tasks.iter().any(|o| &o.id == p)))
        .filter_map(|t| Some((task_rank(&t.title, t.notes.as_deref(), t.completed, query)?, t)))
        .collect();
    found.sort_by_cached_key(|(rank, t)| (*rank, t.title.to_lowercase()));
    found
        .into_iter()
        .take(TASK_LIMIT)
        .map(|(_, t)| {
            let tab = data.tabs.iter().find(|tab| tab.id == t.project_id);
            Row {
                label: t.title.clone(),
                hint: match (t.completed, tab) {
                    (true, _) => "Selesai".into(),
                    (false, Some(tab)) => tab.title.clone(),
                    (false, None) => "Tugas".into(),
                },
                notes: t
                    .notes
                    .as_deref()
                    .map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
                    .filter(|n| !n.is_empty()),
                color: Some(tab.map_or(0xf4d18c, |tab| tab.color)),
                done: t.completed,
                act: Action::ShowTask(t.id.clone()),
            }
        })
        .collect()
}

fn command_rows(query: &str, data: &Shared) -> Vec<Row> {
    let mut out = Vec::new();
    let mut add = |label: String, keywords: &str, hint: String, color: Option<u32>, act: Action| {
        if command_matches(&label, keywords, query) {
            out.push(Row { label, hint, notes: None, color, done: false, act });
        }
    };
    add("Atur Layout".into(), "atur layout bento grid ukuran susun arrange", String::new(), None, Action::ArrangeLayout);
    let pin = if data.pinned { "Lepas pin panel" } else { "Pin panel" };
    add(pin.into(), "pin sematkan tahan panel", String::new(), None, Action::TogglePin);
    add("Mode Fokus (1 jam)".into(), "focus mode fokus 1 jam mute", String::new(), None, Action::Focus(FocusPick::Hour));
    add(
        "Mode Fokus (Aktif terus)".into(),
        "focus mode fokus aktif terus sampai dimatikan",
        String::new(),
        None,
        Action::Focus(FocusPick::Always),
    );
    add(
        "Matikan Mode Fokus".into(),
        "focus mode fokus off matikan nonaktif",
        String::new(),
        None,
        Action::Focus(FocusPick::Off),
    );
    for (mode, name, words) in [
        ("system", "Ikuti sistem", "sistem system otomatis auto"),
        ("light", "Terang", "terang light cerah siang"),
        ("dark", "Gelap", "gelap dark malam"),
    ] {
        let active = if data.theme_mode == mode { " (aktif)" } else { "" };
        add(
            format!("Tema: {name}{active}"),
            &format!("tema theme mode {words}"),
            String::new(),
            None,
            Action::SetTheme(mode.into()),
        );
    }
    add("Sinkron sekarang".into(), "sync refresh sinkron google tasks", String::new(), None, Action::Sync);
    for (i, tab) in data.tabs.iter().enumerate() {
        add(
            format!("Pindah kategori: {}", tab.title),
            "kategori tab pindah",
            if i < 9 { (i + 1).to_string() } else { String::new() },
            Some(tab.color),
            Action::SelectTab(tab.id.clone()),
        );
    }
    add("Buka folder data".into(), "appdata cache explorer folder data", String::new(), None, Action::OpenDataDir);
    add(
        "Cek update".into(),
        "update pembaruan versi terbaru",
        "Buka halaman unduhan".into(),
        None,
        Action::CheckUpdate,
    );
    add("Kategori baru".into(), "tambah buat kategori daftar list", String::new(), None, Action::CategoryMenu(None));
    add("Pengaturan".into(), "setting settings opsi", String::new(), None, Action::OpenSettings);
    add("Tutup panel".into(), "tutup close sembunyikan", "Esc".into(), None, Action::Close);
    out
}

fn results(raw: &str, data: &Shared) -> Vec<Row> {
    let (commands, query) = parse_query(raw);
    if commands { command_rows(&query, data) } else { task_rows(&query, data) }
}

#[derive(Default)]
pub struct Palette {
    open: bool,
    query: String,
    selected: usize,
    scroll: Smooth,
    max_scroll: f32,
    animate: bool,
    /// Scroll the selected row into view on the next draw.
    reveal: bool,
}

impl Palette {
    fn reset_list(&mut self) {
        self.selected = 0;
        self.scroll.snap(0.0);
    }

    fn execute(&mut self, index: usize, data: &Shared) -> Option<Action> {
        let row = results(&self.query, data).into_iter().nth(index)?;
        self.dismiss();
        Some(row.act)
    }
}

impl Feature for Palette {
    fn open_palette(&mut self) {
        self.open = true;
        self.query.clear();
        self.reset_list();
    }

    fn modal(&self) -> bool {
        self.open
    }

    fn holds_open(&self) -> bool {
        self.open
    }

    fn dismiss(&mut self) {
        self.open = false;
        self.query.clear();
        self.reset_list();
    }

    fn animating(&self) -> bool {
        self.open && self.scroll.moving()
    }

    fn desired_height(&self) -> Option<f32> {
        // fixed, so the panel does not jump while typing
        self.open.then_some(WANT_H)
    }

    fn min_height(&self) -> f32 {
        if self.open { MIN_OPEN_H } else { 0.0 }
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        if !self.open {
            return Ok(());
        }
        self.animate = data.animate;
        let t = f.theme;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let fmt_input = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 12.0, lead, mid, false, false)?;
        let fmt_title = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5, lead, mid, false, true)?;
        let fmt_cmd = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.5, lead, mid, false, true)?;
        let fmt_note = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.0, lead, mid, false, true)?;
        let fmt_hint =
            f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 9.5, DWRITE_TEXT_ALIGNMENT_TRAILING, mid, false, true)?;
        let fmt_foot = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 9.5, lead, mid, false, false)?;
        let fmt_center =
            f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 10.0, DWRITE_TEXT_ALIGNMENT_CENTER, mid, false, false)?;

        // Scrim over the whole panel; registered first so clicks never leak below.
        let (px0, px1) = (f.x0 - PAD, f.x1 + PAD);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(0x000000, 0.45));
            f.dc.FillRoundedRectangle(&rrect(px0, 0.0, px1, data.panel_h, 24.0), &f.brush);
        }
        f.hit(HIT_BACKDROP, 0, 0, [px0, 0.0, px1, data.panel_h]);

        let rows = results(&self.query, data);
        self.selected = self.selected.min(rows.len().saturating_sub(1));
        let content_h = if rows.is_empty() {
            EMPTY_H
        } else {
            rows.iter().map(Row::height).sum::<f32>()
        } + LIST_PAD * 2.0;

        let (x0, x1) = (f.x0, f.x1);
        let chrome = INPUT_H + FOOT_H;
        let max_h = (data.panel_h - BOX_TOP - PAD).max(chrome + ROW_H);
        let box_h = (content_h + chrome).min(max_h);
        let box_rr = rrect(x0, BOX_TOP, x1, BOX_TOP + box_h, 16.0);
        let list_top = BOX_TOP + INPUT_H;
        let list_bottom = BOX_TOP + box_h - FOOT_H;
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.popover, 1.0));
            f.dc.FillRoundedRectangle(&box_rr, &f.brush);
            f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1));
            f.dc.DrawRoundedRectangle(&box_rr, &f.brush, 1.0, None);
            f.dc.FillRectangle(&rect_f(x0, list_top, x1, list_top + 1.0), &f.brush);
            f.dc.FillRectangle(&rect_f(x0, list_bottom, x1, list_bottom + 1.0), &f.brush);
        }
        f.hit(HIT_BOX, 0, 0, [x0, BOX_TOP, x1, BOX_TOP + box_h]);

        // Input line with a caret; a long query shows its end.
        let esc = [x1 - 40.0, BOX_TOP + 8.0, x1 - 10.0, BOX_TOP + INPUT_H - 8.0];
        let (tx0, tx1) = (x0 + 12.0, esc[0] - 8.0);
        let (_, tw, _) = measure_text(f.dw, &fmt_input, &self.query, 10_000.0)?;
        let shift = (tw - (tx1 - tx0 - 2.0)).max(0.0);
        // SAFETY: f.dc is valid; balanced by PopAxisAlignedClip below.
        unsafe {
            f.dc.PushAxisAlignedClip(&rect_f(tx0, BOX_TOP, tx1, list_top), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        };
        if self.query.is_empty() {
            draw_text(
                f.dc,
                &f.brush,
                &fmt_input,
                "Cari tugas atau ketik > untuk aksi...",
                rect_f(tx0 + 4.0, BOX_TOP, tx1, list_top),
                rgba(t.muted_2, 1.0),
            );
        } else {
            draw_text(
                f.dc,
                &f.brush,
                &fmt_input,
                &self.query,
                rect_f(tx0 - shift, BOX_TOP, tx0 + tw + 4.0, list_top),
                rgba(t.ink, 1.0),
            );
        }
        let caret = tx0 - shift + tw;
        // SAFETY: f.dc and f.brush are valid; matches the push above.
        unsafe {
            f.brush.SetColor(&rgba(t.ink, 1.0));
            f.dc.FillRectangle(&rect_f(caret, BOX_TOP + 9.0, caret + 1.0, list_top - 9.0), &f.brush);
            f.dc.PopAxisAlignedClip();
            f.brush.SetColor(&rgba(t.surface_strong, 1.0));
            f.dc.FillRoundedRectangle(&rrect(esc[0], esc[1], esc[2], esc[3], 6.0), &f.brush);
        }
        draw_text(f.dc, &f.brush, &fmt_center, "Esc", rect_f(esc[0], esc[1], esc[2], esc[3]), rgba(t.muted, 1.0));
        f.hit(HIT_ESC, 0, 0, esc);
        f.tip("Tutup (Esc)");

        // Result list.
        let view_h = list_bottom - list_top - 1.0;
        self.max_scroll = (content_h - view_h).max(0.0);
        if self.reveal {
            self.reveal = false;
            let top = LIST_PAD + rows.iter().take(self.selected).map(Row::height).sum::<f32>();
            let bottom = top + rows.get(self.selected).map_or(0.0, Row::height);
            let cur = self.scroll.target();
            if top - LIST_PAD < cur {
                self.scroll.snap(top - LIST_PAD);
            } else if bottom + LIST_PAD > cur + view_h {
                self.scroll.snap(bottom + LIST_PAD - view_h);
            }
        }
        if self.scroll.target() > self.max_scroll {
            self.scroll.snap(self.max_scroll);
        }
        let raw = if data.animate { self.scroll.step(Instant::now()) } else { self.scroll.target() };
        let scroll = (raw * f.scale).round() / f.scale;

        let clip = [x0, list_top + 1.0, x1, list_bottom];
        // SAFETY: f.dc is valid; balanced by PopAxisAlignedClip below.
        unsafe {
            f.dc.PushAxisAlignedClip(&rect_f(clip[0], clip[1], clip[2], clip[3]), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        };
        let mut y = list_top + 1.0 + LIST_PAD - scroll;
        if rows.is_empty() {
            let text = if parse_query(&self.query).0 {
                "Tidak ada aksi yang cocok."
            } else {
                "Tidak ada tugas yang cocok."
            };
            draw_text(f.dc, &f.brush, &fmt_center, text, rect_f(x0, y, x1, y + EMPTY_H), rgba(t.muted, 1.0));
        }
        let hover = f.hovered();
        for (i, row) in rows.iter().enumerate() {
            let h = row.height();
            let r = [x0 + LIST_PAD, y, x1 - LIST_PAD, y + h];
            y += h;
            let Some(hit) = clip_rect(r, clip) else { continue };
            let bg = if i == self.selected {
                Some(t.surface_hover)
            } else if hover == Some((HIT_ROW, i, 0)) {
                Some(t.surface_strong)
            } else {
                None
            };
            if let Some(bg) = bg {
                // SAFETY: f.dc and f.brush are valid.
                unsafe {
                    f.brush.SetColor(&rgba(bg, 1.0));
                    f.dc.FillRoundedRectangle(&rrect(r[0], r[1], r[2], r[3], 10.0), &f.brush);
                }
            }
            let line = [r[1], r[1] + ROW_H.min(h) - if row.notes.is_some() { 4.0 } else { 0.0 }];
            let mut tx = r[0] + 10.0;
            if let Some(color) = row.color {
                let cy = (line[0] + line[1]) * 0.5;
                // SAFETY: f.dc and f.brush are valid.
                unsafe {
                    f.brush.SetColor(&rgba(color, 1.0));
                    f.dc.FillRoundedRectangle(&rrect(tx, cy - 4.0, tx + 8.0, cy + 4.0, 4.0), &f.brush);
                }
                tx += 16.0;
            }
            let hint_w = if row.hint.is_empty() {
                0.0
            } else {
                measure_text(f.dw, &fmt_hint, &row.hint, 96.0)?.1.min(96.0).ceil() + 1.0
            };
            let right = r[2] - 10.0;
            let title_right = right - hint_w - 6.0;
            let fmt = if matches!(row.act, Action::ShowTask(_)) { &fmt_title } else { &fmt_cmd };
            let ink = if row.done { t.muted } else { t.ink };
            draw_text(f.dc, &f.brush, fmt, &row.label, rect_f(tx, line[0], title_right, line[1]), rgba(ink, 1.0));
            if row.done {
                let w = measure_text(f.dw, fmt, &row.label, 10_000.0)?.1.min(title_right - tx);
                let cy = (line[0] + line[1]) * 0.5;
                // SAFETY: f.dc and f.brush are valid.
                unsafe {
                    f.brush.SetColor(&rgba(ink, 1.0));
                    f.dc.FillRectangle(&rect_f(tx, cy, tx + w, cy + 1.0), &f.brush);
                }
            }
            if hint_w > 0.0 {
                draw_text(
                    f.dc,
                    &f.brush,
                    &fmt_hint,
                    &row.hint,
                    rect_f(right - hint_w, line[0], right, line[1]),
                    rgba(t.muted, 1.0),
                );
            }
            if let Some(notes) = &row.notes {
                draw_text(
                    f.dc,
                    &f.brush,
                    &fmt_note,
                    notes,
                    rect_f(tx, line[1], right, r[3] - 3.0),
                    rgba(t.muted, 1.0),
                );
            }
            f.hit(HIT_ROW, i, 0, hit);
        }
        // SAFETY: matches PushAxisAlignedClip above.
        unsafe { f.dc.PopAxisAlignedClip() };

        let foot = rect_f(x0 + 10.0, list_bottom, x1 - 10.0, BOX_TOP + box_h);
        let mode = if parse_query(&self.query).0 { "Mode aksi aktif" } else { "Ketik > untuk mode aksi" };
        draw_text(f.dc, &f.brush, &fmt_foot, mode, foot, rgba(t.muted, 1.0));
        draw_text(f.dc, &f.brush, &fmt_hint, "Panah · Enter", foot, rgba(t.muted, 1.0));
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_BACKDROP | HIT_ESC => {
                self.dismiss();
                None
            }
            HIT_ROW => self.execute(hit.a, data),
            _ => None,
        }
    }

    fn key(&mut self, key: Key, data: &Shared) -> Option<Option<Action>> {
        if !self.open {
            return None;
        }
        match key {
            Key::Escape => self.dismiss(),
            Key::Enter => return Some(self.execute(self.selected, data)),
            Key::Up | Key::Down => {
                let n = results(&self.query, data).len();
                if n > 0 {
                    let step = if key == Key::Up { n - 1 } else { 1 };
                    self.selected = (self.selected.min(n - 1) + step) % n;
                    self.reveal = true;
                }
            }
            _ => {}
        }
        Some(None)
    }

    fn char_input(&mut self, c: char, _data: &Shared) -> Option<Option<Action>> {
        if !self.open {
            return None;
        }
        if c == '\u{8}' {
            if self.query.pop().is_some() {
                self.reset_list();
            }
        } else if !c.is_control() && self.query.chars().count() < MAX_QUERY {
            self.query.push(c);
            self.reset_list();
        }
        Some(None)
    }

    fn wheel(&mut self, _y: f32, notches: f32, horizontal: bool) -> Option<bool> {
        if !self.open {
            return None;
        }
        let delta = -notches * 100.0;
        let prev = self.scroll.target();
        let next = (prev + delta).clamp(0.0, self.max_scroll);
        if horizontal || (next - prev).abs() <= 0.01 {
            return Some(false);
        }
        if !self.animate || notches.abs() < 1.0 {
            self.scroll.snap(next);
        } else {
            self.scroll.add(delta, self.max_scroll);
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_and_matching() {
        assert_eq!(parse_query("  > Tema  "), (true, "tema".to_owned()));
        assert_eq!(parse_query(" Rapat "), (false, "rapat".to_owned()));
        assert_eq!(task_rank("Rapat tim", None, false, "rapat"), Some(0));
        assert_eq!(task_rank("Lain", Some("bahan Rapat"), false, "rapat"), Some(1));
        assert_eq!(task_rank("Rapat tim", None, true, "rapat"), Some(4));
        assert_eq!(task_rank("Lain", None, false, "rapat"), None);
        assert_eq!(task_rank("Lain", None, true, ""), Some(2));
        assert!(command_matches("Tema: Gelap", "dark", "tema dark"));
        assert!(!command_matches("Tema: Gelap", "dark", "tema terang"));
        assert!(command_matches("Sinkron sekarang", "", ""));
    }

    #[test]
    fn typing_picks_commands() {
        let data = Shared::new(700.0);
        let mut p = Palette::default();
        p.open_palette();
        for c in ">tutupx\u{8}".chars() {
            p.char_input(c, &data);
        }
        assert!(matches!(p.key(Key::Enter, &data), Some(Some(Action::Close))));
        assert!(!p.modal());
        assert!(p.key(Key::Enter, &data).is_none());
    }
}
