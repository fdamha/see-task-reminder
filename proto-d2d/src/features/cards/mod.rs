//! Feed cards feature (2-column grid, scroll, fade mask, empty state).

mod links;
mod view;

use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Brush, ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
    D2D1_COLOR_SPACE_SRGB, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_LAYER_PARAMETERS1,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows_numerics::{Matrix3x2, Vector2};

use crate::anim::{ease_out, Smooth};
use crate::data::{Shared, TaskChange, Urgency};
use crate::features::{Action, EditRequest, EditTarget, Face, Feature, Frame, Hit, Key, MenuRequest};
use crate::icons::{self, Icon};
use crate::paint::{
    clip_rect, draw_layout, draw_text, measure_text, min_hit_box, mix_hex, rect_f, rgba, rrect, CARD_R, GAP,
};

use view::Card;

const FEED_PAD_X: f32 = 6.0;
const FEED_PAD_TOP: f32 = 16.0;
const FEED_PAD_BOT: f32 = 6.0;
const WHEEL_STEP: f32 = 100.0;

const HIT_CARD: u8 = 0;
const HIT_CHECK: u8 = 1;
const HIT_TITLE: u8 = 2;
const HIT_SUB_CHECK: u8 = 3;
const HIT_SUB_TITLE: u8 = 4;
const HIT_DELETE: u8 = 5;
const HIT_SUB_DELETE: u8 = 7;
const HIT_ARRANGE_DONE: u8 = 8;
const HIT_SIZE: u8 = 9;
const HIT_DRAG: u8 = 10;
const HIT_STAR: u8 = 11;
const HIT_DATE: u8 = 12;
const HIT_LINK: u8 = 13;
const HIT_CLEAR: u8 = 14;
const HIT_COMPLETE_PARENT: u8 = 15;
const MAX_STARRED: usize = 3;
const DRAG_SLOP: f32 = 6.0;
/// How far the pointer may wander between the two presses of a double click.
const DOUBLE_SLOP: f32 = 4.0;
const CONFIRM_SECS: f32 = 4.0;
const RING_SECS: f32 = 1.8;
// arrange mode can be left open for hours: a still picture costs nothing
const WIGGLE_FOR_SECS: f32 = 3.0;
const WIGGLE_SECS: f32 = 0.26;
const WIGGLE_DEG: f32 = 0.6;
const EMPTY_H: f32 = 136.0;
const SUB_EDIT_H: f32 = 20.0;
const ARRANGE_BAR_H: f32 = 28.0;
const ARRANGE_BAR_GAP: f32 = 6.0;
const SIZE_BTN_W: f32 = 32.0;
const SIZE_BTN_H: f32 = 20.0;
const ANIM_SECS: f32 = 0.24;
const TAB_ANIM_SECS: f32 = 0.20;
const TAB_SLIDE_PX: f32 = 24.0;
const OPEN_ENTER_SECS: f32 = 0.16;
const SYNC_ENTER_SECS: f32 = 0.35;
const ENTER_STAGGER_SECS: f32 = 0.014;
const ENTER_STAGGER_COUNT: usize = 5;
const ENTER_RISE_DIP: f32 = 6.0;
const ALL_DONE_SECS: f32 = 0.22;
const RING_POP_SECS: f32 = 0.20;
const CHIP_FADE_SECS: f32 = 0.18;
const CHIP_SHOW_SECS: f32 = 4.0;
const CHIP_TOP_GAP: f32 = 6.0;
const CHIP_H: f32 = 18.0;
const SKELETON_PERIOD_SECS: f32 = 1.5;
const SKELETON_MAX_SECS: f32 = 10.0;

// Right-edge space always reserved for card action buttons so text never reflows on hover.
fn todo_right_reserve(done: bool, arranging: bool) -> f32 {
    if arranging && !done {
        SIZE_BTN_W + 2.0
    } else if !arranging && !done {
        41.0
    } else if !arranging {
        18.0
    } else {
        0.0
    }
}

fn note_meta_right_reserve(done: bool, arranging: bool) -> f32 {
    if arranging && !done {
        SIZE_BTN_W + 4.0
    } else if !arranging && !done {
        39.0
    } else if !arranging {
        16.0
    } else {
        0.0
    }
}

fn sub_right_reserve(arranging: bool) -> f32 {
    if arranging { 0.0 } else { 18.0 }
}

/// Returns `(opacity, scale)` for the `allDoneCheck` keyframe (220ms ease-out).
fn all_done_frame(elapsed: f32) -> Option<(f32, f32)> {
    if elapsed >= ALL_DONE_SECS {
        return None;
    }
    let p = (elapsed / ALL_DONE_SECS).clamp(0.0, 1.0);
    if p <= 0.35 {
        let k = ease_out(p / 0.35);
        Some((0.92 * k, 0.76 + (1.0 - 0.76) * k))
    } else {
        let k = ease_out((p - 0.35) / 0.65);
        Some((0.92 * (1.0 - k), 1.0 + (1.06 - 1.0) * k))
    }
}

/// Returns `(alpha, scale)` for the `subtaskRingPop` keyframe (200ms).
fn ring_pop_frame(elapsed: f32) -> Option<(f32, f32)> {
    if elapsed >= RING_POP_SECS {
        return None;
    }
    let p = (elapsed / RING_POP_SECS).clamp(0.0, 1.0);
    if p <= 0.55 {
        let k = ease_out(p / 0.55);
        Some((0.75 + 0.25 * k, 0.9 + 0.3 * k))
    } else {
        let k = ease_out((p - 0.55) / 0.45);
        Some((1.0, 1.2 - 0.2 * k))
    }
}

/// Returns `(dy_dip, alpha)` for the `chipFadeIn` keyframe (180ms).
fn chip_fade_frame(elapsed: f32, animate: bool) -> (f32, f32) {
    if !animate || elapsed >= CHIP_FADE_SECS {
        return (0.0, 1.0);
    }
    let k = ease_out((elapsed / CHIP_FADE_SECS).clamp(0.0, 1.0));
    (4.0 * (1.0 - k), k)
}

/// Opacity for `skeletonPulse` (1.5s cycle, capped at 10s so idle CPU returns to 0).
fn skeleton_alpha(elapsed: f32, animate: bool) -> f32 {
    if !animate || elapsed >= SKELETON_MAX_SECS {
        return 0.65;
    }
    0.65 - 0.20 * (TAU * (elapsed.max(0.0) % SKELETON_PERIOD_SECS) / SKELETON_PERIOD_SECS).cos()
}

struct EnterAnim {
    start: Instant,
    delay: f32,
    duration: f32,
}

fn enter_delay_secs(index: usize) -> f32 {
    index.min(ENTER_STAGGER_COUNT.saturating_sub(1)) as f32 * ENTER_STAGGER_SECS
}

/// Returns `(dy_dip, alpha_mul)` for a card entering over `duration` after `delay`.
fn enter_progress(elapsed: f32, delay: f32, duration: f32) -> (f32, f32) {
    if elapsed <= delay {
        return (ENTER_RISE_DIP, 0.0);
    }
    let raw = (elapsed - delay) / duration;
    if raw >= 1.0 {
        return (0.0, 1.0);
    }
    let e = ease_out(raw);
    (ENTER_RISE_DIP * (1.0 - e), e)
}

/// Stable panel height from current `panel_h`, viewport height and content height.
fn compute_desired_height(panel_h: f32, view_h: f32, content_h: f32) -> f32 {
    let overhead = (panel_h - view_h).max(0.0);
    (overhead + content_h + 4.0).ceil()
}

#[derive(Clone, Copy)]
struct CardRects {
    edit: [f32; 4],
    next_sub: [f32; 4],
}

struct DragState {
    id: String,
    grab_dx: f32,
    grab_dy: f32,
    ptr_x: f32,
    ptr_y: f32,
    preview_order: Vec<String>,
    start_order: Vec<String>,
    press_x: f32,
    press_y: f32,
    /// Past the slop (at once in arrange mode); until then the press is still a click.
    moved: bool,
    /// Started outside arrange mode: may be dropped on a tab.
    normal: bool,
    /// Only the "all" tab keeps a custom order.
    reorder: bool,
}

/// The last single click on a card's text.
struct TextClick {
    at: Instant,
    pos: (f32, f32),
    card: String,
    /// `None` = title or notes.
    sub: Option<String>,
}

struct CardAnim {
    from: [f32; 4],
    to: [f32; 4],
    start: Instant,
}

#[derive(Default)]
pub struct Cards {
    cards: Vec<Card>,
    scroll: Smooth,
    max_scroll: f32,
    /// A just-typed card to scroll to once it has a place.
    reveal: Option<String>,
    feed: [f32; 4],
    selected: Option<String>,
    /// Card rects in content coords (y = 0 at top of scroll content), indexed like `cards`.
    card_rects: Vec<[f32; 4]>,
    /// Edit and next-subtask rects in window DIPs for visible cards.
    edit_rects: Vec<Option<CardRects>>,
    view_h: f32,
    desired_h: Option<f32>,
    arranging: bool,
    in_completed: bool,
    animate: bool,
    drag: Option<DragState>,
    prev_rects: HashMap<String, [f32; 4]>,
    anims: HashMap<String, CardAnim>,
    enter_anims: HashMap<String, EnterAnim>,
    seen_ids: HashSet<String>,
    seen_initialized: bool,
    expanded: HashSet<String>,
    height_cache: HashMap<(String, u32), f32>,
    cache_grid_w: u32,
    cache_scale: u32,
    cache_arranging: bool,
    skip_anim: bool,
    last_tab: Option<String>,
    tab_anim: Option<(Instant, f32)>,
    /// When "Bersihkan Semua" was clicked once.
    confirm_clear: Option<Instant>,
    /// Highlight rings by task id; the clock starts at the first draw that sees them.
    rings: HashMap<String, Option<Instant>>,
    seen_changed: Vec<String>,
    /// Task to scroll to once the next draw has laid the cards out.
    pending_show: Option<String>,
    arrange_since: Option<Instant>,
    all_done_start: Option<Instant>,
    ring_pops: HashMap<String, Instant>,
    prompt_parent: Option<(String, Instant)>,
    skeleton_since: Option<Instant>,
    press_at: (f32, f32),
    last_click: Option<TextClick>,
    /// (card, subtask, rect) of the subtask titles as last drawn.
    sub_rects: Vec<(usize, usize, [f32; 4])>,
}

/// Clamp `rect` vertically inside `feed` without changing its height.
fn clamp_rect_y(rect: [f32; 4], feed: [f32; 4]) -> [f32; 4] {
    let h = rect[3] - rect[1];
    let max_y = (feed[3] - h).max(feed[1]);
    let y = rect[1].clamp(feed[1], max_y);
    [rect[0], y, rect[2], y + h]
}

fn card_edit_request(card: &Card, rect: [f32; 4]) -> EditRequest {
    EditRequest {
        target: EditTarget::Card {
            project_id: card.project_id.clone(),
            task_id: card.id.clone(),
        },
        text: view::card_edit_text(card),
        rect,
        color: card.color,
        display: false,
        size: 11.0,
    }
}

fn overlaps(a0: f32, a1: f32, b0: f32, b1: f32) -> bool {
    a0 < b1 - 0.5 && b0 < a1 - 0.5
}

/// New "Fokus hari ini" list after clicking the star of `id` (`toggleStarTaskIds` in tauriApi.ts):
/// ids that are no longer open tasks drop out, and the oldest makes room beyond three.
fn toggle_star(current: &[String], id: &str, open: impl Fn(&str) -> bool) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for s in current {
        if open(s) && !ids.contains(s) {
            ids.push(s.clone());
        }
    }
    if let Some(i) = ids.iter().position(|s| s == id) {
        ids.remove(i);
    } else {
        ids.push(id.to_owned());
        ids.drain(..ids.len().saturating_sub(MAX_STARRED));
    }
    ids
}

/// Underline the links of a note layout drawn at (x, y); returns (link index, rect) per line.
fn mark_links(
    layout: &IDWriteTextLayout,
    notes: &str,
    x: f32,
    y: f32,
    h: f32,
) -> Result<Vec<(usize, [f32; 4])>> {
    let mut out = Vec::new();
    for (k, (s, e, _)) in links::parse_links(notes).into_iter().enumerate() {
        let start = notes[..s].encode_utf16().count() as u32;
        let len = notes[s..e].encode_utf16().count() as u32;
        let mut m = [DWRITE_HIT_TEST_METRICS::default(); 16];
        let mut n = 0u32;
        // SAFETY: layout is valid; m and n are writable for the call.
        let ok = unsafe {
            layout.SetUnderline(true, DWRITE_TEXT_RANGE { startPosition: start, length: len })?;
            layout.HitTestTextRange(start, len, x, y, Some(&mut m), &mut n).is_ok()
        };
        if !ok {
            continue;
        }
        // lines cut off by the two-line clamp are not clickable
        for r in m.iter().take(n as usize).filter(|r| r.top < y + h - 1.0) {
            out.push((k, [r.left, r.top, r.left + r.width, r.top + r.height]));
        }
    }
    Ok(out)
}

/// `prev` preceded by a rotation of `deg` around (cx, cy).
fn rotated(prev: Matrix3x2, deg: f32, cx: f32, cy: f32) -> Matrix3x2 {
    let (s, c) = deg.to_radians().sin_cos();
    let (dx, dy) = (cx - cx * c + cy * s, cy - cx * s - cy * c);
    Matrix3x2 {
        M11: c * prev.M11 + s * prev.M21,
        M12: c * prev.M12 + s * prev.M22,
        M21: -s * prev.M11 + c * prev.M21,
        M22: -s * prev.M12 + c * prev.M22,
        M31: dx * prev.M11 + dy * prev.M21 + prev.M31,
        M32: dx * prev.M12 + dy * prev.M22 + prev.M32,
    }
}

/// `prev` preceded by a uniform scale of `s` around (cx, cy).
fn scaled_around(prev: Matrix3x2, s: f32, cx: f32, cy: f32) -> Matrix3x2 {
    let (dx, dy) = (cx - cx * s, cy - cy * s);
    Matrix3x2 {
        M11: s * prev.M11,
        M12: s * prev.M12,
        M21: s * prev.M21,
        M22: s * prev.M22,
        M31: dx * prev.M11 + dy * prev.M21 + prev.M31,
        M32: dx * prev.M12 + dy * prev.M22 + prev.M32,
    }
}

/// Clipboard with a check mark, 44 x 44 at (x, y), as in the webview's empty state.
fn draw_empty_icon(dc: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, t: &crate::theme::Theme, x: f32, y: f32) {
    let line = |x0: f32, y0: f32, x1: f32, y1: f32| {
        // SAFETY: dc and brush valid.
        unsafe { dc.DrawLine(Vector2 { X: x + x0, Y: y + y0 }, Vector2 { X: x + x1, Y: y + y1 }, brush, 2.4, None) };
    };
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(t.ink, 0.28));
        dc.DrawRoundedRectangle(&rrect(x + 8.0, y + 9.0, x + 36.0, y + 37.0, 7.0), brush, 1.75, None);
        let clip = rrect(x + 16.0, y + 5.5, x + 28.0, y + 11.5, 3.0);
        brush.SetColor(&rgba(t.surface, 1.0));
        dc.FillRoundedRectangle(&clip, brush);
        brush.SetColor(&rgba(t.ink, 0.45));
        dc.DrawRoundedRectangle(&clip, brush, 1.75, None);
        brush.SetColor(&rgba(t.st_ok, 1.0));
    }
    line(16.5, 23.5, 20.5, 27.5);
    line(20.5, 27.5, 28.0, 19.0);
}

