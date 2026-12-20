//! Bottom quick-add bar: input preview on top; mode toggle, date and project pills below, where
//! the editor (which grows upward) never covers them.

use crate::parse;

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::data::Shared;
use crate::features::{Action, EditRequest, EditTarget, Face, Feature, Frame, Hit, NewTask};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect, CARD_R, GAP};

const BAR_H: f32 = 64.0;
const INPUT_H: f32 = 28.0;
const BAR_PAD: f32 = 6.0;
const BTN_SZ: f32 = 22.0;
const PILL_H: f32 = 22.0;
const PILL_PAD_X: f32 = 7.0;
const MAX_PROJECT_PILL_W: f32 = 84.0;
const MAX_TAG_PILL_W: f32 = 96.0;
const MAX_DATE_PILL_W: f32 = 96.0;
const MAX_STAR_PILL_W: f32 = 64.0;
const STAR_ICON_SZ: f32 = 10.0;
const DEFAULT_FILL: u32 = 0xd9e3ac;
const NOTE_FILL: u32 = 0xf4d18c;
const TODO_FILL: u32 = 0xd9e3ac;
const MAX_TITLE_LEN: usize = 1024;
const MAX_NOTES_LEN: usize = 8192;

const HIT_MODE: u8 = 1;
const HIT_INPUT: u8 = 2;
const HIT_DATE: u8 = 3;
const HIT_PROJECT: u8 = 4;
const HIT_TAG_PROJECT: u8 = 5;
const HIT_STAR: u8 = 6;

#[derive(Default)]
pub struct QuickAdd {
    draft: String,
    note_mode: bool,
    target_id: Option<String>,
    dismissed_date: Option<String>,
    dismissed_project: Option<String>,
    dismissed_star: bool,
    text_rect: [f32; 4],
}

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

fn clamp_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn date_key(tok: &parse::ParsedTodoDateToken) -> String {
    format!("{}|{}", tok.raw_token.to_lowercase(), tok.due_date)
}

fn alloc_pill_widths(desired: &[f32], max_total: f32, gap: f32) -> Vec<f32> {
    if desired.is_empty() {
        return Vec::new();
    }
    let gaps = gap * desired.len().saturating_sub(1) as f32;
    let avail = (max_total - gaps).max(0.0);
    let sum: f32 = desired.iter().sum();
    if sum <= avail || sum <= 0.0 {
        return desired.to_vec();
    }
    let scale = avail / sum;
    desired.iter().map(|&w| (w * scale).floor()).collect()
}

struct Chip {
    hit: u8,
    label: String,
    fill: u32,
    icon: Option<Icon>,
    max_w: f32,
}

#[allow(clippy::too_many_arguments)]
fn draw_pill(
    f: &mut Frame,
    fmt: &IDWriteTextFormat,
    chip: &Chip,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
) {
    let t = f.theme;
    let alpha = if f.hovered() == Some((chip.hit, 0, 0)) { 0.86 } else { 1.0 };
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(chip.fill, alpha));
        f.dc.FillRoundedRectangle(&rrect(x0, y0, x1, y1, PILL_H * 0.5), &f.brush);
    }
    let mut tx0 = x0 + PILL_PAD_X * 0.5;
    let tx1 = x1 - PILL_PAD_X * 0.5;
    if let Some(ic) = chip.icon {
        let ix = x0 + PILL_PAD_X * 0.8;
        if ix + STAR_ICON_SZ <= tx1 {
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe { f.brush.SetColor(&rgba(t.on_card, 1.0)) };
            icons::draw(f.dc, &f.brush, ic, ix, y0 + (PILL_H - STAR_ICON_SZ) * 0.5, STAR_ICON_SZ);
            tx0 = ix + STAR_ICON_SZ + 3.0;
        }
    }
    if tx1 > tx0 {
        draw_text(
            f.dc,
            &f.brush,
            fmt,
            &chip.label,
            rect_f(tx0, y0, tx1, y1),
            rgba(t.on_card, 1.0),
        );
    }
    f.hit(chip.hit, 0, 0, [x0, y0, x1, y1]);
}

impl QuickAdd {
    fn is_global(data: &Shared) -> bool {
        data.active == "all" || data.active == "completed"
    }

    fn first_line(&self) -> &str {
        self.draft.split('\n').next().unwrap_or("")
    }

