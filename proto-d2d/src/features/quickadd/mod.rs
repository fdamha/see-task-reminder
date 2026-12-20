//! Bottom quick-add bar: input preview on top; mode toggle, date and project pills below, where
//! the editor (which grows upward) never covers them.

mod parse;

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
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
const DEFAULT_FILL: u32 = 0xd9e3ac;
const NOTE_FILL: u32 = 0xf4d18c;
const TODO_FILL: u32 = 0xd9e3ac;
const MAX_TITLE_LEN: usize = 1024;
const MAX_NOTES_LEN: usize = 8192;

const HIT_MODE: u8 = 1;
const HIT_INPUT: u8 = 2;
const HIT_DATE: u8 = 3;
const HIT_PROJECT: u8 = 4;

#[derive(Default)]
pub struct QuickAdd {
    draft: String,
    note_mode: bool,
    target_id: Option<String>,
    dismissed_date: Option<String>,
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

impl QuickAdd {
    fn is_global(data: &Shared) -> bool {
        data.active == "all" || data.active == "completed"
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

    fn active_date_token(&self, data: &Shared) -> Option<parse::ParsedTodoDateToken> {
        if self.note_mode {
            return None;
        }
        let first_line = self.draft.split('\n').next().unwrap_or("");
        let tok = parse::parse_todo_date_token(first_line, &data.today)?;
        let key = date_key(&tok);
        (self.dismissed_date.as_deref() != Some(key.as_str())).then_some(tok)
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

        // Project pill (only on "all" or "completed").
        if show_project_pill {
            if let Some(proj) = target_project {
                let (_, tw, _) = measure_text(f.dw, &pill_fmt, &proj.title, 200.0)?;
                let pw = (tw + PILL_PAD_X * 2.0).min(MAX_PROJECT_PILL_W);
                let px0 = right - pw;
                let py0 = cy - PILL_H * 0.5;
                let alpha = if hov == Some((HIT_PROJECT, 0, 0)) { 0.88 } else { 1.0 };
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&rgba(target_color, alpha));
                    f.dc.FillRoundedRectangle(&rrect(px0, py0, right, py0 + PILL_H, PILL_H * 0.5), &f.brush);
                }
                draw_text(
                    f.dc,
                    &f.brush,
                    &pill_fmt,
                    &proj.title,
                    rect_f(px0 + PILL_PAD_X * 0.5, py0, right - PILL_PAD_X * 0.5, py0 + PILL_H),
                    rgba(t.on_card, 1.0),
                );
                f.hit(HIT_PROJECT, 0, 0, [px0, py0, right, py0 + PILL_H]);
                right = px0 - GAP;
            }
        }

        // Date token pill (To-Do mode only).
        if let Some(tok) = self.active_date_token(data) {
            let (_, tw, _) = measure_text(f.dw, &pill_fmt, &tok.label, 140.0)?;
            let pw = (tw + PILL_PAD_X * 2.0).min(96.0);
            let px0 = right - pw;
            let py0 = cy - PILL_H * 0.5;
            let alpha = if hov == Some((HIT_DATE, 0, 0)) { 0.85 } else { 1.0 };
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(TODO_FILL, alpha));
                f.dc.FillRoundedRectangle(&rrect(px0, py0, right, py0 + PILL_H, PILL_H * 0.5), &f.brush);
            }
            draw_text(
                f.dc,
                &f.brush,
                &pill_fmt,
                &tok.label,
                rect_f(px0 + PILL_PAD_X * 0.5, py0, right - PILL_PAD_X * 0.5, py0 + PILL_H),
                rgba(t.on_card, 1.0),
            );
            f.hit(HIT_DATE, 0, 0, [px0, py0, right, py0 + PILL_H]);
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
                None
            }
            HIT_DATE => {
                let first_line = self.draft.split('\n').next().unwrap_or("");
                if let Some(tok) = parse::parse_todo_date_token(first_line, &data.today) {
                    self.dismissed_date = Some(date_key(&tok));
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

        // Clear dismissal if the token changed or disappeared.
        let cur_key = self
            .draft
            .split('\n')
            .next()
            .and_then(|l| parse::parse_todo_date_token(l, &data.today))
            .map(|tok| date_key(&tok));
        if self.dismissed_date.is_some() && self.dismissed_date != cur_key {
            self.dismissed_date = None;
        }

        if !submit {
            return None;
        }

        let target_idx = self.target_project_index(data)?;
        let project_id = data.cache.projects[target_idx].id.clone();

        if self.note_mode {
            let parsed = parse::parse_note_quick_add(&normalized);
            let title = clamp_chars(&parsed.title, MAX_TITLE_LEN);
            if title.is_empty() {
                return None;
            }
            let notes_s = clamp_chars(&parsed.notes, MAX_NOTES_LEN);
            let notes = (!notes_s.is_empty()).then_some(notes_s);
            self.draft.clear();
            self.dismissed_date = None;
            Some(Action::Add(NewTask {
                project_id,
                title,
                notes,
                due: None,
                subtasks: parsed.subtasks,
                raw: normalized,
            }))
        } else {
            let active_tok = self.active_date_token(data);
            let cleaned = match (&active_tok, normalized.split_once('\n')) {
                (Some(tok), Some((_, rest))) => format!("{}\n{rest}", tok.clean_title),
                (Some(tok), None) => tok.clean_title.clone(),
                (None, _) => normalized.clone(),
            };
            let parsed = parse::parse_todo_quick_add(&cleaned);
            let title = clamp_chars(&parsed.title, MAX_TITLE_LEN);
            if title.is_empty() {
                return None;
            }
            let due = active_tok
                .map(|tok| tok.due_date)
                .or_else(|| (!data.today.is_empty()).then(|| data.today.clone()));
            self.draft.clear();
            self.dismissed_date = None;
            Some(Action::Add(NewTask {
                project_id,
                title,
                notes: None,
                due,
                subtasks: parsed.subtasks,
                raw: normalized,
            }))
        }
    }

    fn draft_rejected(&mut self, raw: &str) {
        if self.draft.is_empty() {
            self.draft = raw.to_owned();
        }
    }
}