/// 16 DIP "add a date" button: a small calendar with a plus.
fn draw_add_date(dc: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, on_card: u32, cx: f32, cy: f32, hot: bool, a: f32) {
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(on_card, if hot { 0.24 } else { 0.14 } * a));
        dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 8.0, radiusY: 8.0 }, brush);
        brush.SetColor(&rgba(on_card, a));
        dc.DrawRoundedRectangle(&rrect(cx - 4.5, cy - 3.5, cx + 4.5, cy + 4.5, 1.5), brush, 1.0, None);
        for (x0, y0, x1, y1) in [(-4.5, -1.5, 4.5, -1.5), (-2.0, -5.0, -2.0, -2.5), (2.0, -5.0, 2.0, -2.5), (-2.0, 1.5, 2.0, 1.5), (0.0, -0.5, 0.0, 3.5)] {
            dc.DrawLine(Vector2 { X: cx + x0, Y: cy + y0 }, Vector2 { X: cx + x1, Y: cy + y1 }, brush, 1.0, None);
        }
    }
}

/// Closest card in the given arrow direction (content coords).
fn navigate_card(rects: &[[f32; 4]], current: usize, key: Key) -> Option<usize> {
    let cur = *rects.get(current)?;
    let (cx, cy) = ((cur[0] + cur[2]) * 0.5, (cur[1] + cur[3]) * 0.5);
    let mut best: Option<(f32, usize)> = None;
    for (i, r) in rects.iter().enumerate() {
        if i == current {
            continue;
        }
        let (tx, ty) = ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
        let score = match key {
            Key::Left if tx < cx - 1.0 && overlaps(cur[1], cur[3], r[1], r[3]) => {
                (cx - tx) + (ty - cy).abs() * 2.0
            }
            Key::Right if tx > cx + 1.0 && overlaps(cur[1], cur[3], r[1], r[3]) => {
                (tx - cx) + (ty - cy).abs() * 2.0
            }
            Key::Up if ty < cy - 1.0 && overlaps(cur[0], cur[2], r[0], r[2]) => {
                (cy - ty) + (tx - cx).abs() * 2.0
            }
            Key::Down if ty > cy + 1.0 && overlaps(cur[0], cur[2], r[0], r[2]) => {
                (ty - cy) + (tx - cx).abs() * 2.0
            }
            _ => continue,
        };
        if best.map_or(true, |(b, _)| score < b) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

impl Cards {
    fn selected_index(&self) -> Option<usize> {
        let id = self.selected.as_deref()?;
        self.cards.iter().position(|c| c.id == id)
    }

    /// A card that is not saved yet (temporary id); its controls ignore input until sync.
    fn unsaved(&self, idx: usize) -> bool {
        self.cards.get(idx).is_some_and(|c| c.id.starts_with("tmp-add-"))
    }

    /// One click on a card's body or text opens/closes the card; a second one in time edits
    /// the text the first one landed on.
    fn body_click(&mut self, hit: Hit, rect: [f32; 4], last: Option<TextClick>, panel_y: f32) -> Option<Action> {
        let c = self.cards.get(hit.a)?;
        // window coordinates: the panel recentres when the card grows
        let (now, pos) = (Instant::now(), (self.press_at.0, self.press_at.1 + panel_y));
        // SAFETY: plain system setting query.
        let limit = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
        // opening the card moves its rows, so the second click may land on another part of it
        let double = last.filter(|l| {
            l.card == c.id
                && now.saturating_duration_since(l.at) <= limit
                && (pos.0 - l.pos.0).abs() <= DOUBLE_SLOP
                && (pos.1 - l.pos.1).abs() <= DOUBLE_SLOP
        });
        if let Some(l) = double {
            let Some(sub_id) = l.sub else {
                let r = self.edit_rects.get(hit.a).copied().flatten().map_or(rect, |rs| rs.edit);
                return Some(Action::Edit(card_edit_request(c, clamp_rect_y(r, self.feed))));
            };
            let (si, s) = c.subs.iter().enumerate().find(|(_, s)| s.id == sub_id)?;
            let r = self.sub_rects.iter().find(|(a, b, _)| (*a, *b) == (hit.a, si)).map_or(rect, |x| x.2);
            return Some(Action::Edit(EditRequest {
                target: EditTarget::Title { project_id: c.project_id.clone(), task_id: s.id.clone() },
                text: s.title.clone(),
                // sub titles are drawn 1 DIP below their row
                rect: [r[0], (r[1] + 1.0).max(self.feed[1]), r[2], r[3].min(self.feed[3])],
                color: c.color,
                display: false,
                size: 10.5,
            }));
        }
        let sub = match hit.kind {
            HIT_SUB_TITLE => Some(c.subs.get(hit.b)?.id.clone()),
            _ => None,
        };
        if hit.kind != HIT_CARD {
            self.last_click = Some(TextClick { at: now, pos, card: c.id.clone(), sub });
        }
        if (!c.is_note && !c.notes.is_empty()) || !c.subs.is_empty() {
            // a subtask title only opens: closing would move it away from the second click
            if !self.expanded.insert(c.id.clone()) && hit.kind != HIT_SUB_TITLE {
                self.expanded.remove(&c.id);
            }
            self.height_cache.clear();
        }
        None
    }

    fn scroll_into_view(&mut self, rect: [f32; 4]) {
        let mut s = self.scroll.target();
        if rect[3] > s + self.view_h {
            s = rect[3] - self.view_h;
        }
        if rect[1] < s {
            s = rect[1];
        }
        let next = s.clamp(0.0, self.max_scroll);
        if self.animate {
            self.scroll.to(next);
        } else {
            self.scroll.snap(next);
        }
    }
}

struct Formats {
    label_note: IDWriteTextFormat,
    label_todo: IDWriteTextFormat,
    note_title: IDWriteTextFormat,
    note_body: IDWriteTextFormat,
    todo_title: IDWriteTextFormat,
    todo_notes: IDWriteTextFormat,
    badge: IDWriteTextFormat,
    sub: IDWriteTextFormat,
    sub_more: IDWriteTextFormat,
    btn_x: IDWriteTextFormat,
    empty_title: IDWriteTextFormat,
    empty_sub: IDWriteTextFormat,
    bar_label: IDWriteTextFormat,
    bar_btn: IDWriteTextFormat,
    size_pill: IDWriteTextFormat,
}

impl Formats {
    fn new(f: &Frame) -> Result<Self> {
        let near = DWRITE_PARAGRAPH_ALIGNMENT_NEAR;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        Ok(Self {
            label_note: f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 9.5, lead, mid, false, true)?,
            label_todo: f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 9.0, lead, mid, false, true)?,
            note_title: f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.5, lead, near, true, false)?,
            note_body: f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 11.0, lead, near, true, false)?,
            todo_title: f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5, lead, near, true, false)?,
            todo_notes: f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, near, true, false)?,
            badge: f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 8.5, ctr, mid, false, false)?,
            sub: f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, near, true, false)?,
            sub_more: f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 9.5, lead, mid, false, true)?,
            btn_x: f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 12.0, ctr, mid, false, false)?,
            empty_title: f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 12.0, ctr, mid, false, false)?,
            empty_sub: f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.0, ctr, mid, false, false)?,
            bar_label: f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, lead, mid, false, true)?,
            bar_btn: f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, ctr, mid, false, false)?,
            size_pill: f.format(Face::Display, DWRITE_FONT_WEIGHT_BOLD, 9.0, ctr, mid, false, false)?,
        })
    }
}

struct MeasuredCard {
    title: IDWriteTextLayout,
    title_h: f32,
    notes: Option<(IDWriteTextLayout, f32)>,
    subs: Vec<(IDWriteTextLayout, f32)>,
    height: f32,
}

fn measure_text_clamped(
    dw: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
    max_w: f32,
    clamp_2: bool,
) -> Result<(IDWriteTextLayout, f32)> {
    let (layout, _, full_h) = measure_text(dw, fmt, text, max_w)?;
    if !clamp_2 {
        return Ok((layout, full_h));
    }
    let mut m = DWRITE_TEXT_METRICS::default();
    // SAFETY: layout is valid and m is writable.
    unsafe { layout.GetMetrics(&mut m)? };
    if m.lineCount <= 2 {
        return Ok((layout, full_h));
    }
    let mut lines = vec![DWRITE_LINE_METRICS::default(); m.lineCount as usize];
    let mut actual = 0u32;
    // SAFETY: layout and fmt are valid; lines holds m.lineCount entries.
    unsafe {
        layout.GetLineMetrics(Some(&mut lines), &mut actual)?;
        let h = lines[0].height + lines[1].height;
        layout.SetMaxHeight(h + 0.5)?;
        let sign = dw.CreateEllipsisTrimmingSign(fmt)?;
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        layout.SetTrimming(&trimming, Some(&sign))?;
        Ok((layout, h))
    }
}

fn measure_card(
    dw: &IDWriteFactory,
    fmt: &Formats,
    card: &Card,
    w: f32,
    arranging: bool,
    expanded: bool,
    show_parent_chip: bool,
) -> Result<MeasuredCard> {
    let pad_x = if card.is_note { 12.0 } else { 10.0 };
    let inner_w = (w - pad_x * 2.0).max(20.0);

    let (title, title_h, notes, _, base_h) = if card.is_note {
        let (tl, _, th) = measure_text(dw, &fmt.note_title, &card.title, inner_w)?;
        let (nl, nh) = if !card.notes.is_empty() {
            let (l, _, h) = measure_text(dw, &fmt.note_body, &card.notes, inner_w)?;
            (Some((l, h)), h + 2.0)
        } else {
            (None, 0.0)
        };
        // py-2 (16) + meta row (16) + mb-1 (4) + title + notes
        (tl, th, nl, nh, 16.0 + 16.0 + 4.0 + th + nh)
    } else {
        let tw = (inner_w - 22.0 - todo_right_reserve(card.done, arranging)).max(20.0);
        let (tl, _, th) = measure_text(dw, &fmt.todo_title, &card.title, tw)?;
        let (nl, nh) = if !card.notes.is_empty() {
            let (l, h) = measure_text_clamped(dw, &fmt.todo_notes, &card.notes, tw, !expanded)?;
            (Some((l, h)), h + 2.0)
        } else {
            (None, 0.0)
        };
        // py-2 (16) + top row + gap (6) + footer row (16)
        (tl, th, nl, nh, 16.0 + (th + nh).max(16.0) + 6.0 + 16.0)
    };

    let mut subs = Vec::with_capacity(card.subs.len());
    let mut sub_h = 0.0;
    if !card.subs.is_empty() {
        sub_h = 6.0 + 6.0; // mt-1.5 + pt-1.5 border gap
        let sw = (inner_w - 18.0 - sub_right_reserve(arranging)).max(20.0);
        for (idx, s) in card.subs.iter().enumerate() {
            let (sl, sh) = measure_text_clamped(dw, &fmt.sub, &s.title, sw, !expanded)?;
            let row_h = sh.max(16.0);
            if idx > 0 {
                sub_h += 4.0;
            }
            sub_h += row_h;
            subs.push((sl, row_h));
        }
    }

    let chip_h = if show_parent_chip { CHIP_TOP_GAP + CHIP_H } else { 0.0 };

    Ok(MeasuredCard {
        title,
        title_h,
        notes,
        subs,
        height: (base_h + sub_h + chip_h).ceil(),
    })
}

fn draw_ring(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    cx: f32,
    cy: f32,
    ratio: f32,
    base: D2D1_COLOR_F,
    fg: D2D1_COLOR_F,
) {
    let r = 5.0;
    let e = D2D1_ELLIPSE {
        point: Vector2 { X: cx, Y: cy },
        radiusX: r,
        radiusY: r,
    };
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&base);
        dc.DrawEllipse(&e, brush, 2.0, None);
        let segs = ((ratio.clamp(0.0, 1.0) * 20.0).ceil() as usize).max(1);
        if ratio > 0.0 {
            brush.SetColor(&fg);
            for s in 0..segs {
                let a0 = -FRAC_PI_2 + TAU * ratio.clamp(0.0, 1.0) * (s as f32 / segs as f32);
                let a1 = -FRAC_PI_2 + TAU * ratio.clamp(0.0, 1.0) * ((s + 1) as f32 / segs as f32);
                dc.DrawLine(
                    Vector2 { X: cx + a0.cos() * r, Y: cy + a0.sin() * r },
                    Vector2 { X: cx + a1.cos() * r, Y: cy + a1.sin() * r },
                    brush,
                    2.0,
                    None,
                );
            }
        }
    }
}

/// Fade the cards out at the edges that hide more content. Returns the mask to
/// release after PopLayer; None means no layer was pushed.
fn push_fade(
    dc: &ID2D1DeviceContext,
    r: [f32; 4],
    top: bool,
    bottom: bool,
) -> Result<Option<ManuallyDrop<Option<ID2D1Brush>>>> {
    if !top && !bottom {
        return Ok(None);
    }
    let edge = 24.0 / (r[3] - r[1]).max(48.0);
    let alpha = |fade: bool| if fade { 0.0 } else { 1.0 };
    let stops = [(0.0, alpha(top)), (edge, 1.0), (1.0 - edge, 1.0), (1.0, alpha(bottom))]
        .map(|(position, a)| D2D1_GRADIENT_STOP { position, color: rgba(0, a) });
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: Vector2 { X: r[0], Y: r[1] },
        endPoint: Vector2 { X: r[0], Y: r[3] },
    };
    // SAFETY: dc is active; stops, props and params live for the calls.
    unsafe {
        let coll = dc.CreateGradientStopCollection(
            &stops,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_BUFFER_PRECISION_8BPC_UNORM,
            D2D1_EXTEND_MODE_CLAMP,
            D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
        )?;
        let mask: ID2D1Brush = dc.CreateLinearGradientBrush(&props, None, &coll)?.cast()?;
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: rect_f(r[0], r[1], r[2], r[3]),
            maskTransform: Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 },
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(Some(mask.clone())),
            ..Default::default()
        };
        dc.PushLayer(&params, None);
        drop(ManuallyDrop::into_inner(params.opacityBrush));
        Ok(Some(ManuallyDrop::new(Some(mask))))
    }
}

struct DrawCtx<'a> {
    dc: &'a ID2D1DeviceContext,
    dw: &'a IDWriteFactory,
    brush: &'a ID2D1SolidColorBrush,
    theme: &'static crate::theme::Theme,
    fmt: &'a Formats,
    hovered: Option<(u8, usize, usize)>,
    hover_t: f32,
    feed_rect: [f32; 4],
    arranging: bool,
    allow_drag: bool,
    is_floating: bool,
    selected: Option<&'a str>,
    enter_alpha: f32,
    editing: Option<&'a str>,
    ring_pop: Option<(f32, f32)>,
    parent_chip: Option<(f32, f32)>,
}