    fn project_titles(data: &Shared) -> Vec<&str> {
        data.cache.projects.iter().map(|p| p.title.as_str()).collect()
    }

    fn project_key(data: &Shared, idx: usize) -> String {
        data.cache.projects[idx].id.clone()
    }

    fn target_project_index(&self, data: &Shared) -> Option<usize> {
        let projects = &data.cache.projects;
        if projects.is_empty() {
            return None;
        }
        if !Self::is_global(data) {
            return projects.iter().position(|p| p.id == data.active);
        }
        if let Some(id) = self.target_id.as_deref() {
            if let Some(i) = projects.iter().position(|p| p.id == id) {
                return Some(i);
            }
        }
        if let Some(id) = data.cache.last_used_project_id.as_deref() {
            if let Some(i) = projects.iter().position(|p| p.id == id) {
                return Some(i);
            }
        }
        Some(0)
    }

    fn project_color(data: &Shared, project_id: &str) -> u32 {
        data.tabs.iter().find(|t| t.id == project_id).map_or(DEFAULT_FILL, |t| t.color)
    }

    fn parse_raw(&self, data: &Shared) -> parse::Tokens {
        let titles = Self::project_titles(data);
        parse::parse_line(self.first_line(), &titles, &data.today, !self.note_mode, parse::Dismiss::default())
    }

    fn parse_active(&self, data: &Shared) -> parse::Tokens {
        let titles = Self::project_titles(data);
        let line = self.first_line();
        let raw = parse::parse_line(line, &titles, &data.today, !self.note_mode, parse::Dismiss::default());
        let dismiss = parse::Dismiss {
            project: raw
                .project
                .is_some_and(|i| self.dismissed_project.as_deref() == Some(data.cache.projects[i].id.as_str())),
            date: raw
                .date
                .as_ref()
                .is_some_and(|tok| self.dismissed_date.as_deref() == Some(date_key(tok).as_str())),
            star: raw.starred && self.dismissed_star,
        };
        if !dismiss.project && !dismiss.date && !dismiss.star {
            return raw;
        }
        parse::parse_line(line, &titles, &data.today, !self.note_mode, dismiss)
    }

    fn sync_dismissals(&mut self, data: &Shared) {
        let raw = self.parse_raw(data);
        let cur_date = raw.date.as_ref().map(date_key);
        if self.dismissed_date.is_some() && self.dismissed_date != cur_date {
            self.dismissed_date = None;
        }
        let cur_project = raw.project.map(|i| Self::project_key(data, i));
        if self.dismissed_project.is_some() && self.dismissed_project != cur_project {
            self.dismissed_project = None;
        }
        if self.dismissed_star && !raw.starred {
            self.dismissed_star = false;
        }
    }

    fn clear_draft(&mut self) {
        self.draft.clear();
        self.dismissed_date = None;
        self.dismissed_project = None;
        self.dismissed_star = false;
    }
}

impl Feature for QuickAdd {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let t = f.theme;
        let top = f.bottom - BAR_H;
        let bot = f.bottom;
        let (x0, x1) = (f.x0, f.x1);
        let hov = f.hovered();

        let target_idx = self.target_project_index(data);
        let target_project = target_idx.map(|i| &data.cache.projects[i]);
        let target_color = target_project.map_or(DEFAULT_FILL, |p| Self::project_color(data, &p.id));
        let show_project_pill = Self::is_global(data) && target_project.is_some();

