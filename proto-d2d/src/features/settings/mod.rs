//! Full-panel settings overlay: theme, open trigger, animations, zoom, reminder times, and shortcut legend.

use std::time::Instant;

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::{D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ELLIPSE};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows_numerics::Vector2;

use crate::anim::Smooth;
use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit, Key};
use crate::icons::{self, Icon};
use crate::paint::{clip_rect, draw_text, mix_hex, rect_f, rgba, rrect, CARD_R};
use crate::reminder::Times;
use crate::settings::{Settings, ZOOMS};

const HIT_BACKDROP: u8 = 0;
const HIT_CLOSE: u8 = 1;
const HIT_OPT: u8 = 2;

const PANEL_R: f32 = 24.0;
const PAD: f32 = 10.0;
const HEADER_H: f32 = 26.0;
const BODY_GAP: f32 = 10.0;
const SEG_H: f32 = 24.0;
const SEG_R: f32 = 8.0;
const SEG_GAP: f32 = 4.0;
const LABEL_H: f32 = 16.0;
const NOTE_H: f32 = 14.0;
const ROW_GAP: f32 = 8.0;
const ROWS: usize = 6;
const SHORTCUT_ROW_H: f32 = 17.0;
const TIME_ROW_H: f32 = 22.0;
const TIME_ROW_GAP: f32 = 4.0;
/// Title and note above the first reminder row.
const TIME_HEAD_H: f32 = 18.0 + NOTE_H + 6.0;
const TIME_VALUE_W: f32 = 44.0;
const TIME_STEP: u16 = 30;
/// Rows `ROWS..ROWS + TIME_ROWS.len()` are reminder times: column 0 = "-", 1 = "+".
const TIME_ROWS: [&str; 5] = ["Sehari sebelumnya (H-1)", "Pagi", "Siang", "Sore", "Petang"];
const NAV_ROWS: usize = ROWS + TIME_ROWS.len();

const SHORTCUTS: [(&str, &str); 12] = [
    ("Alt+Shift+Y", "Buka/tutup panel"),
    ("Alt+Shift+N", "Tambah cepat"),
    ("Panah, Spasi, Enter", "Pilih, centang, edit"),
    ("Del, Ctrl+Z", "Hapus, urungkan"),
    ("#nama", "Pilih kategori"),
    ("1 sampai 9", "Pilih kategori"),
    ("N", "Tambah tugas"),
    ("Ctrl+K", "Cari"),
    ("besok, senin, tgl 5, +3", "Tanggal tugas"),
    ("jam 14", "Jam tugas"),
    ("!", "Fokus hari ini"),
    ("Klik kanan", "Menu kartu"),
];

fn row_title(row: usize) -> &'static str {
    match row {
        0 => "Tema",
        1 => "Buka panel",
        2 => "Efek animasi",
        3 => "Ukuran tampilan",
        4 => "Catatan file nyala lagi tiap jam",
        _ => "Bunyi notifikasi",
    }
}

fn row_options(row: usize) -> &'static [&'static str] {
    match row {
        0 => &["Sistem", "Terang", "Gelap"],
        1 => &["Arahkan", "Klik"],
        2 => &["Nyala", "Mati"],
        3 => &["100%", "115%", "130%"],
        _ => &["Nyala", "Mati"],
    }
}

fn current_col(row: usize, data: &Shared) -> usize {
    match row {
        0 => match data.theme_mode.as_str() {
            "light" => 1,
            "dark" => 2,
            _ => 0,
        },
        1 => if data.settings.hover_open { 0 } else { 1 },
        2 => if data.settings.effects { 0 } else { 1 },
        3 => ZOOMS.iter().position(|&z| z == data.settings.zoom).unwrap_or(0),
        4 => if data.settings.relight { 0 } else { 1 },
        _ => if data.settings.sound { 0 } else { 1 },
    }
}

fn time_field(times: &mut Times, i: usize) -> Option<&mut u16> {
    Some(match i {
        0 => &mut times.day_before,
        1 => &mut times.morning,
        2 => &mut times.noon,
        3 => &mut times.afternoon,
        4 => &mut times.evening,
        _ => return None,
    })
}

/// The next half hour earlier or later, within 00:30..23:30.
fn step_time(minutes: u16, later: bool) -> u16 {
    let next = if later {
        (minutes / TIME_STEP + 1) * TIME_STEP
    } else {
        minutes.div_ceil(TIME_STEP).saturating_sub(1) * TIME_STEP
    };
    next.clamp(TIME_STEP, 24 * 60 - TIME_STEP)
}