fn draw_card_body(
    ctx: &DrawCtx<'_>,
    i: usize,
    card: &Card,
    mc: &MeasuredCard,
    rect: [f32; 4],
    hits: &mut Vec<(u8, usize, usize, [f32; 4])>,
) -> Result<CardRects> {
    let dc = ctx.dc;
    let dw = ctx.dw;
    let brush = ctx.brush;
    let t = ctx.theme;
    let fmt = ctx.fmt;
    let hovered = ctx.hovered;
    let ht = ctx.hover_t;
    let feed_rect = ctx.feed_rect;
    let [cx0, cy0, cx1, cy1] = rect;

    let op = (if ctx.is_floating {
        0.85
    } else if ctx.arranging && card.done {
        0.50
    } else if card.done {
        0.75
    } else {
        1.0
    }) * ctx.enter_alpha
        * if ctx.editing.is_some_and(|id| id != card.id) { 0.45 } else { 1.0 };
    let ink_on = rgba(t.on_card, op);
    let is_sel = !ctx.arranging && ctx.selected == Some(card.id.as_str());
    let card_hov = if ctx.arranging {
        !card.done && matches!(hovered, Some((HIT_DRAG | HIT_SIZE, ci, _)) if ci == i)
    } else {
        matches!(
            hovered,
            Some((
                HIT_CARD | HIT_CHECK | HIT_TITLE | HIT_SUB_CHECK | HIT_SUB_TITLE
                    | HIT_DELETE | HIT_SUB_DELETE | HIT_STAR | HIT_DATE | HIT_LINK
                    | HIT_COMPLETE_PARENT,
                ci,
                _,
            )) if ci == i
        )
    };

    let rr = rrect(cx0, cy0, cx1, cy1, CARD_R);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(card.color, op));
        dc.FillRoundedRectangle(&rr, brush);
        if ctx.is_floating {
            brush.SetColor(&rgba(t.ink, 0.55));
            dc.DrawRoundedRectangle(&rr, brush, 1.5, None);
        } else if is_sel {
            brush.SetColor(&rgba(t.ink, 1.0));
            dc.DrawRoundedRectangle(&rr, brush, 2.0, None);
        } else if ctx.arranging && !card.done {
            let (c, a, w) = if card_hov {
                (mix_hex(t.ink, t.on_card, ht), 0.25 + (0.55 - 0.25) * ht, 1.0 + 0.25 * ht)
            } else {
                (t.on_card, 0.25, 1.0)
            };
            brush.SetColor(&rgba(c, a));
            dc.DrawRoundedRectangle(&rr, brush, w, None);
        } else if card_hov {
            brush.SetColor(&rgba(t.on_card, 0.16 * ht));
            dc.DrawRoundedRectangle(&rr, brush, 1.0, None);
        }
    }

    if !ctx.is_floating {
        if ctx.arranging {
            if !card.done && ctx.allow_drag {
                if let Some(hr) = clip_rect(rect, feed_rect) {
                    hits.push((HIT_DRAG, i, 0, hr));
                }
            }
        } else if let Some(hr) = clip_rect(rect, feed_rect) {
            hits.push((HIT_CARD, i, 0, hr));
        }
    }

    let live = !ctx.arranging && !ctx.is_floating;
    let buttons = live && (card_hov || is_sel);
    // returns the left edge of the pills and the clickable date area
    let draw_pills = |rx_end: f32, mid_y: f32| -> (f32, Option<[f32; 4]>) {
        let mut rx = rx_end;
        let mut date = None;
        if let Some(days) = card.days_left {
            let lbl = format!("{days}h");
            let tw = measure_text(dw, &fmt.badge, &lbl, 48.0).map(|x| x.1).unwrap_or(14.0);
            let pw = tw + 22.0;
            let px0 = rx - pw;
            let py0 = mid_y - 7.5;
            let py1 = mid_y + 7.5;
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.on_card, 0.15 * op));
                dc.FillRoundedRectangle(&rrect(px0, py0, rx, py1, 7.5), brush);
                brush.SetColor(&ink_on);
            }
            icons::draw(dc, brush, Icon::Clock, px0 + 5.0, mid_y - 5.0, 10.0);
            draw_text(dc, brush, &fmt.badge, &lbl, rect_f(px0 + 15.0, py0, rx - 4.0, py1), ink_on);
            rx = px0 - 4.0;
        }
        if !card.done {
            if let Some((ref lbl, urg)) = card.due {
                let tw = measure_text(dw, &fmt.badge, lbl, 110.0).map(|x| x.1).unwrap_or(30.0);
                let pw = tw + 12.0;
                let px0 = rx - pw;
                let py0 = mid_y - 7.5;
                let py1 = mid_y + 7.5;
                let (bg_c, fg_c) = if urg == Urgency::Overdue {
                    (rgba(0x991b1b, op), rgba(0xffffff, op))
                } else {
                    (rgba(t.on_card, 0.15 * op), ink_on)
                };
                // SAFETY: dc and brush valid.
                unsafe {
                    brush.SetColor(&bg_c);
                    dc.FillRoundedRectangle(&rrect(px0, py0, rx, py1, 7.5), brush);
                }
                draw_text(dc, brush, &fmt.badge, lbl, rect_f(px0, py0, rx, py1), fg_c);
                date = Some([px0, py0 - 2.0, rx, py1 + 2.0]);
                rx = px0 - 4.0;
            } else if buttons {
                let px0 = rx - 16.0;
                let hot = hovered == Some((HIT_DATE, i, 0));
                draw_add_date(dc, brush, t.on_card, px0 + 8.0, mid_y, hot, if is_sel { op } else { ht });
                date = Some([px0 - 2.0, mid_y - 10.0, rx + 2.0, mid_y + 10.0]);
                rx = px0 - 4.0;
            }
        }
        if !card.subs.is_empty() {
            let done_s = card.subs.iter().filter(|s| s.done).count();
            let lbl = format!("{done_s}/{}", card.subs.len());
            let tw = measure_text(dw, &fmt.badge, &lbl, 40.0).map(|x| x.1).unwrap_or(18.0);
            let pw = tw + 24.0;
            let px0 = rx - pw;
            let py0 = mid_y - 7.5;
            let py1 = mid_y + 7.5;
            let mut pop_prev = Matrix3x2::default();
            let pop_a = if let Some((pa, ps)) = ctx.ring_pop {
                // SAFETY: dc is active; restored right after drawing the pill.
                unsafe {
                    dc.GetTransform(&mut pop_prev);
                    dc.SetTransform(&scaled_around(pop_prev, ps, px0 + pw * 0.5, mid_y));
                }
                pa
            } else {
                1.0
            };
            let pop_op = op * pop_a;
            let pop_ink = rgba(t.on_card, pop_op);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.on_card, 0.14 * pop_op));
                dc.FillRoundedRectangle(&rrect(px0, py0, rx, py1, 7.5), brush);
            }
            let ratio = done_s as f32 / card.subs.len() as f32;
            draw_ring(dc, brush, px0 + 10.0, mid_y, ratio, rgba(t.on_card, 0.22 * pop_op), pop_ink);
            draw_text(dc, brush, &fmt.badge, &lbl, rect_f(px0 + 16.0, py0, rx - 3.0, py1), pop_ink);
            if ctx.ring_pop.is_some() {
                // SAFETY: restores the transform saved above.
                unsafe { dc.SetTransform(&pop_prev) };
            }
            rx = px0 - 4.0;
        }
        (rx, date.filter(|_| live))
    };

    let (sub_top, edit_rect) = if card.is_note {
        let lx = cx0 + 12.0;
        let rx = cx1 - 12.0 - note_meta_right_reserve(card.done, ctx.arranging);
        let chk_cx = lx + 8.0;
        let chk_cy = cy0 + 8.0 + 8.0;
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, if card.done { op } else { 0.20 * op }));
            dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: chk_cx, Y: chk_cy },
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                brush,
            );
        }
        if card.done {
            // SAFETY: brush valid.
            unsafe { brush.SetColor(&rgba(0xffffff, op)) };
            icons::draw(dc, brush, Icon::Check, chk_cx - 5.0, chk_cy - 5.0, 10.0);
        }
        if !ctx.arranging && !ctx.is_floating {
            if let Some(hr) = clip_rect(min_hit_box(chk_cx, chk_cy, 16.0), feed_rect) {
                hits.push((HIT_CHECK, i, 0, hr));
            }
        }

        let up = card.label.to_uppercase();
        let (lbl_rx, date) = draw_pills(rx, chk_cy);
        if let Some(hr) = date.and_then(|r| clip_rect(r, feed_rect)) {
            hits.push((HIT_DATE, i, 0, hr));
        }
        draw_text(
            dc,
            brush,
            &fmt.label_note,
            &up,
            rect_f(lx + 22.0, cy0 + 8.0, lbl_rx.max(lx + 24.0), cy0 + 24.0),
            rgba(t.on_card, 0.75 * op),
        );

        let ty = cy0 + 28.0;
        draw_layout(dc, brush, &mc.title, card.title.encode_utf16().count(), lx, ty, ink_on, card.done)?;
        let mut cur_y = ty + mc.title_h;
        let mut link_rects = Vec::new();
        if let Some((ref nl, nh)) = mc.notes {
            cur_y += 2.0;
            if live {
                link_rects = mark_links(nl, &card.notes, lx, cur_y, nh)?;
            }
            draw_layout(
                dc,
                brush,
                nl,
                card.notes.encode_utf16().count(),
                lx,
                cur_y,
                rgba(t.on_card, 0.90 * op),
                card.done,
            )?;
            cur_y += nh;
        }
        let edit_rx = if mc.notes.is_some() { cx1 - 12.0 } else { rx };
        let er = [lx, ty, edit_rx, cur_y];
        if !ctx.arranging && !ctx.is_floating {
            if let Some(hr) = clip_rect(er, feed_rect) {
                hits.push((HIT_TITLE, i, 0, hr));
            }
        }
        // after the title area, so the link wins the click
        for (k, r) in link_rects {
            if let Some(hr) = clip_rect(r, feed_rect) {
                hits.push((HIT_LINK, i, k, hr));
            }
        }
        (cur_y, er)
    } else {
        let lx = cx0 + 10.0;
        let rx = cx1 - 10.0;
        let chk_cx = lx + 7.0;
        let chk_cy = cy0 + 10.0 + 7.0;
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, if card.done { op } else { 0.20 * op }));
            dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: chk_cx, Y: chk_cy },
                    radiusX: 7.0,
                    radiusY: 7.0,
                },
                brush,
            );
        }
        if card.done {
            // SAFETY: brush valid.
            unsafe { brush.SetColor(&rgba(0xffffff, op)) };
            icons::draw(dc, brush, Icon::Check, chk_cx - 4.0, chk_cy - 4.0, 8.0);
        }
        if !ctx.arranging && !ctx.is_floating {
            if let Some(hr) = clip_rect(min_hit_box(chk_cx, chk_cy, 14.0), feed_rect) {
                hits.push((HIT_CHECK, i, 0, hr));
            }
        }

        let tx = lx + 22.0;
        let ty = cy0 + 8.0;
        let trx = rx - todo_right_reserve(card.done, ctx.arranging);
        draw_layout(dc, brush, &mc.title, card.title.encode_utf16().count(), tx, ty, ink_on, card.done)?;
        let mut cur_y = ty + mc.title_h;
        let mut link_rects = Vec::new();
        if let Some((ref nl, nh)) = mc.notes {
            cur_y += 2.0;
            if live {
                link_rects = mark_links(nl, &card.notes, tx, cur_y, nh)?;
            }
            draw_layout(
                dc,
                brush,
                nl,
                card.notes.encode_utf16().count(),
                tx,
                cur_y,
                rgba(t.on_card, 0.80 * op),
                card.done,
            )?;
            cur_y += nh;
        }
        let er = [tx, ty, trx, cur_y];
        if !ctx.arranging && !ctx.is_floating {
            if let Some(hr) = clip_rect(er, feed_rect) {
                hits.push((HIT_TITLE, i, 0, hr));
            }
        }

        for (k, r) in link_rects {
            if let Some(hr) = clip_rect(r, feed_rect) {
                hits.push((HIT_LINK, i, k, hr));
            }
        }

        let fy_mid = cy1 - 8.0 - 8.0;
        let (lbl_rx, date) = draw_pills(rx, fy_mid);
        if let Some(hr) = date.and_then(|r| clip_rect(r, feed_rect)) {
            hits.push((HIT_DATE, i, 0, hr));
        }
        let up = card.label.to_uppercase();
        draw_text(
            dc,
            brush,
            &fmt.label_todo,
            &up,
            rect_f(lx + 20.0, fy_mid - 8.0, lbl_rx.max(lx + 22.0), fy_mid + 8.0),
            rgba(t.on_card, 0.75 * op),
        );
        (cur_y.max(ty + 16.0), er)
    };

    let lx = cx0 + if card.is_note { 12.0 } else { 10.0 };
    let rx = cx1 - if card.is_note { 12.0 } else { 10.0 };
    let mut next_sub_y = sub_top + 12.0;
    if !card.subs.is_empty() {
        let div_sy = sub_top + 6.0;
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, 0.10 * op));
            dc.FillRectangle(&rect_f(lx, div_sy, rx, div_sy + 1.0), brush);
        }
        let mut sy = div_sy + 6.0;
        let chip_reserve = if ctx.parent_chip.is_some() { CHIP_TOP_GAP + CHIP_H } else { 0.0 };
        let sub_bottom = if card.is_note { cy1 - 8.0 - chip_reserve } else { cy1 - 30.0 - chip_reserve };
        let avail_h = (sub_bottom - sy).max(0.0);
        let sub_rx = rx - sub_right_reserve(ctx.arranging);
        let row_heights: Vec<f32> = mc.subs.iter().map(|(_, h)| *h).collect();
        let (shown, hidden) = view::fit_subtasks(&row_heights, avail_h, view::SUB_ROW_GAP, view::SUB_MORE_H);
        for (si, sub) in card.subs.iter().enumerate().take(shown) {
            let (ref sl, sh) = mc.subs[si];
            let scx = lx + 6.0;
            let scy = sy + 8.0;
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.on_card, if sub.done { op } else { 0.18 * op }));
                dc.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: Vector2 { X: scx, Y: scy },
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    brush,
                );
            }
            if sub.done {
                // SAFETY: brush valid.
                unsafe { brush.SetColor(&rgba(0xffffff, op)) };
                icons::draw(dc, brush, Icon::Check, scx - 4.0, scy - 4.0, 8.0);
            }
            if !ctx.arranging && !ctx.is_floating {
                if let Some(hr) = clip_rect(min_hit_box(scx, scy, 12.0), feed_rect) {
                    hits.push((HIT_SUB_CHECK, i, si, hr));
                }
            }
            let stx = lx + 18.0;
            let sop = if sub.done { 0.75 * op } else { op };
            draw_layout(dc, brush, sl, sub.title.encode_utf16().count(), stx, sy + 1.0, rgba(t.on_card, sop), sub.done)?;
            if !ctx.arranging && !ctx.is_floating {
                if let Some(hr) = clip_rect([stx, sy, sub_rx, sy + sh], feed_rect) {
                    hits.push((HIT_SUB_TITLE, i, si, hr));
                }
                let sub_hov = matches!(
                    hovered,
                    Some((HIT_SUB_CHECK | HIT_SUB_TITLE | HIT_SUB_DELETE, ci, s_idx))
                        if ci == i && s_idx == si
                );
                if sub_hov {
                    let bx = rx - 7.0;
                    let by = sy + 8.0;
                    let del_hov = hovered == Some((HIT_SUB_DELETE, i, si));
                    let fill_a = (if del_hov { 0.72 + (0.92 - 0.72) * ht } else { 0.72 }) * ht;
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, fill_a));
                        dc.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: Vector2 { X: bx, Y: by },
                                radiusX: 7.0,
                                radiusY: 7.0,
                            },
                            brush,
                        );
                    }
                    draw_text(
                        dc,
                        brush,
                        &fmt.btn_x,
                        "×",
                        rect_f(bx - 7.0, by - 8.0, bx + 7.0, by + 7.0),
                        rgba(0xffffff, ht),
                    );
                    if let Some(hr) = clip_rect(min_hit_box(bx, by, 14.0), feed_rect) {
                        hits.push((HIT_SUB_DELETE, i, si, hr));
                    }
                }
            }
            sy += sh + view::SUB_ROW_GAP;
        }
        if hidden > 0 && (shown > 0 || avail_h >= view::SUB_MORE_H) {
            let lbl = format!("+{hidden} lagi");
            // 0.82 alpha of on_card (0x1e1f22) keeps contrast >= 4.5:1 across all card shades.
            draw_text(
                dc,
                brush,
                &fmt.sub_more,
                &lbl,
                rect_f(lx + 18.0, sy, rx, sy + view::SUB_MORE_H),
                rgba(t.on_card, 0.82 * op),
            );
            sy += view::SUB_MORE_H;
        }
        next_sub_y = sy;
    }

    if let Some((chip_dy, chip_a)) = ctx.parent_chip {
        let lbl = "Selesaikan induk?";
        let tw = measure_text(dw, &fmt.badge, lbl, 160.0).map(|x| x.1).unwrap_or(72.0);
        let pw = tw + 24.0;
        let px1 = rx;
        let px0 = (px1 - pw).max(lx);
        let py0 = next_sub_y + 2.0 + chip_dy;
        let py1 = py0 + CHIP_H;
        let ca = chip_a * op;
        let chip_hov = live && hovered == Some((HIT_COMPLETE_PARENT, i, 0));
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, (if chip_hov { 0.90 } else { 1.0 }) * ca));
            dc.FillRoundedRectangle(&rrect(px0, py0, px1, py1, CHIP_H * 0.5), brush);
            brush.SetColor(&rgba(0xecece8, ca));
        }
        icons::draw(dc, brush, Icon::Check, px0 + 7.0, py0 + (CHIP_H - 9.0) * 0.5, 9.0);
        draw_text(
            dc,
            brush,
            &fmt.badge,
            lbl,
            rect_f(px0 + 17.0, py0, px1 - 6.0, py1),
            rgba(0xecece8, ca),
        );
        if live {
            if let Some(hr) = clip_rect([px0, py0, px1, py1], feed_rect) {
                hits.push((HIT_COMPLETE_PARENT, i, 0, hr));
            }
        }
    }

    if ctx.arranging && !card.done {
        // Registered after HIT_DRAG so clicking the size pill does not start a drag.
        let bx1 = cx1 - 6.0;
        let bx0 = bx1 - SIZE_BTN_W;
        let by0 = cy0 + 6.0;
        let by1 = by0 + SIZE_BTN_H;
        let size_hov = !ctx.is_floating && hovered == Some((HIT_SIZE, i, 0));
        let lbl = format!("{}x{}", card.col_span, card.row_span);
        let base_a = 0.88 * op;
        let fill_a = if size_hov { base_a + (1.0 - base_a) * ht } else { base_a };
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, fill_a));
            dc.FillRoundedRectangle(&rrect(bx0, by0, bx1, by1, SIZE_BTN_H * 0.5), brush);
        }
        draw_text(
            dc,
            brush,
            &fmt.size_pill,
            &lbl,
            rect_f(bx0, by0, bx1, by1),
            rgba(0xffffff, 1.0),
        );
        if !ctx.is_floating {
            if let Some(hr) = clip_rect([bx0, by0, bx1, by1], feed_rect) {
                hits.push((HIT_SIZE, i, 0, hr));
            }
        }
    } else if !ctx.arranging && !ctx.is_floating && (card_hov || is_sel) {
        let btn_op = if is_sel { 1.0 } else { ht };
        let btn_cy = cy0 + 6.0 + 10.0;
        // the star holds the corner of an open card
        let bx = if card.done { cx1 - 15.0 } else { cx1 - 38.0 };
        let del_hov = hovered == Some((HIT_DELETE, i, 0));
        let del_a = (if del_hov { 0.86 + (1.0 - 0.86) * ht } else { 0.86 }) * btn_op;
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, del_a));
            dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: bx, Y: btn_cy },
                    radiusX: 9.0,
                    radiusY: 9.0,
                },
                brush,
            );
        }
        draw_text(
            dc,
            brush,
            &fmt.btn_x,
            "×",
            rect_f(bx - 9.0, btn_cy - 10.0, bx + 9.0, btn_cy + 9.0),
            rgba(0xffffff, btn_op),
        );
        if let Some(hr) = clip_rect(min_hit_box(bx, btn_cy, 18.0), feed_rect) {
            hits.push((HIT_DELETE, i, 0, hr));
        }
    }

    // in the free corner above the check box, clear of the title and the buttons
    if card.failed {
        // SAFETY: dc and brush valid.
        unsafe {
            // cards are pale in both themes, so the light theme's red is the readable one
            brush.SetColor(&rgba(crate::theme::LIGHT.st_stuck, ctx.enter_alpha));
            dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx0 + 6.0, Y: cy0 + 6.0 }, radiusX: 3.0, radiusY: 3.0 }, brush);
        }
    }

    // last, so its hit wins over the title under it
    if !card.done && !ctx.arranging && (card.starred || buttons) {
        let sx = cx1 - 6.0 - 10.0;
        let sy = cy0 + 6.0 + 10.0;
        let star_hov = live && hovered == Some((HIT_STAR, i, 0));
        let a = if card.starred || is_sel { op } else { ht };
        let (bg_a, fg) = if card.starred || star_hov { (a, 0xf4d18c) } else { (0.18 * a, t.on_card) };
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.on_card, bg_a));
            dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: sx, Y: sy },
                    radiusX: 9.0,
                    radiusY: 9.0,
                },
                brush,
            );
            brush.SetColor(&rgba(fg, a));
        }
        icons::draw(dc, brush, Icon::Star, sx - 5.0, sy - 5.0, 10.0);
        if !ctx.is_floating {
            if let Some(hr) = clip_rect(min_hit_box(sx, sy, 18.0), feed_rect) {
                hits.push((HIT_STAR, i, 0, hr));
            }
        }
    }

    Ok(CardRects {
        edit: edit_rect,
        next_sub: [lx + 18.0, next_sub_y, rx, next_sub_y + SUB_EDIT_H],
    })
}

