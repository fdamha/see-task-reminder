//! Bottom quick-add bar, one row: mode toggle, input preview and pills inside one box. The editor
//! (which grows upward) only spans the text area between them.

use std::collections::VecDeque;

use crate::parse;

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::data::Shared;
use crate::features::{Action, EditRequest, EditTarget, Face, Feature, Frame, Hit, Key, NewTask};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect, CARD_R, GAP};

const BAR_H: f32 = 40.0;
const INPUT_H: f32 = 28.0;
const BAR_PAD: f32 = 6.0;
const BTN_SZ: f32 = 22.0;
const PILL_H: f32 = 22.0;
const PILL_PAD_X: f32 = 7.0;
/// Gap between the input box edge and the button or pills inside it.
const INSET: f32 = 3.0;
/// Width the editor always leaves free for pills: they can appear while typing.
const PILL_AREA: f32 = 150.0;
/// Placeholder and line badge; 0.75 gives at least 5.3:1 on every project color.
const HINT_ALPHA: f32 = 0.75;
const MAX_PROJECT_PILL_W: f32 = 84.0;
const MAX_TAG_PILL_W: f32 = 96.0;
const MAX_DATE_PILL_W: f32 = 96.0;
/// Date and time in one pill, e.g. "Hari ini · 14.00".
const MAX_WHEN_PILL_W: f32 = 108.0;
const MAX_STAR_PILL_W: f32 = 64.0;
const STAR_ICON_SZ: f32 = 10.0;
const MAX_FILE_PILL_W: f32 = 220.0;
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
const HIT_SUGGEST: u8 = 7;
const HIT_CLIP: u8 = 8;
const ROW_H: f32 = 22.0;
/// shortcut: no scrolling in the category list; typing more narrows it.
const MAX_SUGGEST: usize = 6;