        // Reserve bottom row before cards draw.
        f.bottom = top - GAP;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, top, x1, bot, CARD_R), &f.brush);
        }

        let cy = bot - BAR_PAD - BTN_SZ * 0.5;
        let left = x0 + BAR_PAD;
        let mut right = x1 - BAR_PAD;

        // Mode toggle button (Note / To-Do).
        let bx0 = left;
        let by0 = cy - BTN_SZ * 0.5;
        let mode_fill = if self.note_mode { NOTE_FILL } else { TODO_FILL };
        let mode_alpha = if hov == Some((HIT_MODE, 0, 0)) { 0.88 } else { 1.0 };
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(mode_fill, mode_alpha));
            f.dc.FillRoundedRectangle(&rrect(bx0, by0, bx0 + BTN_SZ, by0 + BTN_SZ, BTN_SZ * 0.5), &f.brush);
            f.brush.SetColor(&rgba(t.on_card, 1.0));
        }
        let icon = if self.note_mode { Icon::Note } else { Icon::Check };
        icons::draw(f.dc, &f.brush, icon, bx0 + (BTN_SZ - 13.0) * 0.5, by0 + (BTN_SZ - 13.0) * 0.5, 13.0);
        f.hit(HIT_MODE, 0, 0, [bx0, by0, bx0 + BTN_SZ, by0 + BTN_SZ]);

        let pill_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            9.5,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;

        let active = self.parse_active(data);
        let mut chips: Vec<Chip> = Vec::new();
        // Drawn right-to-left: target project pill (hidden when #tag overrides), #tag, date, star.
        if show_project_pill && active.project.is_none() {
            if let Some(proj) = target_project {
                chips.push(Chip {
                    hit: HIT_PROJECT,
                    label: proj.title.clone(),
                    fill: target_color,
                    icon: None,
                    max_w: MAX_PROJECT_PILL_W,
                });
            }
        }
        if let Some(idx) = active.project {
            let proj = &data.cache.projects[idx];
            chips.push(Chip {
                hit: HIT_TAG_PROJECT,
                label: format!("#{}", proj.title),
                fill: Self::project_color(data, &proj.id),
                icon: None,
                max_w: MAX_TAG_PILL_W,
            });
        }
        if let Some(tok) = active.date {
            chips.push(Chip {
                hit: HIT_DATE,
                label: tok.label,
                fill: TODO_FILL,
                icon: None,
                max_w: MAX_DATE_PILL_W,
            });
        }
        if active.starred {
            chips.push(Chip {
                hit: HIT_STAR,
                label: "Fokus".to_owned(),
                fill: NOTE_FILL,
                icon: Some(Icon::Star),
                max_w: MAX_STAR_PILL_W,
            });
        }

        if !chips.is_empty() {
            let min_left = bx0 + BTN_SZ + GAP;
            let mut desired = Vec::with_capacity(chips.len());
            for chip in &chips {
                let (_, tw, _) = measure_text(f.dw, &pill_fmt, &chip.label, 200.0)?;
                let icon_w = if chip.icon.is_some() { STAR_ICON_SZ + 3.0 } else { 0.0 };
                desired.push((tw + icon_w + PILL_PAD_X * 2.0).min(chip.max_w));
            }
            let widths = alloc_pill_widths(&desired, (right - min_left).max(0.0), GAP);
            let py0 = cy - PILL_H * 0.5;
            for (chip, pw) in chips.iter().zip(widths) {
                if pw <= 0.0 {
                    continue;
                }
                let px0 = right - pw;
                draw_pill(f, &pill_fmt, chip, px0, right, py0, py0 + PILL_H);
                right = px0 - GAP;
            }
        }

        // Input box uses target project color so the dark editor text (`t.on_card`) stays legible.
        let in_x0 = x0 + BAR_PAD;
        let in_x1 = x1 - BAR_PAD;
        let in_y0 = top + BAR_PAD;
        let in_y1 = in_y0 + INPUT_H;
        let in_rr = rrect(in_x0, in_y0, in_x1, in_y1, 8.0);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(target_color, 1.0));
            f.dc.FillRoundedRectangle(&in_rr, &f.brush);
            if hov == Some((HIT_INPUT, 0, 0)) {
                f.brush.SetColor(&rgba(t.on_card, 0.28));
                f.dc.DrawRoundedRectangle(&in_rr, &f.brush, 1.0, None);
            }
        }

        let input_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_NORMAL,
            11.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;

        let extra_lines = self.draft.split('\n').count().saturating_sub(1);
        let mut text_x1 = in_x1 - 8.0;
        if extra_lines > 0 {
            let badge = format!("+{extra_lines} baris");
            let (_, bw, _) = measure_text(f.dw, &pill_fmt, &badge, 80.0)?;
            let bx = text_x1 - bw;
            draw_text(
                f.dc,
                &f.brush,
                &pill_fmt,
                &badge,
                rect_f(bx, in_y0, text_x1, in_y1),
                rgba(t.on_card, 0.7),
            );
            text_x1 = bx - 6.0;
        }

        let text_x0 = in_x0 + 8.0;
        // one text line, centred: the editor draws from the top of this rect
        self.text_rect = [text_x0, in_y0 + 6.0, text_x1.max(text_x0 + 8.0), in_y1 - 6.0];
        let first_line = self.draft.split('\n').next().unwrap_or("");
        let (display_text, alpha) = if first_line.is_empty() && extra_lines == 0 {
            (if self.note_mode { "Tambah catatan…" } else { "Tambah tugas…" }, 0.55)
        } else {
            (first_line, 1.0)
        };
        draw_text(
            f.dc,
            &f.brush,
            &input_fmt,
            display_text,
            rect_f(self.text_rect[0], in_y0, self.text_rect[2], in_y1),
            rgba(t.on_card, alpha),
        );
        f.hit(HIT_INPUT, 0, 0, [in_x0, in_y0, in_x1, in_y1]);
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_MODE => {
                self.note_mode = !self.note_mode;
                self.sync_dismissals(data);
                None
            }
            HIT_DATE => {
                if let Some(tok) = self.parse_raw(data).date.as_ref() {
                    self.dismissed_date = Some(date_key(tok));
                }
                None
            }
            HIT_TAG_PROJECT => {
                if let Some(idx) = self.parse_raw(data).project {
                    self.dismissed_project = Some(Self::project_key(data, idx));
                }
                None
            }
            HIT_STAR => {
                if self.parse_raw(data).starred {
                    self.dismissed_star = true;
                }
                None
            }
            HIT_PROJECT => {
                let projects = &data.cache.projects;
                if !projects.is_empty() {
                    let cur = self.target_project_index(data).unwrap_or(0);
                    let next = (cur + 1) % projects.len();
                    self.target_id = Some(projects[next].id.clone());
                }
                None
            }
            HIT_INPUT => {
                let color = self
                    .target_project_index(data)
                    .map_or(DEFAULT_FILL, |i| Self::project_color(data, &data.cache.projects[i].id));
                Some(Action::Edit(EditRequest {
                    target: EditTarget::Draft,
                    text: self.draft.clone(),
                    rect: self.text_rect,
                    color,
                    display: false,
                    size: 11.0,
                }))
            }
            _ => None,
        }
    }

    fn draft(&mut self, text: &str, submit: bool, data: &Shared) -> Option<Action> {
        let normalized = normalize_newlines(text);
        self.draft = normalized.clone();
        self.sync_dismissals(data);

        if !submit {
            return None;
        }

        let active = self.parse_active(data);
        let target_idx = active.project.or_else(|| self.target_project_index(data))?;
        let project_id = data.cache.projects[target_idx].id.clone();
        let cleaned = match normalized.split_once('\n') {
            Some((_, rest)) => format!("{}\n{rest}", active.title),
            None => active.title.clone(),
        };
        let starred = active.starred;

        if self.note_mode {
            let parsed = parse::parse_note_quick_add(&cleaned);
            let title = clamp_chars(&parsed.title, MAX_TITLE_LEN);
            if title.is_empty() {
                return None;
            }
            let notes_s = clamp_chars(&parsed.notes, MAX_NOTES_LEN);
            let notes = (!notes_s.is_empty()).then_some(notes_s);
            self.clear_draft();
            Some(Action::Add(NewTask {
                project_id,
                title,
                notes,
                due: None,
                subtasks: parsed.subtasks,
                raw: normalized,
                starred,
            }))
        } else {
            let parsed = parse::parse_todo_quick_add(&cleaned);
            let title = clamp_chars(&parsed.title, MAX_TITLE_LEN);
            if title.is_empty() {
                return None;
            }
            let due = active
                .date
                .map(|tok| tok.due_date)
                .or_else(|| (!data.today.is_empty()).then(|| data.today.clone()));
            self.clear_draft();
            Some(Action::Add(NewTask {
                project_id,
                title,
                notes: None,
                due,
                subtasks: parsed.subtasks,
                raw: normalized,
                starred,
            }))
        }
    }

    fn draft_rejected(&mut self, raw: &str) {
        if self.draft.is_empty() {
            self.draft = raw.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_widths_fit_within_budget() {
        assert_eq!(alloc_pill_widths(&[80.0, 90.0], 200.0, 6.0), vec![80.0, 90.0]);
        let shrunk = alloc_pill_widths(&[80.0, 90.0, 60.0], 150.0, 6.0);
        let total = shrunk.iter().sum::<f32>() + 12.0;
        assert!(total <= 150.0);
        assert_eq!(shrunk, vec![48.0, 54.0, 36.0]);
        assert!(alloc_pill_widths(&[], 100.0, 6.0).is_empty());
    }
}