impl Feature for Cards {
    fn data_changed(&mut self, data: &Shared) {
        self.animate = data.animate;
        self.height_cache.clear();
        if self.last_tab.is_none() {
            self.last_tab = Some(data.active.clone());
        }
        self.in_completed = data.active == "completed";
        if self.in_completed {
            self.arranging = false;
            self.drag = None;
        }
        let prev_idx = self.selected_index();
        let visible_done: HashSet<String> = if data.active == "completed" {
            HashSet::new()
        } else {
            self.cards
                .iter()
                .filter(|c| c.done)
                .map(|c| c.id.clone())
                .collect()
        };
        self.cards = view::rebuild_cards(data, &visible_done);
        // `changed` stays the same across local edits: ring each sync result once
        if data.changed != self.seen_changed {
            self.seen_changed = data.changed.clone();
            self.rings.extend(data.changed.iter().map(|id| (id.clone(), None)));
        }
        if self.seen_initialized {
            if self.animate {
                let now = Instant::now();
                for c in &self.cards {
                    if !self.seen_ids.contains(&c.id) && !data.settled.contains(&c.id) {
                        if c.id.starts_with("tmp-add-") {
                            self.reveal = Some(c.id.clone());
                        }
                        self.enter_anims.insert(
                            c.id.clone(),
                            EnterAnim {
                                start: now,
                                delay: 0.0,
                                duration: SYNC_ENTER_SECS,
                            },
                        );
                    }
                }
            }
        } else {
            self.seen_initialized = true;
        }
        for t in &data.cache.tasks {
            self.seen_ids.insert(t.id.clone());
        }
        if let Some(id) = self.selected.as_deref() {
            if !self.cards.iter().any(|c| c.id == id) {
                self.selected = prev_idx
                    .filter(|_| !self.cards.is_empty())
                    .map(|idx| self.cards[idx.min(self.cards.len() - 1)].id.clone());
            }
        }
        self.skeleton_since = None;
        if let Some((ref pid, _)) = self.prompt_parent {
            let valid = !self.in_completed
                && self.cards.iter().any(|c| {
                    c.id == *pid && !c.done && !c.subs.is_empty() && c.subs.iter().all(|s| s.done)
                });
            if !valid {
                self.prompt_parent = None;
            }
        }
    }

    fn tab_changed(&mut self, data: &Shared) {
        self.animate = data.animate;
        self.height_cache.clear();
        let prev_idx = self
            .last_tab
            .as_deref()
            .and_then(|id| data.tabs.iter().position(|t| t.id == id));
        let next_idx = data.tabs.iter().position(|t| t.id == data.active);
        self.tab_anim = match (data.animate, prev_idx, next_idx) {
            (true, Some(p), Some(n)) if p != n => {
                Some((Instant::now(), if n > p { 1.0 } else { -1.0 }))
            }
            _ => None,
        };
        self.last_tab = Some(data.active.clone());
        self.in_completed = data.active == "completed";
        if self.in_completed {
            self.arranging = false;
        }
        self.drag = None;
        self.confirm_clear = None;
        self.scroll.snap(0.0);
        self.selected = None;
        self.prev_rects.clear();
        self.anims.clear();
        self.enter_anims.clear();
        self.skip_anim = true;
        self.all_done_start = None;
        self.ring_pops.clear();
        self.prompt_parent = None;
        self.cards = view::rebuild_cards(data, &HashSet::new());
    }

    fn task_changed(&mut self, change: &TaskChange) {
        self.height_cache.clear();
        let now = Instant::now();
        let was_open_card = change.done == Some(true)
            && self.cards.iter().any(|c| c.id == change.task_id && !c.done);
        let sub_done_parent = (change.done == Some(true)).then(|| {
            self.cards.iter().find_map(|c| {
                c.subs.iter().find(|s| s.id == change.task_id && !s.done)?;
                let done_before = c.subs.iter().filter(|x| x.done).count();
                Some((c.id.clone(), done_before + 1 == c.subs.len(), !c.done))
            })
        }).flatten();
        if change.done == Some(false) {
            if let Some((pid, _)) = self.prompt_parent.as_ref() {
                let clear = self.cards.iter().any(|c| {
                    c.id == *pid && c.subs.iter().any(|s| s.id == change.task_id)
                });
                if clear {
                    self.prompt_parent = None;
                }
            }
        }
        view::apply_task_change(&mut self.cards, change);
        if was_open_card {
            if self.prompt_parent.as_ref().is_some_and(|(id, _)| id == &change.task_id) {
                self.prompt_parent = None;
            }
            if !self.in_completed
                && self.animate
                && !self.cards.is_empty()
                && self.cards.iter().all(|c| c.done)
            {
                self.all_done_start = Some(now);
            }
        }
        if let Some((parent_id, all_subs_done, parent_open)) = sub_done_parent {
            if self.animate {
                self.ring_pops.insert(parent_id.clone(), now);
            }
            if all_subs_done && parent_open && !self.in_completed {
                self.prompt_parent = Some((parent_id, now));
            }
        }
    }

    fn show_task(&mut self, task_id: &str, _data: &Shared) {
        // the rects still belong to the previous tab, so scrolling waits for the next draw
        self.pending_show = Some(task_id.to_owned());
        self.rings.insert(task_id.to_owned(), None);
    }