#[derive(Default)]
pub struct QuickAdd {
    draft: String,
    note_mode: bool,
    target_id: Option<String>,
    dismissed_date: Option<String>,
    dismissed_time: Option<String>,
    dismissed_project: Option<String>,
    dismissed_star: bool,
    /// Category chosen from the list: the typed "#..." word and the project id.
    /// The editor keeps its text, so the word is removed when the line is parsed.
    picked: Option<(String, String)>,
    text_rect: [f32; 4],
    /// The editor is open, so the placeholder must stay under it.
    editing: bool,
    /// Highlighted row of the category list.
    selected: usize,
    /// Esc closed the list; it stays closed until the text changes.
    list_closed: bool,
    /// Rejected drafts waiting for an empty box.
    rejected: VecDeque<String>,
    /// (id, name) of the file the next task is attached to, taken when the clip was turned on.
    file: Option<(String, String)>,
    /// The line last sent with a file, in case it comes back.
    sent: Option<(String, (String, String))>,
    /// `data.drafting` at the last draw: the clip turns off when the editor closes.
    was_drafting: bool,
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

fn time_key(tok: &parse::ParsedTime) -> String {
    tok.raw_token.to_lowercase()
}

/// The "#..." word the one-line draft ends with.
fn hash_token(draft: &str) -> Option<&str> {
    if draft.contains('\n') {
        return None;
    }
    let word = draft.split(char::is_whitespace).next_back()?;
    word.strip_prefix('#').filter(|q| !q.contains('#')).map(|_| word)
}

/// `line` without the last word equal to `token`; `None` when there is none.
fn strip_word(line: &str, token: &str) -> Option<String> {
    let mut words: Vec<&str> = line.split_whitespace().collect();
    let at = words.iter().rposition(|w| *w == token)?;
    words.remove(at);
    Some(words.join(" "))
}

fn title_matches(title: &str, query: &str) -> bool {
    let lower = title.to_lowercase();
    let query = query.to_lowercase();
    let compact: String = lower.split_whitespace().collect();
    lower.contains(&query) || compact.contains(&query)
}

/// Next highlighted row, wrapping around.
fn step(selected: usize, len: usize, down: bool) -> usize {
    (selected + if down { 1 } else { len - 1 }) % len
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

/// Widths within `PILL_AREA`; the pills marked in `keep` are not shrunk.
fn fit_pills(desired: &[f32], keep: &[bool]) -> Vec<f32> {
    let pills = || desired.iter().copied().zip(keep.iter().copied());
    let rest: Vec<f32> = pills().filter(|p| !p.1).map(|p| p.0).collect();
    let kept: f32 = pills().filter(|p| p.1).map(|p| p.0 + GAP).sum();
    let mut shrunk = alloc_pill_widths(&rest, PILL_AREA - kept, GAP).into_iter();
    pills().map(|(w, keep)| if keep { w } else { shrunk.next().unwrap_or(0.0) }).collect()
}

/// White wash that sets a control apart from an input box of any color.
fn wash_alpha(f: &Frame, hit: u8) -> f32 {
    if f.hovered() == Some((hit, 0, 0)) {
        0.55 + 0.2 * f.hover_t
    } else {
        0.55
    }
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
    let wash = wash_alpha(f, chip.hit);
    let rr = rrect(x0, y0, x1, y1, PILL_H * 0.5);
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(chip.fill, 1.0));
        f.dc.FillRoundedRectangle(&rr, &f.brush);
        f.brush.SetColor(&rgba(0xffffff, wash));
        f.dc.FillRoundedRectangle(&rr, &f.brush);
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
    f.tip(match chip.hit {
        HIT_PROJECT => "Klik: ganti kategori",
        HIT_CLIP => "Klik: lepas dari file",
        _ => "Klik: batalkan token",
    });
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

    /// The first line as parsed, and the project chosen from the list if its word is still there.
    fn line_and_pick(&self, data: &Shared) -> (String, Option<usize>) {
        let line = self.first_line();
        if let Some((token, id)) = &self.picked {
            if let Some(i) = data.cache.projects.iter().position(|p| &p.id == id) {
                if let Some(stripped) = strip_word(line, token) {
                    return (stripped, Some(i));
                }
            }
        }
        (line.to_owned(), None)
    }

    fn parse_raw(&self, data: &Shared) -> parse::Tokens {
        let titles = Self::project_titles(data);
        let (line, pick) = self.line_and_pick(data);
        let mut tokens = parse::parse_line(&line, &titles, &data.today, !self.note_mode, parse::Dismiss::default());
        tokens.project = pick.or(tokens.project);
        tokens
    }

    fn parse_active(&self, data: &Shared) -> parse::Tokens {
        let titles = Self::project_titles(data);
        let (line, pick) = self.line_and_pick(data);
        let raw = parse::parse_line(&line, &titles, &data.today, !self.note_mode, parse::Dismiss::default());
        let dismiss = parse::Dismiss {
            project: raw
                .project
                .is_some_and(|i| self.dismissed_project.as_deref() == Some(data.cache.projects[i].id.as_str())),
            date: raw
                .date
                .as_ref()
                .is_some_and(|tok| self.dismissed_date.as_deref() == Some(date_key(tok).as_str())),
            time: raw
                .time
                .as_ref()
                .is_some_and(|tok| self.dismissed_time.as_deref() == Some(time_key(tok).as_str())),
            star: raw.starred && self.dismissed_star,
        };
        let mut tokens = if !dismiss.project && !dismiss.date && !dismiss.time && !dismiss.star {
            raw
        } else {
            parse::parse_line(&line, &titles, &data.today, !self.note_mode, dismiss)
        };
        tokens.project = pick.or(tokens.project);
        tokens
    }

    fn sync_dismissals(&mut self, data: &Shared) {
        if self.picked.as_ref().is_some_and(|(token, _)| strip_word(self.first_line(), token).is_none()) {
            self.picked = None;
        }
        let raw = self.parse_raw(data);
        let cur_date = raw.date.as_ref().map(date_key);
        if self.dismissed_date.is_some() && self.dismissed_date != cur_date {
            self.dismissed_date = None;
        }
        let cur_time = raw.time.as_ref().map(time_key);
        if self.dismissed_time.is_some() && self.dismissed_time != cur_time {
            self.dismissed_time = None;
        }
        let cur_project = raw.project.map(|i| Self::project_key(data, i));
        if self.dismissed_project.is_some() && self.dismissed_project != cur_project {
            self.dismissed_project = None;
        }
        if self.dismissed_star && !raw.starred {
            self.dismissed_star = false;
        }
    }

    /// The file's id for the line being sent; it is kept until the write is known to have worked.
    fn send_file(&mut self, raw: &str) -> Option<String> {
        self.sent = self.file.take().map(|f| (raw.to_owned(), f));
        self.sent.as_ref().map(|s| s.1 .0.clone())
    }

    fn clear_draft(&mut self) {
        self.draft.clear();
        self.dismissed_date = None;
        self.dismissed_time = None;
        self.dismissed_project = None;
        self.dismissed_star = false;
        self.picked = None;
    }

    /// Project indexes to offer while the draft ends with "#...".
    fn suggestions(&self, data: &Shared) -> Vec<usize> {
        let Some(token) = hash_token(&self.draft).filter(|_| self.editing && !self.list_closed) else {
            return Vec::new();
        };
        if self.picked.as_ref().is_some_and(|(picked, _)| picked == token) {
            return Vec::new();
        }
        let query = &token[1..];
        let projects = data.cache.projects.iter().enumerate();
        projects.filter(|(_, p)| title_matches(&p.title, query)).map(|(i, _)| i).take(MAX_SUGGEST).collect()
    }

    fn edit_request(&mut self, data: &Shared) -> Action {
        self.editing = true;
        self.list_closed = false;
        let color = self
            .target_project_index(data)
            .map_or(DEFAULT_FILL, |i| Self::project_color(data, &data.cache.projects[i].id));
        Action::Edit(EditRequest {
            target: EditTarget::Draft,
            text: self.draft.clone(),
            rect: self.text_rect,
            color,
            display: false,
            size: 11.0,
        })
    }
}

impl Feature for QuickAdd {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let t = f.theme;
        // room for the lines the draft editor has grown upward by
        let extra = data.draft_extra;
        let top = f.bottom - BAR_H - extra;
        let bot = f.bottom;
        let (x0, x1) = (f.x0, f.x1);
        let hov = f.hovered();