fn action_for(row: usize, col: usize, data: &Shared) -> Option<Action> {
    if row >= ROWS {
        let mut times = data.settings.times;
        let value = time_field(&mut times, row - ROWS)?;
        *value = step_time(*value, col == 1);
        return Some(Action::SetSettings(Settings { times, ..data.settings }));
    }
    match row {
        0 => {
            let mode = match col {
                1 => "light",
                2 => "dark",
                _ => "system",
            };
            Some(Action::SetTheme(mode.to_owned()))
        }
        1 => Some(Action::SetSettings(Settings {
            hover_open: col == 0,
            ..data.settings
        })),
        2 => Some(Action::SetSettings(Settings {
            effects: col == 0,
            ..data.settings
        })),
        3 => {
            let zoom = *ZOOMS.get(col)?;
            Some(Action::SetSettings(Settings { zoom, ..data.settings }))
        }
        4 => Some(Action::SetSettings(Settings { relight: col == 0, ..data.settings })),
        5 => Some(Action::SetSettings(Settings { sound: col == 0, ..data.settings })),
        _ => None,
    }
}

fn times_height() -> f32 {
    let n = TIME_ROWS.len() as f32;
    PAD + TIME_HEAD_H + n * TIME_ROW_H + (n - 1.0) * TIME_ROW_GAP + PAD
}

fn card_heights() -> (f32, f32) {
    let card1_h = PAD + (LABEL_H + 4.0 + SEG_H) * ROWS as f32 + ROW_GAP * (ROWS - 1) as f32 + 3.0 + NOTE_H + PAD;
    let card2_h = PAD + 18.0 + 6.0 + SHORTCUTS.len() as f32 * SHORTCUT_ROW_H + PAD;
    (card1_h, card2_h)
}

fn full_height() -> f32 {
    let (card1_h, card2_h) = card_heights();
    PAD + HEADER_H + BODY_GAP + card1_h + 8.0 + times_height() + 8.0 + card2_h + PAD
}

fn row_bounds(row: usize) -> (f32, f32) {
    if row >= ROWS {
        let y = card_heights().0 + 8.0 + PAD + TIME_HEAD_H + (row - ROWS) as f32 * (TIME_ROW_H + TIME_ROW_GAP);
        return (y, y + TIME_ROW_H);
    }
    let mut y = PAD;
    for r in 0..row {
        y += LABEL_H + 4.0 + SEG_H;
        if r == 2 {
            y += 3.0 + NOTE_H;
        }
        y += ROW_GAP;
    }
    let mut h = LABEL_H + 4.0 + SEG_H;
    if row == 2 {
        h += 3.0 + NOTE_H;
    }
    (y, y + h)
}

#[derive(Default)]
pub struct SettingsPage {
    open: bool,
    animate: bool,
    scroll: Smooth,
    max_scroll: f32,
    body_h: f32,
    focus: Option<(usize, usize)>,
}

impl SettingsPage {
    fn scroll_to(&mut self, target: f32) {
        let clamped = target.clamp(0.0, self.max_scroll);
        if self.animate {
            self.scroll.to(clamped);
        } else {
            self.scroll.snap(clamped);
        }
    }

    fn ensure_row_visible(&mut self, row: usize) {
        if self.max_scroll <= 0.0 || self.body_h <= 0.0 {
            return;
        }
        let (top, bottom) = row_bounds(row);
        let cur = self.scroll.target();
        if top < cur {
            self.scroll_to(top - PAD);
        } else if bottom > cur + self.body_h {
            self.scroll_to(bottom + PAD - self.body_h);
        }
    }
}

impl Feature for SettingsPage {
    fn open_settings(&mut self) {
        self.open = true;
        self.scroll.snap(0.0);
        self.focus = None;
    }

    fn modal(&self) -> bool {
        self.open
    }

    fn holds_open(&self) -> bool {
        self.open
    }

    fn animating(&self) -> bool {
        self.open && self.scroll.moving()
    }

    fn desired_height(&self) -> Option<f32> {
        self.open.then(full_height)
    }