    fn clicks_through(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.normal && !d.moved)
    }

    fn carrying(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.normal && d.moved)
    }

    fn panel_opened(&mut self) {
        self.arranging = false;
        self.drag = None;
        self.confirm_clear = None;
        self.all_done_start = None;
        if self.prompt_parent.take().is_some() {
            self.height_cache.clear();
        }
        self.enter_anims.clear();
        if !self.animate {
            return;
        }
        let now = Instant::now();
        for (i, c) in self.cards.iter().enumerate() {
            self.enter_anims.insert(
                c.id.clone(),
                EnterAnim {
                    start: now,
                    delay: enter_delay_secs(i),
                    duration: OPEN_ENTER_SECS,
                },
            );
        }
    }

    fn desired_height(&self) -> Option<f32> {
        self.desired_h
    }

    fn animating(&self) -> bool {
        let now = Instant::now();
        let tab_active = self
            .tab_anim
            .is_some_and(|(s, _)| now.saturating_duration_since(s).as_secs_f32() < TAB_ANIM_SECS);
        let enter_active = self
            .enter_anims
            .values()
            .any(|a| now.saturating_duration_since(a.start).as_secs_f32() < a.delay + a.duration);
        let all_done_active = self
            .all_done_start
            .is_some_and(|s| now.saturating_duration_since(s).as_secs_f32() < ALL_DONE_SECS);
        let ring_pop_active = self
            .ring_pops
            .values()
            .any(|&s| now.saturating_duration_since(s).as_secs_f32() < RING_POP_SECS);
        let skeleton_active = self.animate
            && !self.seen_initialized
            && self
                .skeleton_since
                .is_some_and(|s| now.saturating_duration_since(s).as_secs_f32() < SKELETON_MAX_SECS);
        // `draw` drops expired rings, so these end; a still question or chip waits for `expires`
        self.scroll.moving()
            || !self.rings.is_empty()
            || (self.animate && self.prompt_parent.as_ref().is_some_and(|(_, s)| now.saturating_duration_since(*s).as_secs_f32() < CHIP_FADE_SECS))
            || all_done_active
            || ring_pop_active
            || skeleton_active
            || (self.arranging && self.animate && self.arrange_since.is_some_and(|s| s.elapsed().as_secs_f32() < WIGGLE_FOR_SECS))
            || tab_active
            || enter_active
            || self
                .anims
                .values()
                .any(|a| now.saturating_duration_since(a.start).as_secs_f32() < ANIM_SECS)
    }

    fn expires(&self) -> Option<Instant> {
        let now = Instant::now();
        let confirm = self.confirm_clear.map(|s| s + Duration::from_secs_f32(CONFIRM_SECS));
        let chip = self.prompt_parent.as_ref().map(|(_, s)| *s + Duration::from_secs_f32(CHIP_SHOW_SECS));
        // past ones are gone at the next draw; reporting them would re-arm the timer forever
        confirm.into_iter().chain(chip).filter(|&at| at > now).min()
    }

    fn start_arrange(&mut self) {
        if self.in_completed {
            return;
        }
        self.arranging = true;
        self.arrange_since = Some(Instant::now());
        self.selected = None;
        self.drag = None;
    }

    fn holds_open(&self) -> bool {
        self.arranging || self.carrying()
    }

    fn press(&mut self, hit: Hit, x: f32, y: f32, data: &Shared) -> bool {
        self.press_at = (x, y);
        // outside arrange mode only the card body drags: buttons and text keep their click
        // text is most of a card, so it drags too; a press that never moves stays a click
        let body = matches!(hit.kind, HIT_CARD | HIT_TITLE | HIT_SUB_TITLE | HIT_LINK);
        let normal = !self.arranging && data.active != "completed" && body;
        let arrange = self.arranging && data.active != "completed" && hit.kind == HIT_DRAG;
        if !(normal || arrange) {
            return false;
        }
        let Some(card) = self.cards.get(hit.a) else {
            return false;
        };
        if card.done || card.id.starts_with("tmp-add-") {
            return false;
        }
        let Some(&rect) = self.card_rects.get(hit.a) else {
            return false;
        };
        let order: Vec<String> = self.cards.iter().map(|c| c.id.clone()).collect();
        let card_win_y = self.feed[1] + rect[1] - self.scroll.pos;
        self.drag = Some(DragState {
            id: card.id.clone(),
            grab_dx: rect[0] - x,
            grab_dy: card_win_y - y,
            ptr_x: x,
            ptr_y: y,
            preview_order: order.clone(),
            start_order: order,
            press_x: x,
            press_y: y,
            moved: arrange,
            normal,
            reorder: data.active != "completed",
        });
        true
    }

    fn drag(&mut self, x: f32, y: f32) -> bool {
        let Some(ref mut drag) = self.drag else {
            return false;
        };
        drag.ptr_x = x;
        drag.ptr_y = y;
        if !drag.moved {
            if (x - drag.press_x).hypot(y - drag.press_y) <= DRAG_SLOP {
                return false;
            }
            drag.moved = true;
        }
        if !drag.reorder || y < self.feed[1] || y > self.feed[3] {
            return true;
        }
        let cx = x;
        let cy = y - self.feed[1] + self.scroll.pos;
        let target_id = self
            .cards
            .iter()
            .enumerate()
            .find(|(i, c)| {
                c.id != drag.id
                    && !c.done
                    && self
                        .card_rects
                        .get(*i)
                        .is_some_and(|r| cx >= r[0] && cx <= r[2] && cy >= r[1] && cy <= r[3])
            })
            .map(|(_, c)| c.id.clone());
        if let Some(target) = target_id {
            let next = view::reorder_ids(&drag.preview_order, &drag.id, &target);
            if next != drag.preview_order {
                drag.preview_order = next;
            }
        }
        true
    }

    fn release(&mut self, x: f32, y: f32, data: &Shared) -> Option<Action> {
        let drag = self.drag.take()?;
        if drag.normal {
            let a = self.cards.iter().position(|c| c.id == drag.id)?;
            // still a click: `main` delivers it
            if !drag.moved {
                return None;
            }
            let f = self.feed;
            if x < f[0] || x > f[2] || y < f[1] || y > f[3] {
                let c = &self.cards[a];
                return Some(Action::DropCard { project_id: c.project_id.clone(), task_id: c.id.clone() });
            }
        }
        if data.active == "completed" || drag.preview_order == drag.start_order {
            return None;
        }
        Some(Action::SetOrder(drag.preview_order))
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let fmt = Formats::new(f)?;
        let dc = f.dc;
        let dw = f.dw;
        let brush = &f.brush;
        let t = f.theme;
        let hovered = f.hovered();
        let ht = f.hover_t.clamp(0.0, 1.0);

        self.animate = data.animate;
        self.in_completed = data.active == "completed";
        if self.in_completed {
            self.arranging = false;
            self.drag = None;
        }
        let arranging = self.arranging && !self.in_completed;
        let allow_drag = arranging;

        let feed_top = f.top;
        let feed_bot = f.bottom;
        let inner_w = f.x1 - f.x0;
        let gx0 = f.x0 + FEED_PAD_X;
        let grid_w = inner_w - FEED_PAD_X * 2.0;
        let col_w = (grid_w - GAP) * 0.5;
        let bar_space = if arranging || self.in_completed { ARRANGE_BAR_H + ARRANGE_BAR_GAP } else { 0.0 };
        let feed_rect = [f.x0, feed_top + FEED_PAD_TOP + bar_space, f.x1, feed_bot - FEED_PAD_BOT];
        self.feed = feed_rect;
        self.view_h = (feed_rect[3] - feed_rect[1]).max(0.0);
        let view_h = (feed_bot - feed_top - bar_space).max(0.0);

        let scale = f.scale.max(1.0);
        let snap_px = |v: f32| (v * scale).round() / scale;
        let grid_w_bits = grid_w.to_bits();
        let scale_bits = scale.to_bits();
        if grid_w_bits != self.cache_grid_w
            || scale_bits != self.cache_scale
            || arranging != self.cache_arranging
        {
            self.height_cache.clear();
            self.cache_grid_w = grid_w_bits;
            self.cache_scale = scale_bits;
            self.cache_arranging = arranging;
        }

        let mut done_btn_rect: Option<[f32; 4]> = None;
        if arranging {
            let bx0 = gx0;
            let bx1 = gx0 + grid_w;
            let by0 = feed_top + 6.0;
            let by1 = by0 + ARRANGE_BAR_H;
            let rr = rrect(bx0, by0, bx1, by1, 8.0);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.surface, 1.0));
                dc.FillRoundedRectangle(&rr, brush);
                brush.SetColor(&rgba(t.hairline.0, t.hairline.1));
                dc.DrawRoundedRectangle(&rr, brush, 1.0, None);
            }
            let btn_w = 56.0;
            let sbx1 = bx1 - 4.0;
            let sbx0 = sbx1 - btn_w;
            let sby0 = by0 + 4.0;
            let sby1 = by1 - 4.0;
            let btn_hov = hovered == Some((HIT_ARRANGE_DONE, 0, 0));
            draw_text(
                dc,
                brush,
                &fmt.bar_label,
                "Atur Tata Letak",
                rect_f(bx0 + 10.0, by0, sbx0 - 6.0, by1),
                rgba(t.ink, 1.0),
            );
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.ink, if btn_hov { 1.0 - 0.15 * ht } else { 1.0 }));
                dc.FillRoundedRectangle(&rrect(sbx0, sby0, sbx1, sby1, 6.0), brush);
            }
            draw_text(
                dc,
                brush,
                &fmt.bar_btn,
                "Selesai",
                rect_f(sbx0, sby0, sbx1, sby1),
                rgba(t.canvas, 1.0),
            );
            done_btn_rect = Some([sbx0, sby0, sbx1, sby1]);
        }

        let now = Instant::now();

        let mut clear_btn_rect: Option<[f32; 4]> = None;
        if self.confirm_clear.is_some_and(|s| now.saturating_duration_since(s).as_secs_f32() >= CONFIRM_SECS) {
            self.confirm_clear = None;
        }
        if self.in_completed {
            let (by0, by1) = (feed_top + 6.0, feed_top + 6.0 + ARRANGE_BAR_H);
            let asking = self.confirm_clear.is_some();
            let label = if asking { "Yakin hapus semua?" } else { "Bersihkan Semua" };
            let enabled = !self.cards.is_empty();
            let bx1 = gx0 + grid_w - 4.0;
            let bx0 = bx1 - measure_text(dw, &fmt.bar_btn, label, 200.0)?.1.ceil() - 16.0;
            let hov = enabled && hovered == Some((HIT_CLEAR, 0, 0));
            let red = asking || hov;
            let a = if enabled { 1.0 } else { 0.45 };
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.surface, 1.0));
                dc.FillRoundedRectangle(&rrect(gx0, by0, gx0 + grid_w, by1, 8.0), brush);
                brush.SetColor(&rgba(if red { 0xb91c1c } else { t.surface_strong }, a));
                dc.FillRoundedRectangle(&rrect(bx0, by0 + 4.0, bx1, by1 - 4.0, 10.0), brush);
            }
            draw_text(
                dc,
                brush,
                &fmt.bar_label,
                "Auto-hapus 7 hari setelah selesai",
                rect_f(gx0 + 10.0, by0, bx0 - 6.0, by1),
                rgba(t.muted, 1.0),
            );
            draw_text(
                dc,
                brush,
                &fmt.bar_btn,
                label,
                rect_f(bx0, by0 + 4.0, bx1, by1 - 4.0),
                rgba(if red { 0xffffff } else { t.ink }, a),
            );
            clear_btn_rect = enabled.then_some([bx0, by0 + 4.0, bx1, by1 - 4.0]);
        }

        for start in self.rings.values_mut() {
            start.get_or_insert(now);
        }
        self.rings.retain(|_, s| s.is_some_and(|s| now.saturating_duration_since(s).as_secs_f32() < RING_SECS));
        if !data.animate {
            self.all_done_start = None;
            self.ring_pops.clear();
        } else {
            if self
                .all_done_start
                .is_some_and(|s| now.saturating_duration_since(s).as_secs_f32() >= ALL_DONE_SECS)
            {
                self.all_done_start = None;
            }
            self.ring_pops
                .retain(|_, &mut s| now.saturating_duration_since(s).as_secs_f32() < RING_POP_SECS);
        }
        if self
            .prompt_parent
            .as_ref()
            .is_some_and(|(_, s)| now.saturating_duration_since(*s).as_secs_f32() >= CHIP_SHOW_SECS)
        {
            self.prompt_parent = None;
            self.height_cache.clear();
        }
        let show_skeleton = !self.seen_initialized && !data.needs_login;
        if show_skeleton {
            self.skeleton_since.get_or_insert(now);
        } else {
            self.skeleton_since = None;
        }

        let wiggle = match self.arrange_since {
            Some(s) if arranging && data.animate && s.elapsed().as_secs_f32() < WIGGLE_FOR_SECS => {
                -WIGGLE_DEG * (PI * now.saturating_duration_since(s).as_secs_f32() / WIGGLE_SECS).cos()
            }
            _ => 0.0,
        };

        let cur_scroll = if data.animate {
            self.scroll.step(now)
        } else {
            let p = self.scroll.target();
            self.scroll.snap(p);
            p
        };
        let live_ids: HashSet<&str> = self.cards.iter().map(|c| c.id.as_str()).collect();
        if !data.animate || self.skip_anim {
            self.anims.clear();
            if !data.animate {
                self.enter_anims.clear();
            }
        } else {
            self.anims.retain(|id, a| {
                live_ids.contains(id.as_str())
                    && now.saturating_duration_since(a.start).as_secs_f32() < ANIM_SECS
            });
            self.enter_anims.retain(|id, a| {
                live_ids.contains(id.as_str())
                    && now.saturating_duration_since(a.start).as_secs_f32() < a.delay + a.duration
            });
        }

        let (tab_dx, tab_op) = if let Some((start, dir)) = self.tab_anim {
            let raw = now.saturating_duration_since(start).as_secs_f32() / TAB_ANIM_SECS;
            if !data.animate || arranging || self.drag.is_some() || raw >= 1.0 {
                self.tab_anim = None;
                (0.0, 1.0)
            } else {
                let p = view::ease_out_cubic(raw);
                (dir * TAB_SLIDE_PX * (1.0 - p), p)
            }
        } else {
            (0.0, 1.0)
        };
        let tab_layer_on = tab_op < 0.999;

        // SAFETY: balanced by PopAxisAlignedClip below.
        unsafe {
            dc.PushAxisAlignedClip(
                &rect_f(feed_rect[0], feed_rect[1], feed_rect[2], feed_rect[3]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }

        let mut prev_xform = Matrix3x2::default();
        if tab_layer_on {
            // SAFETY: dc is active; params lives for the call and PopLayer balances below.
            unsafe {
                let params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect_f(feed_rect[0], feed_rect[1], feed_rect[2], feed_rect[3]),
                    maskTransform: Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 },
                    opacity: tab_op,
                    opacityBrush: ManuallyDrop::new(None),
                    ..Default::default()
                };
                dc.PushLayer(&params, None);
            }
        }
        if tab_dx != 0.0 {
            // SAFETY: dc is active; balanced by SetTransform(&prev_xform) below.
            unsafe {
                dc.GetTransform(&mut prev_xform);
                let shifted = Matrix3x2 {
                    M31: prev_xform.M31 + tab_dx * prev_xform.M11,
                    M32: prev_xform.M32 + tab_dx * prev_xform.M12,
                    ..prev_xform
                };
                dc.SetTransform(&shifted);
            }
        }

        let mut content_max_scroll = 0.0_f32;
        let mut desired_h: Option<f32> = None;
        let mut hits: Vec<(u8, usize, usize, [f32; 4])> = Vec::new();
        let mut card_rects: Vec<[f32; 4]> = vec![[0.0; 4]; self.cards.len()];
        let mut edit_rects: Vec<Option<CardRects>> = vec![None; self.cards.len()];
        let mut faded = None;
        // drawn after the clip is gone, so a carried card can travel over the tabs
        let mut floating: Option<(usize, MeasuredCard, f32, f32)> = None;

        let feed_res = (|| -> Result<()> {
            if show_skeleton {
                let elapsed = self
                    .skeleton_since
                    .map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f32());
                let pa = skeleton_alpha(elapsed, data.animate);
                let surf = rgba(t.surface, pa);
                let bar = rgba(t.surface_strong, pa);
                let y0 = feed_rect[1];
                let total_h = 240.0 + FEED_PAD_TOP + FEED_PAD_BOT;
                desired_h = Some(compute_desired_height(data.panel_h, view_h, total_h));
                // status pill
                // SAFETY: dc and brush valid.
                unsafe {
                    brush.SetColor(&rgba(t.canvas, 0.85));
                    dc.FillRoundedRectangle(&rrect(gx0, y0, gx0 + 102.0, y0 + 18.0, 9.0), brush);
                }
                draw_text(
                    dc,
                    brush,
                    &fmt.bar_label,
                    "Memuat tugas...",
                    rect_f(gx0 + 8.0, y0, gx0 + 98.0, y0 + 18.0),
                    rgba(t.muted, 1.0),
                );
                let c1 = y0 + 24.0;
                // SAFETY: dc and brush valid.
                unsafe {
                    // full-width note skeleton
                    brush.SetColor(&surf);
                    dc.FillRoundedRectangle(&rrect(gx0, c1, gx0 + grid_w, c1 + 72.0, CARD_R), brush);
                    brush.SetColor(&bar);
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: gx0 + 18.0, Y: c1 + 16.0 }, radiusX: 8.0, radiusY: 8.0 }, brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 32.0, c1 + 11.0, gx0 + 96.0, c1 + 21.0, 5.0), brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 10.0, c1 + 30.0, gx0 + grid_w * 0.75, c1 + 42.0, 6.0), brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 10.0, c1 + 48.0, gx0 + grid_w - 10.0, c1 + 56.0, 4.0), brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 10.0, c1 + 60.0, gx0 + grid_w * 0.83, c1 + 68.0, 4.0), brush);

                    // two half-width todo skeletons
                    let c2 = c1 + 78.0;
                    for col in 0..2 {
                        let sx = gx0 + col as f32 * (col_w + GAP);
                        brush.SetColor(&surf);
                        dc.FillRoundedRectangle(&rrect(sx, c2, sx + col_w, c2 + 60.0, CARD_R), brush);
                        brush.SetColor(&bar);
                        dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: sx + 17.0, Y: c2 + 16.0 }, radiusX: 7.0, radiusY: 7.0 }, brush);
                        dc.FillRoundedRectangle(&rrect(sx + 30.0, c2 + 11.0, sx + col_w - 10.0, c2 + 21.0, 5.0), brush);
                        dc.FillRoundedRectangle(&rrect(sx + 30.0, c2 + 26.0, sx + 30.0 + (col_w - 40.0) * 0.66, c2 + 35.0, 4.5), brush);
                        dc.FillRoundedRectangle(&rrect(sx + 30.0, c2 + 44.0, sx + 78.0, c2 + 52.0, 4.0), brush);
                        dc.FillRoundedRectangle(&rrect(sx + col_w - 50.0, c2 + 43.0, sx + col_w - 10.0, c2 + 53.0, 5.0), brush);
                    }

                    // bottom full-width skeleton
                    let c3 = c2 + 66.0;
                    brush.SetColor(&surf);
                    dc.FillRoundedRectangle(&rrect(gx0, c3, gx0 + grid_w, c3 + 64.0, CARD_R), brush);
                    brush.SetColor(&bar);
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: gx0 + 18.0, Y: c3 + 16.0 }, radiusX: 8.0, radiusY: 8.0 }, brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 32.0, c3 + 11.0, gx0 + 112.0, c3 + 21.0, 5.0), brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 10.0, c3 + 30.0, gx0 + grid_w * 0.66, c3 + 42.0, 6.0), brush);
                    dc.FillRoundedRectangle(&rrect(gx0 + 10.0, c3 + 48.0, gx0 + grid_w * 0.80, c3 + 56.0, 4.0), brush);
                }
                return Ok(());
            }
            if self.cards.is_empty() {
                let ey = feed_rect[1];
                let eh = if data.active == "completed" { 52.0 } else { EMPTY_H };
                let total_h = eh + FEED_PAD_TOP + FEED_PAD_BOT;
                desired_h = Some(compute_desired_height(data.panel_h, view_h, total_h));
                let box_rr = rrect(gx0, ey, gx0 + grid_w, ey + eh, CARD_R);
                // SAFETY: dc and brush valid.
                unsafe {
                    brush.SetColor(&rgba(t.surface, 1.0));
                    dc.FillRoundedRectangle(&box_rr, brush);
                }
                if data.active == "completed" {
                    draw_text(
                        dc,
                        brush,
                        &fmt.empty_sub,
                        "Belum ada catatan atau tugas selesai.",
                        rect_f(gx0 + 12.0, ey, gx0 + grid_w - 12.0, ey + eh),
                        rgba(t.muted, 1.0),
                    );
                } else {
                    let title = if data.done_today > 0 {
                        "Semua beres"
                    } else {
                        "Belum ada tugas aktif"
                    };
                    let sub = if data.done_today > 0 {
                        format!("{} selesai hari ini", data.done_today)
                    } else {
                        "Belum ada tugas selesai hari ini".to_string()
                    };
                    draw_empty_icon(dc, brush, t, gx0 + grid_w * 0.5 - 22.0, ey + 16.0);
                    draw_text(
                        dc,
                        brush,
                        &fmt.empty_title,
                        title,
                        rect_f(gx0 + 12.0, ey + 66.0, gx0 + grid_w - 12.0, ey + 84.0),
                        rgba(t.ink, 1.0),
                    );
                    draw_text(
                        dc,
                        brush,
                        &fmt.empty_sub,
                        &sub,
                        rect_f(gx0 + 12.0, ey + 86.0, gx0 + grid_w - 12.0, ey + 102.0),
                        rgba(t.muted, 1.0),
                    );
                    draw_text(
                        dc,
                        brush,
                        &fmt.empty_sub,
                        "Tekan N untuk menambah task",
                        rect_f(gx0 + 12.0, ey + 108.0, gx0 + grid_w - 12.0, ey + 124.0),
                        rgba(t.ink, 1.0),
                    );
                }
                return Ok(());
            }

            // Build display order: live drag preview order when dragging, else natural order.
            let order_indices: Vec<usize> = if let Some(ref d) = self.drag {
                let mut seen = vec![false; self.cards.len()];
                let mut out = Vec::with_capacity(self.cards.len());
                for id in &d.preview_order {
                    if let Some(idx) = self.cards.iter().position(|c| &c.id == id) {
                        if !seen[idx] {
                            seen[idx] = true;
                            out.push(idx);
                        }
                    }
                }
                for (idx, used) in seen.into_iter().enumerate() {
                    if !used {
                        out.push(idx);
                    }
                }
                out
            } else {
                (0..self.cards.len()).collect()
            };

            // CSS-grid 2-column placement using cached heights; text layouts are built only for visible cards.
            let mut occ: Vec<[bool; 2]> = Vec::new();
            let mut places: Vec<(usize, usize, usize, usize, usize, f32)> =
                Vec::with_capacity(self.cards.len());
            let mut measured: Vec<Option<MeasuredCard>> = (0..self.cards.len()).map(|_| None).collect();
            let mut num_rows = 0usize;

            for &card_idx in &order_indices {
                let card = &self.cards[card_idx];
                let cs = usize::from(card.col_span.clamp(1, 2));
                let rs = usize::from(card.row_span.clamp(1, 2));
                let cw = if cs == 2 { grid_w } else { col_w };
                let cache_key = (card.id.clone(), cw.to_bits());
                let card_h = if let Some(&h) = self.height_cache.get(&cache_key) {
                    h
                } else {
                    let exp = self.expanded.contains(&card.id);
                    let show_chip = self.prompt_parent.as_ref().is_some_and(|(id, _)| id == &card.id);
                    let mc = measure_card(dw, &fmt, card, cw, arranging, exp, show_chip)?;
                    let h = mc.height;
                    self.height_cache.insert(cache_key, h);
                    measured[card_idx] = Some(mc);
                    h
                };

                let mut found = (0, 0);
                'search: for r in 0..=occ.len() + 2 {
                    while occ.len() < r + rs {
                        occ.push([false, false]);
                    }
                    for c in 0..=(2 - cs) {
                        let free = (r..r + rs).all(|rr| (c..c + cs).all(|cc| !occ[rr][cc]));
                        if free {
                            found = (r, c);
                            break 'search;
                        }
                    }
                }
                for rr in found.0..found.0 + rs {
                    for cc in found.1..found.1 + cs {
                        occ[rr][cc] = true;
                    }
                }
                num_rows = num_rows.max(found.0 + rs);
                places.push((card_idx, found.0, found.1, cs, rs, card_h));
            }

            let mut row_h = vec![0.0_f32; num_rows];
            let mut single_heights = Vec::new();
            for (_, r, _, _, rs, h) in &places {
                if *rs == 1 {
                    row_h[*r] = row_h[*r].max(*h);
                    single_heights.push(*h);
                }
            }
            let min_span2 = view::row_unit(&single_heights) * 2.0 + GAP;
            for (_, r, _, _, rs, h) in &places {
                if *rs == 2 {
                    let target_h = if self.in_completed { *h } else { h.max(min_span2) };
                    let cur = row_h[*r] + GAP + row_h[*r + 1];
                    if cur < target_h {
                        row_h[*r + 1] += target_h - cur;
                    }
                }
            }
            let mut row_y = vec![0.0_f32; num_rows];
            let mut acc = 0.0;
            for i in 0..num_rows {
                row_y[i] = acc;
                acc += row_h[i] + GAP;
            }
            let total_h = (acc - GAP).max(0.0) + FEED_PAD_TOP + FEED_PAD_BOT;
            desired_h = Some(compute_desired_height(data.panel_h, view_h, total_h));
            content_max_scroll = (total_h - view_h).max(0.0);
            let clamped_scroll = cur_scroll.clamp(0.0, content_max_scroll);
            let draw_scroll = snap_px(clamped_scroll);

            let ctx = DrawCtx {
                dc,
                dw,
                brush,
                theme: t,
                fmt: &fmt,
                hovered,
                hover_t: ht,
                feed_rect,
                arranging,
                allow_drag,
                is_floating: false,
                selected: self.selected.as_deref(),
                enter_alpha: 1.0,
                editing: data.editing_task.as_deref(),
                ring_pop: None,
                parent_chip: None,
            };

            faded = push_fade(dc, feed_rect, draw_scroll > 0.5, draw_scroll < content_max_scroll - 0.5)?;
            for (card_idx, r, c, cs, rs, _) in &places {
                let i = *card_idx;
                let card = &self.cards[i];
                let tx0 = gx0 + (*c as f32) * (col_w + GAP);
                let tw = if *cs == 2 { grid_w } else { col_w };
                let th = if *rs == 2 {
                    row_h[*r] + GAP + row_h[*r + 1]
                } else {
                    row_h[*r]
                };
                let target = [tx0, row_y[*r], tx0 + tw, row_y[*r] + th];
                card_rects[i] = target;

                let is_dragged = self.drag.as_ref().is_some_and(|d| d.moved && d.id == card.id);
                let draw_c = if data.animate && !self.skip_anim && !is_dragged {
                    let cur_vis = target[1] + feed_rect[1] - draw_scroll <= feed_rect[3]
                        && target[3] + feed_rect[1] - draw_scroll >= feed_rect[1];
                    if let Some(prev) = self.prev_rects.get(&card.id).copied() {
                        let prev_vis = prev[1] + feed_rect[1] - draw_scroll <= feed_rect[3]
                            && prev[3] + feed_rect[1] - draw_scroll >= feed_rect[1];
                        if view::rect_moved(prev, target) && (cur_vis || prev_vis) {
                            let from = self
                                .anims
                                .get(&card.id)
                                .map(|a| {
                                    let p = now.saturating_duration_since(a.start).as_secs_f32() / ANIM_SECS;
                                    view::lerp_rect(a.from, a.to, p)
                                })
                                .unwrap_or(prev);
                            self.anims.insert(
                                card.id.clone(),
                                CardAnim { from, to: target, start: now },
                            );
                        }
                    }
                    self.prev_rects.insert(card.id.clone(), target);
                    if let Some(a) = self.anims.get(&card.id) {
                        let p = now.saturating_duration_since(a.start).as_secs_f32() / ANIM_SECS;
                        if p < 1.0 {
                            view::lerp_rect(a.from, a.to, p)
                        } else {
                            target
                        }
                    } else {
                        target
                    }
                } else {
                    self.prev_rects.insert(card.id.clone(), target);
                    target
                };

                let (enter_dy, enter_alpha) = if data.animate && !is_dragged {
                    self.enter_anims
                        .get(&card.id)
                        .map(|a| {
                            let elapsed = now.saturating_duration_since(a.start).as_secs_f32();
                            enter_progress(elapsed, a.delay, a.duration)
                        })
                        .unwrap_or((0.0, 1.0))
                } else {
                    (0.0, 1.0)
                };

                let wy0 = snap_px(feed_rect[1] + draw_c[1] - draw_scroll + enter_dy);
                let wh = draw_c[3] - draw_c[1];
                let win_rect = [draw_c[0], wy0, draw_c[2], wy0 + wh];

                if is_dragged {
                    // Draw slot placeholder; the dragged card itself floats on top after the fade layer.
                    let ph = rrect(win_rect[0], win_rect[1], win_rect[2], win_rect[3], CARD_R);
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, 0.08));
                        dc.FillRoundedRectangle(&ph, brush);
                        brush.SetColor(&rgba(t.ink, 0.25));
                        dc.DrawRoundedRectangle(&ph, brush, 1.0, None);
                    }
                    let mc = match measured[i].take() {
                        Some(m) => m,
                        None => {
                            let show_chip = self.prompt_parent.as_ref().is_some_and(|(id, _)| id == &card.id);
                            measure_card(dw, &fmt, card, tw, arranging, self.expanded.contains(&card.id), show_chip)?
                        }
                    };
                    floating = Some((i, mc, tw, th));
                    continue;
                }

                if win_rect[3] < feed_rect[1] || win_rect[1] > feed_rect[3] || enter_alpha <= 0.001 {
                    continue;
                }

                let show_chip = !arranging && self.prompt_parent.as_ref().is_some_and(|(id, _)| id == &card.id);
                let mc = match measured[i].take() {
                    Some(m) => m,
                    None => measure_card(dw, &fmt, card, tw, arranging, self.expanded.contains(&card.id), show_chip)?,
                };
                let ring_pop = if data.animate {
                    self.ring_pops
                        .get(&card.id)
                        .and_then(|&s| ring_pop_frame(now.saturating_duration_since(s).as_secs_f32()))
                } else {
                    None
                };
                let parent_chip = show_chip.then(|| {
                    let elapsed = self
                        .prompt_parent
                        .as_ref()
                        .map_or(CHIP_FADE_SECS, |(_, s)| now.saturating_duration_since(*s).as_secs_f32());
                    chip_fade_frame(elapsed, data.animate)
                });
                let card_ctx = DrawCtx { enter_alpha, ring_pop, parent_chip, ..ctx };
                let mut upright = Matrix3x2::default();
                let angle = if card.done { 0.0 } else { wiggle };
                if angle != 0.0 {
                    let (cx, cy) = ((win_rect[0] + win_rect[2]) * 0.5, (win_rect[1] + win_rect[3]) * 0.5);
                    // SAFETY: dc is active; restored right after the card.
                    unsafe {
                        dc.GetTransform(&mut upright);
                        dc.SetTransform(&rotated(upright, angle, cx, cy));
                    }
                }
                let drawn = draw_card_body(&card_ctx, i, card, &mc, win_rect, &mut hits);
                if angle != 0.0 {
                    // SAFETY: restores the transform saved above, even on Err.
                    unsafe { dc.SetTransform(&upright) };
                }
                edit_rects[i] = Some(drawn?);

                let ring = std::iter::once(card.id.as_str())
                    .chain(card.subs.iter().map(|s| s.id.as_str()))
                    .filter_map(|id| self.rings.get(id).copied().flatten())
                    .max();
                if let Some(start) = ring {
                    let raw = now.saturating_duration_since(start).as_secs_f32() / RING_SECS;
                    let a = if data.animate { 1.0 - ease_out(raw) } else { 1.0 };
                    let rr = rrect(win_rect[0] + 1.0, win_rect[1] + 1.0, win_rect[2] - 1.0, win_rect[3] - 1.0, CARD_R - 1.0);
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, a));
                        dc.DrawRoundedRectangle(&rr, brush, 2.0, None);
                    }
                }
            }

            if let Some(mask) = faded.take() {
                // SAFETY: balances PushLayer in push_fade.
                unsafe { dc.PopLayer() };
                drop(ManuallyDrop::into_inner(mask));
            }

            Ok(())
        })();

        if let Some(mask) = faded {
            // SAFETY: balances the PushLayer in push_fade, even on early Err.
            unsafe { dc.PopLayer() };
            drop(ManuallyDrop::into_inner(mask));
        }
        if tab_dx != 0.0 {
            // SAFETY: restores transform saved before feed_res, even on early Err.
            unsafe { dc.SetTransform(&prev_xform) };
        }
        if tab_layer_on {
            // SAFETY: balances tab PushLayer above, even on early Err.
            unsafe { dc.PopLayer() };
        }
        // SAFETY: balances PushAxisAlignedClip above even on early Err.
        unsafe { dc.PopAxisAlignedClip() };
        feed_res?;

        if let (Some((i, mc, fw, fh)), Some(d)) = (floating, &self.drag) {
            let fx0 = d.ptr_x + d.grab_dx;
            let fy0 = d.ptr_y + d.grab_dy;
            let outside = d.normal && (d.ptr_y < feed_rect[1] || d.ptr_y > feed_rect[3]);
            let float_ctx = DrawCtx {
                dc,
                dw,
                brush,
                theme: t,
                fmt: &fmt,
                hovered,
                hover_t: ht,
                feed_rect,
                arranging,
                allow_drag,
                is_floating: true,
                selected: None,
                // see-through over the tabs, so the drop highlight stays visible
                enter_alpha: if outside { 0.6 } else { 1.0 },
                editing: data.editing_task.as_deref(),
                ring_pop: None,
                parent_chip: None,
            };
            draw_card_body(&float_ctx, i, &self.cards[i], &mc, [fx0, fy0, fx0 + fw, fy0 + fh], &mut hits)?;
        }

        if let Some((all_op, all_s)) = data.animate.then_some(self.all_done_start).flatten().and_then(|s| {
            all_done_frame(now.saturating_duration_since(s).as_secs_f32())
        }) {
            let cx = (feed_rect[0] + feed_rect[2]) * 0.5;
            let cy = (feed_rect[1] + feed_rect[3]) * 0.5;
            let mut prev = Matrix3x2::default();
            // SAFETY: dc and brush valid; transform restored right after drawing.
            unsafe {
                dc.GetTransform(&mut prev);
                dc.SetTransform(&scaled_around(prev, all_s, cx, cy));
                brush.SetColor(&rgba(t.st_ok, 0.20 * all_op));
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 32.0, radiusY: 32.0 }, brush);
                brush.SetColor(&rgba(t.st_ok, all_op));
            }
            icons::draw(dc, brush, Icon::Check, cx - 20.0, cy - 20.0, 40.0);
            // SAFETY: restores the transform saved above.
            unsafe { dc.SetTransform(&prev) };
        }

        self.prev_rects.retain(|id, _| live_ids.contains(id.as_str()));
        self.skip_anim = false;
        self.max_scroll = content_max_scroll;
        if let Some(id) = self.reveal.take() {
            if let Some(r) = self.cards.iter().position(|c| c.id == id).and_then(|i| card_rects.get(i)) {
                let view_h = self.feed[3] - self.feed[1];
                if r[1] < self.scroll.pos || r[3] > self.scroll.pos + view_h {
                    self.scroll.to((r[1] - FEED_PAD_TOP).clamp(0.0, content_max_scroll));
                }
            }
        }
        if self.scroll.target() > content_max_scroll {
            self.scroll.to(content_max_scroll);
        }
        if self.scroll.pos > content_max_scroll {
            self.scroll.snap(content_max_scroll);
        }
        if desired_h.is_some() {
            self.desired_h = desired_h;
        }
        self.card_rects = card_rects;
        self.edit_rects = edit_rects;
        if let Some(id) = self.pending_show.take() {
            let found = self.cards.iter().position(|c| c.id == id || c.subs.iter().any(|s| s.id == id));
            if let Some(&r) = found.and_then(|i| self.card_rects.get(i)) {
                self.scroll_into_view(r);
            }
        }
        if let Some(btn_r) = done_btn_rect {
            f.hit(HIT_ARRANGE_DONE, 0, 0, btn_r);
        }
        if let Some(btn_r) = clear_btn_rect {
            f.hit(HIT_CLEAR, 0, 0, btn_r);
        }
        self.sub_rects.clear();
        for (kind, a, b, rect) in hits {
            if kind == HIT_SUB_TITLE {
                self.sub_rects.push((a, b, rect));
            }
            f.hit(kind, a, b, rect);
            let tip = match kind {
                HIT_DELETE => Some("Hapus"),
                HIT_SUB_DELETE => Some("Hapus subtask"),
                HIT_COMPLETE_PARENT => Some("Tandai tugas induk selesai"),
                HIT_SIZE => Some("Ubah ukuran"),
                HIT_STAR => self.cards.get(a).map(|c| {
                    if c.starred { "Lepas dari Fokus hari ini" } else { "Sematkan ke Fokus hari ini" }
                }),
                HIT_DATE => self.cards.get(a).map(|c| {
                    if c.due.is_some() { "Ubah tanggal" } else { "Tambah tanggal" }
                }),
                HIT_LINK => self.cards.get(a).and_then(|c| links::parse_links(&c.notes).get(b).map(|l| {
                    if l.2.starts_with("http") { "Buka tautan" } else { "Tampilkan di Explorer" }
                })),
                HIT_CHECK => self.cards.get(a).map(|c| {
                    if c.done { "Kembalikan" } else { "Tandai selesai" }
                }),
                _ => None,
            };
            if let Some(text) = tip {
                f.tip(text);
            }
        }
        Ok(())
    }

    fn click(&mut self, hit: Hit, rect: [f32; 4], data: &Shared) -> Option<Action> {
        if hit.kind == HIT_ARRANGE_DONE {
            self.arranging = false;
            self.drag = None;
            return None;
        }
        // an unsaved card has no temporary id the app can act on yet
        if hit.kind != HIT_CLEAR && self.unsaved(hit.a) {
            return None;
        }
        if self.arranging {
            if hit.kind == HIT_SIZE {
                let c = self.cards.get(hit.a)?;
                if c.done || data.active == "completed" {
                    return None;
                }
                return Some(Action::SetLayout {
                    tab: data.active.clone(),
                    task_id: c.id.clone(),
                    layout: Some(view::next_layout_preset(c.col_span, c.row_span)),
                });
            }
            return None;
        }
        let last = self.last_click.take();
        match hit.kind {
            HIT_CARD | HIT_TITLE | HIT_SUB_TITLE => self.body_click(hit, rect, last, data.panel_y),
            HIT_CLEAR => {
                let now = Instant::now();
                match self.confirm_clear.take() {
                    // a double click must not confirm its own question
                    Some(s) if now.saturating_duration_since(s).as_secs_f32() < 0.5 => {
                        self.confirm_clear = Some(s);
                        None
                    }
                    Some(s) if now.saturating_duration_since(s).as_secs_f32() < CONFIRM_SECS => {
                        Some(Action::ClearCompleted)
                    }
                    _ => {
                        self.confirm_clear = Some(now);
                        None
                    }
                }
            }
            HIT_STAR => {
                let c = self.cards.get(hit.a)?;
                let open = |id: &str| data.cache.tasks.iter().any(|t| t.id == id && !t.completed);
                Some(Action::SetStarred(toggle_star(&data.cache.starred_task_ids, &c.id, open)))
            }
            HIT_DATE => {
                let c = self.cards.get(hit.a)?;
                Some(Action::PickDate {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                    current: data.cache.tasks.iter().find(|t| t.id == c.id).and_then(|t| t.due_date.clone()),
                })
            }
            HIT_LINK => {
                let c = self.cards.get(hit.a)?;
                let target = links::parse_links(&c.notes).get(hit.b)?.2;
                Some(Action::OpenUrl(target.to_owned()))
            }
            HIT_CHECK => {
                let c = self.cards.get(hit.a)?;
                Some(Action::SetDone {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                    done: !c.done,
                })
            }
            HIT_SUB_CHECK => {
                let c = self.cards.get(hit.a)?;
                let s = c.subs.get(hit.b)?;
                Some(Action::SetDone {
                    project_id: c.project_id.clone(),
                    task_id: s.id.clone(),
                    done: !s.done,
                })
            }
            HIT_DELETE => {
                let c = self.cards.get(hit.a)?;
                Some(Action::Delete {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                })
            }
            HIT_COMPLETE_PARENT => {
                let c = self.cards.get(hit.a)?;
                self.prompt_parent = None;
                self.height_cache.clear();
                (!c.done).then(|| Action::SetDone {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                    done: true,
                })
            }
            HIT_SUB_DELETE => {
                let c = self.cards.get(hit.a)?;
                let s = c.subs.get(hit.b)?;
                Some(Action::Delete {
                    project_id: c.project_id.clone(),
                    task_id: s.id.clone(),
                })
            }
            _ => None,
        }
    }

    fn context(&mut self, hit: Hit, data: &Shared) -> Option<Action> {
        // the clear button belongs to no card
        if self.arranging || hit.kind == HIT_CLEAR || self.unsaved(hit.a) {
            return None;
        }
        let c = self.cards.get(hit.a)?;
        let rects = self.edit_rects.get(hit.a).copied().flatten()?;
        let size = data
            .cache
            .card_layouts
            .get(&data.active)
            .and_then(|m| m.get(&c.id))
            .map(|l| (l.col_span, l.row_span));
        let add_subtask = (!c.done).then(|| EditRequest {
            target: EditTarget::NewSubtask {
                project_id: c.project_id.clone(),
                parent_id: c.id.clone(),
            },
            text: String::new(),
            rect: clamp_rect_y(rects.next_sub, self.feed),
            // lighter than the card, or the empty input is invisible
            color: mix_hex(c.color, 0xffffff, 0.65),
            display: false,
            size: 10.5,
        });
        Some(Action::Menu(MenuRequest {
            project_id: c.project_id.clone(),
            task_id: c.id.clone(),
            done: c.done,
            copy: view::card_copy_text(c),
            edit: card_edit_request(c, clamp_rect_y(rects.edit, self.feed)),
            add_subtask,
            size,
            file: data.file.as_ref().map(|f| (f.id.clone(), f.name.clone())),
            app: crate::system::last_app_link(),
            title: data.cache.tasks.iter().find(|t| t.id == c.id).map_or_else(String::new, |t| t.title.clone()),
            linked: data.cache.task_files.contains_key(&c.id) || data.cache.task_apps.contains_key(&c.id),
        }))
    }

    fn key(&mut self, key: Key, data: &Shared) -> Option<Option<Action>> {
        if self.arranging {
            return match key {
                Key::Escape => {
                    self.arranging = false;
                    self.drag = None;
                    Some(None)
                }
                _ => Some(None),
            };
        }
        if matches!(key, Key::Space | Key::Enter | Key::Delete) && self.selected_index().is_some_and(|i| self.unsaved(i)) {
            return Some(None);
        }
        match key {
            Key::Menu => {
                let idx = self.selected_index()?;
                // a card scrolled out of sight has no rects yet: bring it back first
                if self.edit_rects.get(idx).copied().flatten().is_none() {
                    if let Some(&r) = self.card_rects.get(idx) {
                        self.scroll_into_view(r);
                    }
                }
                Some(self.context(Hit { owner: 0, kind: HIT_CARD, a: idx, b: 0 }, data))
            }
            Key::Star => {
                let idx = self.selected_index()?;
                // a finished card has no star button either
                if self.cards[idx].done {
                    return Some(None);
                }
                Some(self.click(Hit { owner: 0, kind: HIT_STAR, a: idx, b: 0 }, [0.0; 4], data))
            }
            Key::Escape if self.carrying() => {
                self.drag = None;
                Some(None)
            }
            Key::Escape => None,
            Key::Left | Key::Right | Key::Up | Key::Down => {
                if self.cards.is_empty() {
                    return None;
                }
                let next_idx = match self.selected_index() {
                    Some(cur) => navigate_card(&self.card_rects, cur, key),
                    None => self
                        .card_rects
                        .iter()
                        .position(|r| r[3] > self.scroll.pos && r[1] < self.scroll.pos + self.view_h)
                        .or(Some(0)),
                };
                if let Some(idx) = next_idx {
                    if let Some(c) = self.cards.get(idx) {
                        self.selected = Some(c.id.clone());
                    }
                    if let Some(&r) = self.card_rects.get(idx) {
                        self.scroll_into_view(r);
                    }
                }
                Some(None)
            }
            Key::Space => {
                let c = self.cards.get(self.selected_index()?)?;
                Some(Some(Action::SetDone {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                    done: !c.done,
                }))
            }
            Key::Enter => {
                let idx = self.selected_index()?;
                let c = &self.cards[idx];
                match self.edit_rects.get(idx).copied().flatten() {
                    Some(rects) => Some(Some(Action::Edit(card_edit_request(
                        c,
                        clamp_rect_y(rects.edit, self.feed),
                    )))),
                    None => {
                        if let Some(&r) = self.card_rects.get(idx) {
                            self.scroll_into_view(r);
                        }
                        Some(None)
                    }
                }
            }
            Key::Delete => {
                let c = self.cards.get(self.selected_index()?)?;
                Some(Some(Action::Delete {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                }))
            }
        }
    }

    fn wheel(&mut self, y: f32, notches: f32, horizontal: bool) -> Option<bool> {
        if horizontal || y < self.feed[1] - FEED_PAD_TOP || y > self.feed[3] + FEED_PAD_BOT {
            return None;
        }
        let delta = -notches * WHEEL_STEP;
        if !self.animate || notches.abs() < 1.0 {
            let prev = self.scroll.pos;
            let next = (self.scroll.target() + delta).clamp(0.0, self.max_scroll);
            self.scroll.snap(next);
            return Some(next != prev);
        }
        let prev_target = self.scroll.target();
        self.scroll.add(delta, self.max_scroll);
        Some(self.scroll.target() != prev_target || self.scroll.moving())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_delay_and_progress() {
        assert!((enter_delay_secs(0) - 0.0).abs() < 1e-6);
        assert!((enter_delay_secs(1) - 0.014).abs() < 1e-6);
        assert!((enter_delay_secs(4) - 0.056).abs() < 1e-6);
        assert!((enter_delay_secs(5) - 0.056).abs() < 1e-6);

        assert_eq!(enter_progress(0.0, 0.02, 0.16), (6.0, 0.0));
        assert_eq!(enter_progress(0.01, 0.02, 0.16), (6.0, 0.0));
        let (dy, a) = enter_progress(0.10, 0.02, 0.16);
        // halfway through 160ms: ease_out(0.5) = 0.875
        assert!((a - 0.875).abs() < 1e-4);
        assert!((dy - 0.75).abs() < 1e-4);
        assert_eq!(enter_progress(0.20, 0.02, 0.16), (0.0, 1.0));
    }

    #[test]
    fn desired_height_is_stable() {
        // Overhead = 210, content = 300 -> desired = 514 regardless of current panel_h
        assert_eq!(compute_desired_height(700.0, 490.0, 300.0), 514.0);
        assert_eq!(compute_desired_height(514.0, 304.0, 300.0), 514.0);
        // Empty completed box (52 + 16 + 6 = 74)
        assert_eq!(compute_desired_height(700.0, 490.0, 74.0), 288.0);
    }

    #[test]
    fn wheel_bounds_and_smooth() {
        let mut cards = Cards::default();
        cards.feed = [0.0, 100.0, 300.0, 400.0];
        cards.max_scroll = 500.0;
        cards.animate = true;

        // Outside feed[1]-16 .. feed[3]+6 -> None
        assert_eq!(cards.wheel(83.9, -1.0, false), None);
        assert_eq!(cards.wheel(406.1, -1.0, false), None);
        assert_eq!(cards.wheel(200.0, -1.0, true), None);

        // Full notch animates smoothly by 100 DIP
        assert_eq!(cards.wheel(200.0, -1.0, false), Some(true));
        assert_eq!(cards.scroll.target(), 100.0);
        assert!(cards.scroll.moving());
        assert!(cards.animating());

        // Fractional notch snaps directly
        assert_eq!(cards.wheel(200.0, -0.5, false), Some(true));
        assert_eq!(cards.scroll.pos, 150.0);
        assert!(!cards.scroll.moving());
    }

    #[test]
    fn navigate_2col_and_span() {
        // [0] left top, [1] right top, [2] full-width below
        let rects = [
            [0.0, 0.0, 100.0, 50.0],
            [106.0, 0.0, 206.0, 50.0],
            [0.0, 56.0, 206.0, 106.0],
        ];
        assert_eq!(navigate_card(&rects, 0, Key::Right), Some(1));
        assert_eq!(navigate_card(&rects, 0, Key::Left), None);
        assert_eq!(navigate_card(&rects, 1, Key::Left), Some(0));
        assert_eq!(navigate_card(&rects, 0, Key::Down), Some(2));
        assert_eq!(navigate_card(&rects, 1, Key::Down), Some(2));
        assert_eq!(navigate_card(&rects, 2, Key::Left), None);
        assert_eq!(navigate_card(&rects, 2, Key::Right), None);
        assert_eq!(navigate_card(&rects, 2, Key::Up), Some(0));
        assert_eq!(navigate_card(&rects, 2, Key::Down), None);
    }

    #[test]
    fn navigate_tall_neighbor() {
        // [0] left top, [1] right spanning 2 rows, [2] left bottom
        let rects = [
            [0.0, 0.0, 100.0, 50.0],
            [106.0, 0.0, 206.0, 106.0],
            [0.0, 56.0, 100.0, 106.0],
        ];
        assert_eq!(navigate_card(&rects, 0, Key::Right), Some(1));
        assert_eq!(navigate_card(&rects, 2, Key::Right), Some(1));
        assert_eq!(navigate_card(&rects, 0, Key::Down), Some(2));
        assert_eq!(navigate_card(&rects, 2, Key::Up), Some(0));
        assert_eq!(navigate_card(&rects, 1, Key::Left), Some(0));
    }

    #[test]
    fn clamp_rect_preserves_height() {
        let feed = [10.0, 100.0, 300.0, 200.0];
        // Inside feed
        assert_eq!(clamp_rect_y([20.0, 120.0, 150.0, 140.0], feed), [20.0, 120.0, 150.0, 140.0]);
        // Above feed
        assert_eq!(clamp_rect_y([20.0, 80.0, 150.0, 100.0], feed), [20.0, 100.0, 150.0, 120.0]);
        // Below feed
        assert_eq!(clamp_rect_y([20.0, 190.0, 150.0, 210.0], feed), [20.0, 180.0, 150.0, 200.0]);
        // Taller than feed: pin to top, keep height
        assert_eq!(clamp_rect_y([20.0, 80.0, 150.0, 230.0], feed), [20.0, 100.0, 150.0, 250.0]);
    }

    fn sample_shared() -> Shared {
        use see_core::models::{AppCache, CardLayout, Project, TaskItem};
        let mut cache = AppCache::default();
        cache.projects = vec![Project { id: "p1".into(), title: "Kerja".into() }];
        cache.tasks = vec![
            TaskItem {
                id: "t1".into(),
                project_id: "p1".into(),
                title: "Satu".into(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
            TaskItem {
                id: "t2".into(),
                project_id: "p1".into(),
                title: "Dua".into(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
        ];
        cache.card_layouts.insert(
            "all".into(),
            HashMap::from([("t1".into(), CardLayout { col_span: 2, row_span: 1 })]),
        );
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        d
    }

    #[test]
    fn context_includes_saved_size() {
        let d = sample_shared();
        let mut cards = Cards::default();
        cards.data_changed(&d);
        cards.edit_rects = vec![
            Some(CardRects { edit: [0.0, 0.0, 10.0, 10.0], next_sub: [0.0, 10.0, 10.0, 20.0] }),
            Some(CardRects { edit: [0.0, 0.0, 10.0, 10.0], next_sub: [0.0, 10.0, 10.0, 20.0] }),
        ];
        let hit0 = Hit { owner: 0, kind: HIT_CARD, a: 0, b: 0 };
        let hit1 = Hit { owner: 0, kind: HIT_CARD, a: 1, b: 0 };
        match cards.context(hit0, &d) {
            Some(Action::Menu(m)) => assert_eq!(m.size, Some((2, 1))),
            _ => panic!("expected menu action"),
        }
        match cards.context(hit1, &d) {
            Some(Action::Menu(m)) => assert_eq!(m.size, None),
            _ => panic!("expected menu action"),
        }
    }

    #[test]
    fn one_click_expands_two_edit() {
        let mut d = sample_shared();
        d.cache.tasks[0].notes = Some("isi".into());
        d.cache.tasks[0].due_date = Some("2026-12-30".into());
        let mut cards = Cards::default();
        cards.data_changed(&d);
        cards.feed = [0.0, 100.0, 300.0, 500.0];
        let a = cards.cards.iter().position(|c| c.id == "t1").unwrap();
        let title = Hit { owner: 0, kind: HIT_TITLE, a, b: 0 };
        let body = Hit { owner: 0, kind: HIT_CARD, a, b: 0 };
        let rect = [10.0, 110.0, 100.0, 130.0];

        assert!(cards.click(title, rect, &d).is_none());
        assert!(cards.expanded.contains("t1"));
        // the second click may land beside the text once the card has opened
        assert!(matches!(cards.click(body, rect, &d), Some(Action::Edit(_))));
        assert!(cards.expanded.contains("t1"));

        // too slow: two single clicks
        assert!(cards.click(title, rect, &d).is_none());
        cards.last_click.as_mut().unwrap().at -= Duration::from_secs(6);
        assert!(cards.click(title, rect, &d).is_none());
        // elsewhere on the card: two single clicks
        cards.press_at = (80.0, 0.0);
        assert!(cards.click(title, rect, &d).is_none());
        // the body alone never edits
        cards.press_at = (0.0, 80.0);
        assert!(cards.click(body, rect, &d).is_none());
        assert!(cards.click(body, rect, &d).is_none());
    }

    #[test]
    fn keyboard_menu_and_star() {
        let d = sample_shared();
        let mut cards = Cards::default();
        cards.data_changed(&d);
        assert!(cards.key(Key::Star, &d).is_none());
        cards.selected = Some("t1".into());
        assert!(matches!(cards.key(Key::Star, &d), Some(Some(Action::SetStarred(ids))) if ids == ["t1"]));
        cards.edit_rects = vec![Some(CardRects { edit: [0.0; 4], next_sub: [0.0; 4] }); 2];
        assert!(matches!(cards.key(Key::Menu, &d), Some(Some(Action::Menu(m))) if m.task_id == "t1"));
    }

    #[test]
    fn star_toggle_caps_at_three() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let cur = ids(&["a", "b", "gone", "c"]);
        let open = |id: &str| id != "gone";
        assert_eq!(toggle_star(&cur, "d", open), ids(&["b", "c", "d"]));
        assert_eq!(toggle_star(&cur, "b", open), ids(&["a", "c"]));
    }

    #[test]
    fn normal_press_clicks_or_drags() {
        let d = sample_shared();
        let mut cards = Cards::default();
        cards.data_changed(&d);
        cards.feed = [0.0, 100.0, 300.0, 500.0];
        cards.card_rects = vec![[10.0, 0.0, 140.0, 60.0], [150.0, 0.0, 280.0, 60.0]];
        let body = Hit { owner: 0, kind: HIT_CARD, a: 0, b: 0 };

        // inside the slop it stays a click
        assert!(cards.press(body, 50.0, 120.0, &d));
        assert!(!cards.drag(53.0, 123.0));
        assert!(!cards.carrying());
        assert!(cards.release(53.0, 123.0, &d).is_none());

        // released above the list: offered to the tabs
        assert!(cards.press(body, 50.0, 120.0, &d));
        assert!(cards.drag(50.0, 40.0));
        assert!(cards.carrying() && cards.holds_open());
        assert!(matches!(cards.release(50.0, 40.0, &d), Some(Action::DropCard { task_id, .. }) if task_id == "t1"));
        assert!(!cards.carrying());

        // the check box is not a drag handle
        assert!(!cards.press(Hit { owner: 0, kind: HIT_CHECK, a: 0, b: 0 }, 50.0, 120.0, &d));
    }

    #[test]
    fn arrange_mode_lifecycle_and_drag() {
        let mut d = sample_shared();
        let mut cards = Cards::default();
        cards.data_changed(&d);
        cards.feed = [0.0, 100.0, 300.0, 500.0];
        cards.card_rects = vec![[10.0, 0.0, 140.0, 60.0], [150.0, 0.0, 280.0, 60.0]];

        // Escape outside arrange mode does not consume key.
        assert!(cards.key(Key::Escape, &d).is_none());
        assert!(!cards.holds_open());

        cards.start_arrange();
        assert!(cards.holds_open());
        // Other keys do not trigger actions while arranging.
        assert!(matches!(cards.key(Key::Space, &d), Some(None)));
        assert!(matches!(cards.key(Key::Delete, &d), Some(None)));
        // Size button does not start drag, cycles layout on click.
        let size_hit = Hit { owner: 0, kind: HIT_SIZE, a: 0, b: 0 };
        assert!(!cards.press(size_hit, 120.0, 110.0, &d));
        match cards.click(size_hit, [0.0; 4], &d) {
            Some(Action::SetLayout { tab, task_id, layout }) => {
                assert_eq!(tab, "all");
                assert_eq!(task_id, "t1");
                assert_eq!(layout, Some(see_core::models::CardLayout { col_span: 1, row_span: 2 }));
            }
            _ => panic!("expected SetLayout"),
        }

        // Drag card 0 over card 1 (window y = feed[1] + content_y - scroll).
        let drag_hit = Hit { owner: 0, kind: HIT_DRAG, a: 0, b: 0 };
        assert!(cards.press(drag_hit, 50.0, 120.0, &d));
        assert!(cards.drag(200.0, 120.0));
        match cards.release(200.0, 120.0, &d) {
            Some(Action::SetOrder(order)) => assert_eq!(order, vec!["t2", "t1"]),
            _ => panic!("expected SetOrder"),
        }

        // No-op drag returns None.
        assert!(cards.press(drag_hit, 50.0, 120.0, &d));
        assert!(cards.release(50.0, 120.0, &d).is_none());

        // Switching to completed exits arrange mode.
        assert!(d.select_tab("completed"));
        cards.tab_changed(&d);
        assert!(!cards.holds_open());
        cards.start_arrange();
        assert!(!cards.holds_open());

        // Escape exits arrange mode when active.
        assert!(d.select_tab("all"));
        cards.tab_changed(&d);
        cards.start_arrange();
        assert!(matches!(cards.key(Key::Escape, &d), Some(None)));
        assert!(!cards.holds_open());
    }

    #[test]
    fn button_reserves_cover_controls() {
        // Active card buttons: star left cx1-25, delete left cx1-47 (4 DIP gap to text).
        assert!(todo_right_reserve(false, false) >= 37.0);
        assert!(note_meta_right_reserve(false, false) >= 35.0);
        assert!(todo_right_reserve(true, false) >= 14.0);
        assert!(note_meta_right_reserve(true, false) >= 12.0);
        assert_eq!(todo_right_reserve(true, true), 0.0);
        assert!(sub_right_reserve(false) >= 14.0);
        assert_eq!(sub_right_reserve(true), 0.0);
    }

    #[test]
    fn card_animation_curves_bound_and_end() {
        assert_eq!(all_done_frame(ALL_DONE_SECS), None);
        let (op0, s0) = all_done_frame(0.0).unwrap();
        assert!(op0.abs() < 1e-4 && (s0 - 0.76).abs() < 1e-4);
        let (op_mid, s_mid) = all_done_frame(ALL_DONE_SECS * 0.35).unwrap();
        assert!((op_mid - 0.92).abs() < 1e-4 && (s_mid - 1.0).abs() < 1e-4);

        assert_eq!(ring_pop_frame(RING_POP_SECS), None);
        let (ra0, rs0) = ring_pop_frame(0.0).unwrap();
        assert!((ra0 - 0.75).abs() < 1e-4 && (rs0 - 0.9).abs() < 1e-4);
        let (ra_p, rs_p) = ring_pop_frame(RING_POP_SECS * 0.55).unwrap();
        assert!((ra_p - 1.0).abs() < 1e-4 && (rs_p - 1.2).abs() < 1e-4);

        assert_eq!(chip_fade_frame(0.0, false), (0.0, 1.0));
        assert_eq!(chip_fade_frame(0.0, true), (4.0, 0.0));
        assert_eq!(chip_fade_frame(CHIP_FADE_SECS, true), (0.0, 1.0));

        assert!((skeleton_alpha(0.0, true) - 0.45).abs() < 1e-4);
        assert!((skeleton_alpha(0.75, true) - 0.85).abs() < 1e-4);
        assert!((skeleton_alpha(SKELETON_MAX_SECS, true) - 0.65).abs() < 1e-4);
        assert!((skeleton_alpha(0.75, false) - 0.65).abs() < 1e-4);
    }

    #[test]
    fn task_changed_triggers_all_done_ring_pop_and_parent_chip() {
        use see_core::models::{AppCache, Project, TaskItem};
        let mut cache = AppCache::default();
        cache.projects = vec![Project { id: "p1".into(), title: "Kerja".into() }];
        cache.tasks = vec![
            TaskItem {
                id: "t1".into(),
                project_id: "p1".into(),
                title: "Induk".into(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
            TaskItem {
                id: "s1".into(),
                project_id: "p1".into(),
                title: "Sub".into(),
                notes: None,
                due_date: None,
                parent_id: Some("t1".into()),
                completed: false,
                completed_at: None,
            },
        ];
        let mut d = Shared::new(700.0);
        d.set_data(&cache, "2026-12-20");
        let mut cards = Cards::default();
        cards.data_changed(&d);

        // Checking the only subtask pops the ring and prompts parent completion.
        cards.task_changed(&TaskChange { task_id: "s1".into(), done: Some(true), title: None });
        assert!(cards.ring_pops.contains_key("t1"));
        assert!(cards.prompt_parent.as_ref().is_some_and(|(id, _)| id == "t1"));
        assert!(cards.animating());

        // Unchecking the subtask dismisses the parent chip.
        cards.task_changed(&TaskChange { task_id: "s1".into(), done: Some(false), title: None });
        assert!(cards.prompt_parent.is_none());

        // Completing the last open task triggers all-done check.
        cards.task_changed(&TaskChange { task_id: "t1".into(), done: Some(true), title: None });
        assert!(cards.all_done_start.is_some());
        assert!(cards.animating());
    }
}