        let target_idx = self.target_project_index(data);
        let target_project = target_idx.map(|i| &data.cache.projects[i]);
        let target_color = target_project.map_or(DEFAULT_FILL, |p| Self::project_color(data, &p.id));
        let show_project_pill = Self::is_global(data) && target_project.is_some();

        // Reserve bottom row before cards draw.
        f.bottom = top - GAP;

        if self.was_drafting && !data.drafting {
            self.file = None;
        }
        self.was_drafting = data.drafting;

        let pill_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            9.5,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;

        // The attached file's name has its own row, so the editor keeps its width.
        if let Some((_, name)) = &self.file {
            let chip = Chip {
                hit: HIT_CLIP,
                label: name.clone(),
                fill: NOTE_FILL,
                icon: Some(Icon::Clip),
                max_w: MAX_FILE_PILL_W,
            };
            let (_, tw, _) = measure_text(f.dw, &pill_fmt, name, MAX_FILE_PILL_W)?;
            let w = (tw + STAR_ICON_SZ + 3.0 + PILL_PAD_X * 2.0).min(chip.max_w);
            let y0 = f.bottom - PILL_H;
            draw_pill(f, &pill_fmt, &chip, x1 - w, x1, y0, y0 + PILL_H);
            f.bottom = y0 - GAP;
        }