    fn dismiss(&mut self) {
        self.open = false;
        self.scroll.snap(0.0);
        self.focus = None;
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        if !self.open {
            return Ok(());
        }
        self.animate = data.animate;
        let t = f.theme;
        let px0 = f.x0 - PAD;
        let px1 = f.x1 + PAD;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let trail = DWRITE_TEXT_ALIGNMENT_TRAILING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;

        // Full-panel canvas backdrop; registered first so clicks never leak below.
        let panel_rr = rrect(px0, 0.0, px1, data.panel_h, PANEL_R);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.canvas, 1.0));
            f.dc.FillRoundedRectangle(&panel_rr, &f.brush);
        }
        f.hit(HIT_BACKDROP, 0, 0, [px0, 0.0, px1, data.panel_h]);

        let fmt_title = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.0, lead, mid, false, false)?;
        let fmt_card_title = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5, lead, mid, false, true)?;
        let fmt_label = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.5, lead, mid, false, true)?;
        let fmt_btn = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.0, ctr, mid, false, true)?;
        let fmt_note = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 9.5, lead, mid, true, false)?;
        let fmt_key = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, mid, false, true)?;
        let fmt_desc = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, trail, mid, false, true)?;

        // Header: title on the left, round close button (26 DIP) on the right.
        let hy = PAD;
        let close_x = f.x1 - HEADER_H;
        draw_text(
            f.dc,
            &f.brush,
            &fmt_title,
            "Pengaturan",
            rect_f(f.x0, hy, close_x - 8.0, hy + HEADER_H),
            rgba(t.ink, 1.0),
        );
        let close_hov = f.hovered() == Some((HIT_CLOSE, 0, 0));
        let close_bg = if close_hov {
            mix_hex(0xf3b9aa, t.surface_strong, f.hover_t)
        } else {
            t.surface_strong
        };
        let close_fg = if close_hov {
            mix_hex(t.on_card, t.ink, f.hover_t)
        } else {
            t.ink
        };
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(close_bg, 1.0));
            f.dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: close_x + 13.0, Y: hy + 13.0 },
                    radiusX: 13.0,
                    radiusY: 13.0,
                },
                &f.brush,
            );
            f.brush.SetColor(&rgba(close_fg, 1.0));
        }
        icons::draw(f.dc, &f.brush, Icon::Close, close_x + 6.5, hy + 6.5, 13.0);
        f.hit(HIT_CLOSE, 0, 0, [close_x, hy, close_x + HEADER_H, hy + HEADER_H]);
        f.tip("Tutup (Esc)");

        // Scrollable body area below the header.
        let body_top = hy + HEADER_H + BODY_GAP;
        let body_bottom = (data.panel_h - PAD).max(body_top);
        let (card1_h, card2_h) = card_heights();
        let times_h = times_height();
        let content_h = card1_h + 8.0 + times_h + 8.0 + card2_h;
        self.body_h = body_bottom - body_top;
        self.max_scroll = (content_h - self.body_h).max(0.0);
        if self.scroll.target() > self.max_scroll {
            self.scroll.to(self.max_scroll);
        }
        let raw_scroll = if data.animate {
            self.scroll.step(Instant::now())
        } else {
            let clamped = self.scroll.target().clamp(0.0, self.max_scroll);
            self.scroll.snap(clamped);
            clamped
        };
        let scroll = (raw_scroll * f.scale).round() / f.scale;

        let body_clip = [px0, body_top, px1, body_bottom];
        // SAFETY: f.dc is valid; balanced by PopAxisAlignedClip below.
        unsafe { f.dc.PushAxisAlignedClip(&rect_f(px0, body_top, px1, body_bottom), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };

        let cx0 = f.x0 + PAD;
        let cx1 = f.x1 - PAD;
        let inner_w = cx1 - cx0;

        // Card 1: segmented controls.
        let c1_y = body_top - scroll;
        let c1_rr = rrect(f.x0, c1_y, f.x1, c1_y + card1_h, CARD_R);
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&c1_rr, &f.brush);
        }

        let mut y = c1_y + PAD;
        let hov = f.hovered();
        for row in 0..ROWS {
            draw_text(
                f.dc,
                &f.brush,
                &fmt_label,
                row_title(row),
                rect_f(cx0, y, cx1, y + LABEL_H),
                rgba(t.ink, 1.0),
            );
            y += LABEL_H + 4.0;

            let opts = row_options(row);
            let active = current_col(row, data);
            let count = opts.len() as f32;
            let btn_w = (inner_w - SEG_GAP * (count - 1.0)) / count;
            for (col, label) in opts.iter().enumerate() {
                let bx0 = cx0 + col as f32 * (btn_w + SEG_GAP);
                let bx1 = bx0 + btn_w;
                let selected = col == active;
                let is_hov = hov == Some((HIT_OPT, row, col));
                let bg = if selected {
                    t.st_warn
                } else if is_hov {
                    mix_hex(t.surface_hover, t.surface_strong, f.hover_t)
                } else {
                    t.surface_strong
                };
                let fg = if selected { t.canvas } else { t.ink };
                let rr = rrect(bx0, y, bx1, y + SEG_H, SEG_R);
                // SAFETY: f.dc and f.brush are valid.
                unsafe {
                    f.brush.SetColor(&rgba(bg, 1.0));
                    f.dc.FillRoundedRectangle(&rr, &f.brush);
                    if self.focus == Some((row, col)) {
                        f.brush.SetColor(&rgba(t.ink, 1.0));
                        f.dc.DrawRoundedRectangle(&rr, &f.brush, 2.0, None);
                    }
                }
                draw_text(f.dc, &f.brush, &fmt_btn, label, rect_f(bx0, y, bx1, y + SEG_H), rgba(fg, 1.0));
                if let Some(hit_rect) = clip_rect([bx0, y, bx1, y + SEG_H], body_clip) {
                    f.hit(HIT_OPT, row, col, hit_rect);
                }
            }
            y += SEG_H;

            if row == 2 {
                y += 3.0;
                draw_text(
                    f.dc,
                    &f.brush,
                    &fmt_note,
                    "Ikut mati bila efek animasi Windows dimatikan.",
                    rect_f(cx0, y, cx1, y + NOTE_H),
                    rgba(t.muted, 1.0),
                );
                y += NOTE_H;
            }
            if row + 1 < ROWS {
                y += ROW_GAP;
            }
        }

        // Card 2: reminder times.
        let ct_y = c1_y + card1_h + 8.0;
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(f.x0, ct_y, f.x1, ct_y + times_h, CARD_R), &f.brush);
        }
        let mut ty = ct_y + PAD;
        draw_text(f.dc, &f.brush, &fmt_card_title, "Pengingat", rect_f(cx0, ty, cx1, ty + 18.0), rgba(t.ink, 1.0));
        draw_text(f.dc, &f.brush, &fmt_note, "Tugas berjam: juga 1 jam sebelumnya", rect_f(cx0, ty + 18.0, cx1, ty + 18.0 + NOTE_H), rgba(t.muted, 1.0));
        ty += TIME_HEAD_H;
        let mut times = data.settings.times;
        let plus_x = cx1 - TIME_ROW_H;
        let value_x = plus_x - TIME_VALUE_W;
        let minus_x = value_x - TIME_ROW_H;
        for (i, title) in TIME_ROWS.iter().enumerate() {
            let row = ROWS + i;
            let yb = ty + TIME_ROW_H;
            draw_text(f.dc, &f.brush, &fmt_label, title, rect_f(cx0, ty, minus_x - 6.0, yb), rgba(t.ink, 1.0));
            for (col, x, sign) in [(0, minus_x, "-"), (1, plus_x, "+")] {
                let is_hov = hov == Some((HIT_OPT, row, col));
                let bg = if is_hov { mix_hex(t.surface_hover, t.surface_strong, f.hover_t) } else { t.surface_strong };
                // SAFETY: f.dc and f.brush are valid.
                unsafe {
                    f.brush.SetColor(&rgba(bg, 1.0));
                    f.dc.FillRoundedRectangle(&rrect(x, ty, x + TIME_ROW_H, yb, SEG_R), &f.brush);
                }
                draw_text(f.dc, &f.brush, &fmt_btn, sign, rect_f(x, ty, x + TIME_ROW_H, yb), rgba(t.ink, 1.0));
                if let Some(hit_rect) = clip_rect([x, ty, x + TIME_ROW_H, yb], body_clip) {
                    f.hit(HIT_OPT, row, col, hit_rect);
                }
            }
            let minutes = time_field(&mut times, i).map_or(0, |m| *m);
            let value = format!("{:02}.{:02}", minutes / 60, minutes % 60);
            draw_text(f.dc, &f.brush, &fmt_btn, &value, rect_f(value_x, ty, plus_x, yb), rgba(t.ink, 1.0));
            if self.focus.is_some_and(|(r, _)| r == row) {
                // SAFETY: f.dc and f.brush are valid.
                unsafe {
                    f.brush.SetColor(&rgba(t.ink, 1.0));
                    f.dc.DrawRoundedRectangle(&rrect(minus_x - 2.0, ty - 1.0, cx1 + 2.0, yb + 1.0, SEG_R), &f.brush, 2.0, None);
                }
            }
            ty = yb + TIME_ROW_GAP;
        }

        // Card 3: shortcut and quick-add legend.
        let c2_y = ct_y + times_h + 8.0;
        let c2_rr = rrect(f.x0, c2_y, f.x1, c2_y + card2_h, CARD_R);
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&c2_rr, &f.brush);
        }
        let mut sy = c2_y + PAD;
        draw_text(
            f.dc,
            &f.brush,
            &fmt_card_title,
            "Pintasan dan ketik cepat",
            rect_f(cx0, sy, cx1, sy + 18.0),
            rgba(t.ink, 1.0),
        );
        sy += 24.0;
        let key_w = (inner_w * 0.50).floor();
        for (k, desc) in SHORTCUTS {
            draw_text(
                f.dc,
                &f.brush,
                &fmt_key,
                k,
                rect_f(cx0, sy, cx0 + key_w, sy + SHORTCUT_ROW_H),
                rgba(t.muted, 1.0),
            );
            draw_text(
                f.dc,
                &f.brush,
                &fmt_desc,
                desc,
                rect_f(cx0 + key_w + 6.0, sy, cx1, sy + SHORTCUT_ROW_H),
                rgba(t.ink, 1.0),
            );
            sy += SHORTCUT_ROW_H;
        }

        // SAFETY: matches PushAxisAlignedClip above.
        unsafe { f.dc.PopAxisAlignedClip() };
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        if !self.open {
            return None;
        }
        match hit.kind {
            HIT_CLOSE => {
                self.dismiss();
                None
            }
            HIT_OPT => action_for(hit.a, hit.b, data),
            _ => None,
        }
    }

    fn context(&mut self, _hit: Hit, _data: &Shared) -> Option<Action> {
        None
    }

    fn key(&mut self, key: Key, data: &Shared) -> Option<Option<Action>> {
        if !self.open {
            return None;
        }
        match key {
            Key::Escape => {
                self.dismiss();
                Some(None)
            }
            Key::Up => {
                let row = self.focus.map_or(0, |(r, _)| (r + NAV_ROWS - 1) % NAV_ROWS);
                let col = if row < ROWS { current_col(row, data) } else { 0 };
                self.focus = Some((row, col));
                self.ensure_row_visible(row);
                Some(None)
            }
            Key::Down => {
                let row = self.focus.map_or(0, |(r, _)| (r + 1) % NAV_ROWS);
                let col = if row < ROWS { current_col(row, data) } else { 0 };
                self.focus = Some((row, col));
                self.ensure_row_visible(row);
                Some(None)
            }
            Key::Left => {
                let (row, col) = self.focus.unwrap_or_else(|| (0, current_col(0, data)));
                if row >= ROWS {
                    return Some(action_for(row, 0, data));
                }
                let n = row_options(row).len();
                let next = (col + n - 1) % n;
                self.focus = Some((row, next));
                Some(action_for(row, next, data))
            }
            Key::Right => {
                let (row, col) = self.focus.unwrap_or_else(|| (0, current_col(0, data)));
                if row >= ROWS {
                    return Some(action_for(row, 1, data));
                }
                let n = row_options(row).len();
                let next = (col + 1) % n;
                self.focus = Some((row, next));
                Some(action_for(row, next, data))
            }
            Key::Enter | Key::Space => {
                if let Some((row, col)) = self.focus {
                    // a time has nothing to confirm: Left and Right change it
                    Some(if row < ROWS { action_for(row, col, data) } else { None })
                } else {
                    self.focus = Some((0, current_col(0, data)));
                    Some(None)
                }
            }
            Key::Delete | Key::Menu | Key::Star => Some(None),
        }
    }

    fn wheel(&mut self, _y: f32, notches: f32, horizontal: bool) -> Option<bool> {
        if !self.open {
            return None;
        }
        if horizontal || self.max_scroll <= 0.0 {
            return Some(false);
        }
        let delta = -notches * 100.0;
        let prev = self.scroll.target();
        let next = (prev + delta).clamp(0.0, self.max_scroll);
        if (next - prev).abs() <= 0.01 {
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
    fn reminder_time_steps_stay_within_the_day() {
        assert_eq!(step_time(9 * 60, true), 9 * 60 + 30);
        assert_eq!(step_time(9 * 60, false), 8 * 60 + 30);
        assert_eq!(step_time(12 * 60 + 15, false), 12 * 60);
        assert_eq!(step_time(30, false), 30);
        assert_eq!(step_time(0, false), 30);
        assert_eq!(step_time(23 * 60 + 30, true), 23 * 60 + 30);
    }
}