        // Category list above the bar. It takes its own room, so cards never cover it.
        let matches = self.suggestions(data);
        if !matches.is_empty() {
            let list_bot = f.bottom;
            let list_top = list_bot - matches.len() as f32 * ROW_H - INSET * 2.0;
            f.bottom = list_top - GAP;
            let fmt = f.format(
                Face::Body,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                11.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
                true,
            )?;
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(t.surface, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0, list_top, x1, list_bot, CARD_R), &f.brush);
            }
            for (row, &idx) in matches.iter().enumerate() {
                let p = &data.cache.projects[idx];
                let y0 = list_top + INSET + row as f32 * ROW_H;
                let (rx0, rx1) = (x0 + INSET, x1 - INSET);
                let cy = y0 + ROW_H * 0.5;
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    if row == self.selected || hov == Some((HIT_SUGGEST, idx, 0)) {
                        f.brush.SetColor(&rgba(t.surface_hover, 1.0));
                        f.dc.FillRoundedRectangle(&rrect(rx0, y0, rx1, y0 + ROW_H, 8.0), &f.brush);
                    }
                    f.brush.SetColor(&rgba(Self::project_color(data, &p.id), 1.0));
                    f.dc.FillRoundedRectangle(&rrect(rx0 + 8.0, cy - 4.0, rx0 + 16.0, cy + 4.0, 4.0), &f.brush);
                }
                draw_text(f.dc, &f.brush, &fmt, &p.title, rect_f(rx0 + 24.0, y0, rx1 - 8.0, y0 + ROW_H), rgba(t.ink, 1.0));
                f.hit(HIT_SUGGEST, idx, 0, [rx0, y0, rx1, y0 + ROW_H]);
            }
        }

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, top, x1, bot, CARD_R), &f.brush);
        }

        // Input box uses target project color so the dark editor text (`t.on_card`) stays legible.
        let in_x0 = x0 + BAR_PAD;
        let in_x1 = x1 - BAR_PAD;
        let in_y0 = top + BAR_PAD;
        let in_y1 = in_y0 + INPUT_H + extra;
        // buttons, pills and the text stay on the bottom line
        let row = in_y0 + extra;
        let in_rr = rrect(in_x0, in_y0, in_x1, in_y1, 8.0);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(target_color, 1.0));
            f.dc.FillRoundedRectangle(&in_rr, &f.brush);
            if hov == Some((HIT_INPUT, 0, 0)) {
                f.brush.SetColor(&rgba(t.on_card, 0.28 * f.hover_t));
                f.dc.DrawRoundedRectangle(&in_rr, &f.brush, 1.0, None);
            }
        }
        // registered first: the button and pills inside the box win
        f.hit(HIT_INPUT, 0, 0, [in_x0, in_y0, in_x1, in_y1]);

        // Mode toggle button (Note / To-Do).
        let bx0 = in_x0 + INSET;
        let by0 = row + INSET;
        let wash = wash_alpha(f, HIT_MODE);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(0xffffff, wash));
            f.dc.FillRoundedRectangle(&rrect(bx0, by0, bx0 + BTN_SZ, by0 + BTN_SZ, BTN_SZ * 0.5), &f.brush);
            f.brush.SetColor(&rgba(t.on_card, 1.0));
        }
        let icon = if self.note_mode { Icon::Note } else { Icon::Check };
        icons::draw(f.dc, &f.brush, icon, bx0 + (BTN_SZ - 13.0) * 0.5, by0 + (BTN_SZ - 13.0) * 0.5, 13.0);
        f.hit(HIT_MODE, 0, 0, [bx0, by0, bx0 + BTN_SZ, by0 + BTN_SZ]);
        f.tip(if self.note_mode { "Mode catatan. Klik: mode tugas" } else { "Mode tugas. Klik: mode catatan" });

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
        let timed = active.time.is_some();
        if let Some(label) = parse::when_label(active.date.as_ref(), active.time.as_ref()) {
            chips.push(Chip {
                hit: HIT_DATE,
                label,
                fill: TODO_FILL,
                icon: None,
                max_w: if timed { MAX_WHEN_PILL_W } else { MAX_DATE_PILL_W },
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

        // Three chips do not fit in full: Fokus keeps only its star, the date only its word
        // (with a time: word and time, or the time alone when it is for today).
        if chips.len() >= 3 {
            for chip in &mut chips {
                if chip.hit == HIT_STAR {
                    chip.label.clear();
                } else if chip.hit == HIT_DATE && timed {
                    chip.label = chip.label.replace("Hari ini · ", "").replace(" ·", "");
                } else if chip.hit == HIT_DATE {
                    if let Some(i) = chip.label.find(" ·") {
                        chip.label.truncate(i);
                    }
                }
            }
        }
        // Leftmost edge taken on the right side of the box.
        let mut right = in_x1 - INSET;
        let mut text_end = in_x1 - 8.0;
        // Paperclip: rightmost, only when there is a file to attach to (or one already is).
        let mut clip_w = 0.0;
        if data.file.is_some() || self.file.is_some() {
            let (cx0, cy0) = (right - BTN_SZ, row + INSET);
            let on = self.file.is_some();
            let wash = wash_alpha(f, HIT_CLIP);
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&if on { rgba(NOTE_FILL, 1.0) } else { rgba(0xffffff, wash) });
                f.dc.FillRoundedRectangle(&rrect(cx0, cy0, right, cy0 + BTN_SZ, BTN_SZ * 0.5), &f.brush);
                f.brush.SetColor(&rgba(t.on_card, 1.0));
            }
            icons::draw(f.dc, &f.brush, Icon::Clip, cx0 + (BTN_SZ - 13.0) * 0.5, cy0 + (BTN_SZ - 13.0) * 0.5, 13.0);
            f.hit(HIT_CLIP, 0, 0, [cx0, cy0, right, cy0 + BTN_SZ]);
            f.tip(if on { "Klik: lepas dari file" } else { "Tempelkan ke file yang terbuka" });
            clip_w = BTN_SZ + GAP;
            right = cx0 - GAP;
            text_end = right;
        }
        if !chips.is_empty() {
            let mut desired = Vec::with_capacity(chips.len());
            for chip in &chips {
                let (_, tw, _) = measure_text(f.dw, &pill_fmt, &chip.label, 200.0)?;
                let icon_w = if chip.icon.is_some() { STAR_ICON_SZ + 3.0 } else { 0.0 };
                desired.push((tw + icon_w + PILL_PAD_X * 2.0).min(chip.max_w));
            }
            let py0 = row + INSET;
            // Fokus and a typed time stay readable; the other pills give way.
            let keep: Vec<bool> = chips
                .iter()
                .map(|c| c.hit == HIT_STAR || (timed && c.hit == HIT_DATE))
                .collect();
            for (chip, pw) in chips.iter().zip(fit_pills(&desired, &keep)) {
                if pw <= 0.0 {
                    continue;
                }
                let px0 = right - pw;
                draw_pill(f, &pill_fmt, chip, px0, right, py0, py0 + PILL_H);
                text_end = px0 - GAP;
                right = px0 - GAP;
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
        if extra_lines > 0 {
            let badge = format!("+{extra_lines} baris");
            let (_, bw, _) = measure_text(f.dw, &pill_fmt, &badge, 80.0)?;
            let bx = text_end - bw;
            draw_text(
                f.dc,
                &f.brush,
                &pill_fmt,
                &badge,
                rect_f(bx, row, text_end, in_y1),
                rgba(t.on_card, HINT_ALPHA),
            );
            text_end = bx - GAP;
        }

        let text_x0 = bx0 + BTN_SZ + GAP;
        let edit_x1 = (in_x1 - INSET - clip_w - PILL_AREA - GAP).max(text_x0 + 8.0);
        // one text line, centred: the editor draws from the top of this rect
        self.text_rect = [text_x0, row + 6.0, edit_x1, in_y1 - 6.0];
        let first_line = self.draft.split('\n').next().unwrap_or("");
        let empty = first_line.is_empty() && extra_lines == 0;
        let (display_text, alpha) = if empty {
            let hint = if self.note_mode { "Tambah catatan… #kategori !" } else { "Tambah tugas… besok jam 14 #kategori !" };
            (hint, HINT_ALPHA)
        } else {
            (first_line, 1.0)
        };
        // Typed text never outruns the editor; an idle placeholder may use the free width.
        let display_x1 = if empty && !self.editing { text_end } else { text_end.min(edit_x1) };
        draw_text(
            f.dc,
            &f.brush,
            &input_fmt,
            display_text,
            rect_f(text_x0, row, display_x1.max(text_x0), in_y1),
            rgba(t.on_card, alpha),
        );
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
                // one pill for both, so both go back to being plain text
                let raw = self.parse_raw(data);
                if let Some(tok) = raw.date.as_ref() {
                    self.dismissed_date = Some(date_key(tok));
                }
                if let Some(tok) = raw.time.as_ref() {
                    self.dismissed_time = Some(time_key(tok));
                }
                None
            }
            HIT_TAG_PROJECT => {
                self.picked = None;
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
            HIT_SUGGEST => {
                let token = hash_token(&self.draft).map(str::to_owned);
                if let (Some(token), Some(p)) = (token, data.cache.projects.get(hit.a)) {
                    self.picked = Some((token, p.id.clone()));
                    self.dismissed_project = None;
                }
                None
            }
            HIT_CLIP => {
                self.file = match self.file.take() {
                    Some(_) => None,
                    None => data.file.as_ref().map(|v| (v.id.clone(), v.label())),
                };
                None
            }
            HIT_INPUT => Some(self.edit_request(data)),
            _ => None,
        }
    }

    fn focus_input(&mut self, data: &Shared) -> Option<Action> {
        Some(self.edit_request(data))
    }

    fn draft(&mut self, text: &str, submit: bool, data: &Shared) -> Option<Action> {
        let normalized = normalize_newlines(text);
        // Closing an editor that was already empty (or Enter) ends editing. Deleting everything
        // while typing keeps it.
        self.editing = !submit && (data.drafting || (self.editing && (!normalized.is_empty() || !self.draft.is_empty())));
        // key releases report unchanged text too; only real typing resets the list
        if self.draft != normalized {
            self.selected = 0;
            self.list_closed = false;
        }
        self.draft = normalized.clone();
        self.sync_dismissals(data);

        if !submit {
            if !data.drafting && self.draft.is_empty() {
                if let Some(next) = self.rejected.pop_front() {
                    self.draft = next;
                }
            }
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
            // `main` reopens the empty box
            self.editing = true;
            Some(Action::Add(NewTask {
                file: self.send_file(&normalized),
                time: None,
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
            // `main` reopens the empty box
            self.editing = true;
            Some(Action::Add(NewTask {
                file: self.send_file(&normalized),
                time: active.time.map(|tok| tok.hhmm),
                project_id,
                title,
                notes: Some(clamp_chars(&parsed.notes, MAX_NOTES_LEN)).filter(|n| !n.is_empty()),
                due,
                subtasks: parsed.subtasks,
                raw: normalized,
                starred,
            }))
        }
    }

    fn suggesting(&self, data: &Shared) -> bool {
        !self.suggestions(data).is_empty()
    }

    fn suggest_key(&mut self, key: Key, data: &Shared) {
        let matches = self.suggestions(data);
        if matches.is_empty() {
            return;
        }
        // a sync may have shortened the list
        let selected = self.selected.min(matches.len() - 1);
        match key {
            Key::Up | Key::Down => self.selected = step(selected, matches.len(), key == Key::Down),
            Key::Enter => {
                let hit = Hit { owner: 0, kind: HIT_SUGGEST, a: matches[selected], b: 0 };
                self.click(hit, [0.0; 4], data);
            }
            Key::Escape => self.list_closed = true,
            _ => {}
        }
    }

    fn keeps_editor(&self, hit: Hit) -> bool {
        matches!(hit.kind, HIT_SUGGEST | HIT_CLIP)
    }

    fn panel_opened(&mut self) {
        self.file = None;
    }

    fn draft_rejected(&mut self, raw: &str) {
        if self.draft.is_empty() {
            self.draft = raw.to_owned();
            if self.sent.as_ref().is_some_and(|s| s.0 == raw) {
                self.file = self.sent.take().map(|s| s.1);
            }
        } else {
            self.rejected.push_back(raw.to_owned());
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

    #[test]
    fn picked_category_word_is_found_and_removed() {
        assert_eq!(hash_token("beli susu #ker"), Some("#ker"));
        assert_eq!(hash_token("#"), Some("#"));
        assert_eq!(hash_token("beli #ker "), None);
        assert_eq!(hash_token("a\n#ker"), None);
        assert_eq!(strip_word("beli #ker susu", "#ker").as_deref(), Some("beli susu"));
        assert_eq!(strip_word("beli #kerja", "#ker"), None);
        assert!(title_matches("Kerja Kantor", "jakan"));
    }

    #[test]
    fn highlight_wraps_around() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 1, false), 0);
    }

    #[test]
    fn pills_stay_in_area_and_fokus_keeps_its_width() {
        let w = fit_pills(&[96.0, 90.0, 50.0], &[false, false, true]);
        assert_eq!(w[2], 50.0);
        assert!(w.iter().sum::<f32>() + 2.0 * GAP <= PILL_AREA);
    }

    #[test]
    fn a_timed_pill_is_not_shrunk() {
        let w = fit_pills(&[84.0, 90.0, 24.0], &[false, true, true]);
        assert_eq!((w[1], w[2]), (90.0, 24.0));
        assert!(w.iter().sum::<f32>() + 2.0 * GAP <= PILL_AREA);
    }

    #[test]
    fn typed_time_is_sent_dated_and_one_click_drops_date_and_time() {
        let mut cache = see_core::models::AppCache::default();
        cache.projects = vec![see_core::models::Project { id: "p1".into(), title: "Kerja".into() }];
        let mut data = Shared::new(600.0);
        data.set_data(&cache, "2026-12-20");
        let mut qa = QuickAdd::default();

        let Some(Action::Add(task)) = qa.draft("Rapat jam 14.30", true, &data) else {
            panic!("expected Add action");
        };
        assert_eq!(task.title, "Rapat");
        assert_eq!(task.due.as_deref(), Some("2026-12-20"));
        assert_eq!(task.time.as_deref(), Some("14:30"));

        qa.draft("Rapat besok jam 14", false, &data);
        qa.click(Hit { owner: 0, kind: HIT_DATE, a: 0, b: 0 }, [0.0; 4], &data);
        let Some(Action::Add(plain)) = qa.draft("Rapat besok jam 14", true, &data) else {
            panic!("expected Add action");
        };
        assert_eq!(plain.title, "Rapat besok jam 14");
        assert_eq!(plain.due.as_deref(), Some("2026-12-20"));
        assert!(plain.time.is_none());
    }

    #[test]
    fn a_task_is_attached_only_when_the_clip_is_on() {
        let mut cache = see_core::models::AppCache::default();
        cache.projects = vec![see_core::models::Project { id: "p1".into(), title: "Kerja".into() }];
        let mut data = Shared::new(600.0);
        data.set_data(&cache, "2026-12-20");
        data.file = Some(crate::filemem::FileView {
            id: "D:/RS TUV/denah.dwg".into(),
            name: "denah.dwg".into(),
            folder: Some("RS TUV".into()),
            notes: Vec::new(),
            from: Vec::new(),
            choices: Vec::new(),
            glow: crate::filemem::Glow::Off,
        });
        let mut qa = QuickAdd::default();
        let clip = Hit { owner: 0, kind: HIT_CLIP, a: 0, b: 0 };
        let send = |qa: &mut QuickAdd, data: &Shared| match qa.draft("Cek pintu", true, data) {
            Some(Action::Add(task)) => task.file,
            _ => panic!("expected Add action"),
        };

        assert_eq!(send(&mut qa, &data), None);

        qa.click(clip, [0.0; 4], &data);
        // another window in front afterwards does not retarget the note
        data.file = None;
        assert_eq!(send(&mut qa, &data).as_deref(), Some("D:/RS TUV/denah.dwg"));
        assert_eq!(send(&mut qa, &data), None);
    }

    #[test]
    fn rejected_drafts_wait_in_queue_until_empty() {
        let mut qa = QuickAdd::default();
        qa.draft = "sedang ketik".into();
        qa.draft_rejected("gagal 1");
        qa.draft_rejected("gagal 2");
        assert_eq!(qa.draft, "sedang ketik");
        // sending keeps them queued; closing an empty box brings them back in order
        let data = Shared::new(600.0);
        for want in ["gagal 1", "gagal 2"] {
            qa.clear_draft();
            assert!(qa.draft.is_empty());
            qa.draft("", false, &data);
            assert_eq!(qa.draft, want);
        }
    }

    #[test]
    fn a_rejected_line_gets_its_file_back() {
        let mut qa = QuickAdd::default();
        qa.file = Some((r"D:\Waduk Sari\Denah.skp".into(), "Denah · Waduk Sari".into()));
        assert!(qa.send_file("revisi atap").is_some());
        qa.draft_rejected("revisi atap");
        assert!(qa.file.is_some());
    }
}
