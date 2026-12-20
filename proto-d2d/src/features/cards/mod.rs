//! Feed cards feature (2-column grid, scroll, fade mask, empty state).

mod view;

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::mem::ManuallyDrop;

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
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows_numerics::{Matrix3x2, Vector2};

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
const WHEEL_STEP: f32 = 56.0;

const HIT_CARD: u8 = 0;
const HIT_CHECK: u8 = 1;
const HIT_TITLE: u8 = 2;
const HIT_SUB_CHECK: u8 = 3;
const HIT_SUB_TITLE: u8 = 4;
const HIT_DELETE: u8 = 5;
const HIT_SNOOZE: u8 = 6;
const HIT_SUB_DELETE: u8 = 7;
const SUB_EDIT_H: f32 = 20.0;

#[derive(Clone, Copy)]
struct CardRects {
    edit: [f32; 4],
    next_sub: [f32; 4],
}

#[derive(Default)]
pub struct Cards {
    cards: Vec<Card>,
    scroll: f32,
    max_scroll: f32,
    feed: [f32; 4],
    selected: Option<String>,
    /// Card rects in content coords (y = 0 at top of scroll content), indexed like `cards`.
    card_rects: Vec<[f32; 4]>,
    /// Edit and next-subtask rects in window DIPs for visible cards.
    edit_rects: Vec<Option<CardRects>>,
    view_h: f32,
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

    fn scroll_into_view(&mut self, rect: [f32; 4]) {
        let mut s = self.scroll;
        if rect[3] > s + self.view_h {
            s = rect[3] - self.view_h;
        }
        if rect[1] < s {
            s = rect[1];
        }
        self.scroll = s.clamp(0.0, self.max_scroll);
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
    btn_x: IDWriteTextFormat,
    empty_title: IDWriteTextFormat,
    empty_sub: IDWriteTextFormat,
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
            btn_x: f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 12.0, ctr, mid, false, false)?,
            empty_title: f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 12.0, ctr, mid, false, false)?,
            empty_sub: f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.0, ctr, mid, false, false)?,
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

fn measure_card(dw: &IDWriteFactory, fmt: &Formats, card: &Card, w: f32) -> Result<MeasuredCard> {
    let has_star = card.starred && !card.done;
    let pad_x = if card.is_note { 12.0 } else { 10.0 };
    let inner_w = (w - pad_x * 2.0).max(20.0);

    let (title, title_h, notes, _, base_h) = if card.is_note {
        let tw = (inner_w - if has_star { 16.0 } else { 0.0 }).max(20.0);
        let (tl, _, th) = measure_text(dw, &fmt.note_title, &card.title, tw)?;
        let (nl, nh) = if !card.notes.is_empty() {
            let (l, _, h) = measure_text(dw, &fmt.note_body, &card.notes, inner_w)?;
            (Some((l, h)), h + 2.0)
        } else {
            (None, 0.0)
        };
        // py-2 (16) + meta row (16) + mb-1 (4) + title + notes
        (tl, th, nl, nh, 16.0 + 16.0 + 4.0 + th + nh)
    } else {
        let tw = (inner_w - 22.0 - if has_star { 20.0 } else { 0.0 }).max(20.0);
        let (tl, _, th) = measure_text(dw, &fmt.todo_title, &card.title, tw)?;
        let (nl, nh) = if !card.notes.is_empty() {
            let (l, _, h) = measure_text(dw, &fmt.todo_notes, &card.notes, tw)?;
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
        let sw = (inner_w - 20.0).max(20.0);
        for (idx, s) in card.subs.iter().enumerate() {
            let (sl, _, sh) = measure_text(dw, &fmt.sub, &s.title, sw)?;
            let row_h = sh.max(16.0);
            if idx > 0 {
                sub_h += 4.0;
            }
            sub_h += row_h;
            subs.push((sl, row_h));
        }
    }

    Ok(MeasuredCard {
        title,
        title_h,
        notes,
        subs,
        height: (base_h + sub_h).ceil(),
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

impl Feature for Cards {
    fn data_changed(&mut self, data: &Shared) {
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
        if let Some(id) = self.selected.as_deref() {
            if !self.cards.iter().any(|c| c.id == id) {
                self.selected = prev_idx
                    .filter(|_| !self.cards.is_empty())
                    .map(|idx| self.cards[idx.min(self.cards.len() - 1)].id.clone());
            }
        }
    }

    fn tab_changed(&mut self, data: &Shared) {
        self.scroll = 0.0;
        self.selected = None;
        self.cards = view::rebuild_cards(data, &HashSet::new());
    }

    fn task_changed(&mut self, change: &TaskChange) {
        view::apply_task_change(&mut self.cards, change);
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let fmt = Formats::new(f)?;
        let dc = f.dc;
        let dw = f.dw;
        let brush = &f.brush;
        let t = f.theme;
        let hovered = f.hovered();

        let feed_top = f.top;
        let feed_bot = f.bottom;
        let inner_w = f.x1 - f.x0;
        let feed_rect = [f.x0, feed_top + FEED_PAD_TOP, f.x1, feed_bot - FEED_PAD_BOT];
        self.feed = feed_rect;
        self.view_h = (feed_rect[3] - feed_rect[1]).max(0.0);
        let gx0 = f.x0 + FEED_PAD_X;
        let grid_w = inner_w - FEED_PAD_X * 2.0;
        let col_w = (grid_w - GAP) * 0.5;
        let view_h = feed_bot - feed_top;

        // SAFETY: balanced by PopAxisAlignedClip below.
        unsafe {
            dc.PushAxisAlignedClip(
                &rect_f(feed_rect[0], feed_rect[1], feed_rect[2], feed_rect[3]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }

        let mut content_max_scroll = 0.0_f32;
        let mut clamped_scroll = 0.0_f32;
        let mut hits: Vec<(u8, usize, usize, [f32; 4])> = Vec::new();
        let mut card_rects: Vec<[f32; 4]> = Vec::with_capacity(self.cards.len());
        let mut edit_rects: Vec<Option<CardRects>> = Vec::with_capacity(self.cards.len());
        let mut faded = None;

        let feed_res = (|| -> Result<()> {
            if self.cards.is_empty() {
                let ey = feed_top + FEED_PAD_TOP;
                let eh = if data.active == "completed" { 52.0 } else { 72.0 };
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
                    draw_text(
                        dc,
                        brush,
                        &fmt.empty_title,
                        title,
                        rect_f(gx0 + 12.0, ey + 14.0, gx0 + grid_w - 12.0, ey + 34.0),
                        rgba(t.ink, 1.0),
                    );
                    draw_text(
                        dc,
                        brush,
                        &fmt.empty_sub,
                        &sub,
                        rect_f(gx0 + 12.0, ey + 36.0, gx0 + grid_w - 12.0, ey + 56.0),
                        rgba(t.muted, 1.0),
                    );
                }
                return Ok(());
            }

            // CSS-grid 2-column placement.
            let mut occ: Vec<[bool; 2]> = Vec::new();
            let mut places: Vec<(usize, usize, usize, usize, MeasuredCard)> =
                Vec::with_capacity(self.cards.len());
            let mut num_rows = 0usize;

            for card in &self.cards {
                let cs = usize::from(card.col_span.clamp(1, 2));
                let rs = usize::from(card.row_span.clamp(1, 2));
                let cw = if cs == 2 { grid_w } else { col_w };
                let mc = measure_card(dw, &fmt, card, cw)?;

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
                places.push((found.0, found.1, cs, rs, mc));
            }

            let mut row_h = vec![0.0_f32; num_rows];
            for (r, _, _, rs, mc) in &places {
                if *rs == 1 {
                    row_h[*r] = row_h[*r].max(mc.height);
                }
            }
            for (r, _, _, rs, mc) in &places {
                if *rs == 2 {
                    let cur = row_h[*r] + GAP + row_h[*r + 1];
                    if cur < mc.height {
                        row_h[*r + 1] += mc.height - cur;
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
            content_max_scroll = (total_h - view_h).max(0.0);
            clamped_scroll = self.scroll.clamp(0.0, content_max_scroll);

            faded = push_fade(dc, feed_rect, clamped_scroll > 0.5, clamped_scroll < content_max_scroll - 0.5)?;
            for (i, (r, c, cs, rs, mc)) in places.iter().enumerate() {
                let card = &self.cards[i];
                let cx0 = gx0 + (*c as f32) * (col_w + GAP);
                let cw = if *cs == 2 { grid_w } else { col_w };
                let cx1 = cx0 + cw;
                let cy0 = feed_top + FEED_PAD_TOP + row_y[*r] - clamped_scroll;
                let ch = if *rs == 2 {
                    row_h[*r] + GAP + row_h[*r + 1]
                } else {
                    row_h[*r]
                };
                let cy1 = cy0 + ch;
                card_rects.push([cx0, row_y[*r], cx1, row_y[*r] + ch]);
                if cy1 < feed_rect[1] || cy0 > feed_rect[3] {
                    edit_rects.push(None);
                    continue;
                }

                let op = if card.done { 0.75 } else { 1.0 };
                let ink_on = rgba(t.on_card, op);
                let is_sel = self.selected.as_deref() == Some(card.id.as_str());
                let card_hov = matches!(
                    hovered,
                    Some((
                        HIT_CARD | HIT_CHECK | HIT_TITLE | HIT_SUB_CHECK | HIT_SUB_TITLE
                            | HIT_DELETE | HIT_SNOOZE | HIT_SUB_DELETE,
                        ci,
                        _,
                    )) if ci == i
                );

                let rr = rrect(cx0, cy0, cx1, cy1, CARD_R);
                // SAFETY: dc and brush valid.
                unsafe {
                    brush.SetColor(&rgba(card.color, op));
                    dc.FillRoundedRectangle(&rr, brush);
                    if is_sel {
                        brush.SetColor(&rgba(t.ink, 1.0));
                        dc.DrawRoundedRectangle(&rr, brush, 2.0, None);
                    } else if card_hov {
                        brush.SetColor(&rgba(t.on_card, 0.16));
                        dc.DrawRoundedRectangle(&rr, brush, 1.0, None);
                    }
                }
                if let Some(hr) = clip_rect([cx0, cy0, cx1, cy1], feed_rect) {
                    hits.push((HIT_CARD, i, 0, hr));
                }

                let has_star = card.starred && !card.done;
                if has_star {
                    let sx = cx1 - 6.0 - 10.0;
                    let sy = cy0 + 6.0 + 10.0;
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, 1.0));
                        dc.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: Vector2 { X: sx, Y: sy },
                                radiusX: 9.0,
                                radiusY: 9.0,
                            },
                            brush,
                        );
                        brush.SetColor(&rgba(0xf4d18c, 1.0));
                    }
                    icons::draw(dc, brush, Icon::Star, sx - 5.0, sy - 5.0, 10.0);
                }

                let draw_pills = |rx_end: f32, mid_y: f32| -> f32 {
                    let mut rx = rx_end;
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
                            let tw = measure_text(dw, &fmt.badge, lbl, 80.0).map(|x| x.1).unwrap_or(30.0);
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
                        // SAFETY: dc and brush valid.
                        unsafe {
                            brush.SetColor(&rgba(t.on_card, 0.14 * op));
                            dc.FillRoundedRectangle(&rrect(px0, py0, rx, py1, 7.5), brush);
                        }
                        let ratio = done_s as f32 / card.subs.len() as f32;
                        draw_ring(dc, brush, px0 + 10.0, mid_y, ratio, rgba(t.on_card, 0.22 * op), ink_on);
                        draw_text(dc, brush, &fmt.badge, &lbl, rect_f(px0 + 16.0, py0, rx - 3.0, py1), ink_on);
                        rx = px0 - 4.0;
                    }
                    rx
                };

                let (sub_top, edit_rect) = if card.is_note {
                    let lx = cx0 + 12.0;
                    let rx = cx1 - 12.0 - if has_star { 18.0 } else { 0.0 };
                    let chk_cx = lx + 8.0;
                    let chk_cy = cy0 + 8.0 + 8.0;
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, if card.done { op } else { 0.20 }));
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
                    if let Some(hr) = clip_rect(min_hit_box(chk_cx, chk_cy, 16.0), feed_rect) {
                        hits.push((HIT_CHECK, i, 0, hr));
                    }

                    let up = card.label.to_uppercase();
                    let lbl_rx = draw_pills(rx, chk_cy);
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
                    if let Some((ref nl, nh)) = mc.notes {
                        cur_y += 2.0;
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
                    if let Some(hr) = clip_rect(er, feed_rect) {
                        hits.push((HIT_TITLE, i, 0, hr));
                    }
                    (cur_y, er)
                } else {
                    let lx = cx0 + 10.0;
                    let rx = cx1 - 10.0;
                    let chk_cx = lx + 7.0;
                    let chk_cy = cy0 + 10.0 + 7.0;
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, if card.done { op } else { 0.20 }));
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
                    if let Some(hr) = clip_rect(min_hit_box(chk_cx, chk_cy, 14.0), feed_rect) {
                        hits.push((HIT_CHECK, i, 0, hr));
                    }

                    let tx = lx + 22.0;
                    let ty = cy0 + 8.0;
                    let trx = rx - if has_star { 20.0 } else { 0.0 };
                    draw_layout(dc, brush, &mc.title, card.title.encode_utf16().count(), tx, ty, ink_on, card.done)?;
                    let mut cur_y = ty + mc.title_h;
                    if let Some((ref nl, nh)) = mc.notes {
                        cur_y += 2.0;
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
                    if let Some(hr) = clip_rect(er, feed_rect) {
                        hits.push((HIT_TITLE, i, 0, hr));
                    }

                    // Footer row anchored to bottom of card.
                    let fy_mid = cy1 - 8.0 - 8.0;
                    let lbl_rx = draw_pills(rx, fy_mid);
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
                    for (si, sub) in card.subs.iter().enumerate() {
                        let (ref sl, sh) = mc.subs[si];
                        let scx = lx + 6.0;
                        let scy = sy + 8.0;
                        // SAFETY: dc and brush valid.
                        unsafe {
                            brush.SetColor(&rgba(t.on_card, if sub.done { op } else { 0.18 }));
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
                        if let Some(hr) = clip_rect(min_hit_box(scx, scy, 12.0), feed_rect) {
                            hits.push((HIT_SUB_CHECK, i, si, hr));
                        }
                        let stx = lx + 18.0;
                        let sop = if sub.done { 0.75 * op } else { op };
                        draw_layout(dc, brush, sl, sub.title.encode_utf16().count(), stx, sy + 1.0, rgba(t.on_card, sop), sub.done)?;
                        if let Some(hr) = clip_rect([stx, sy, rx, sy + sh], feed_rect) {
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
                            // SAFETY: dc and brush valid.
                            unsafe {
                                brush.SetColor(&rgba(t.on_card, if del_hov { 0.92 } else { 0.72 }));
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
                                rgba(0xffffff, 1.0),
                            );
                            if let Some(hr) = clip_rect(min_hit_box(bx, by, 14.0), feed_rect) {
                                hits.push((HIT_SUB_DELETE, i, si, hr));
                            }
                        }
                        sy += sh + 4.0;
                    }
                    next_sub_y = sy;
                }
                edit_rects.push(Some(CardRects {
                    edit: edit_rect,
                    next_sub: [lx + 18.0, next_sub_y, rx, next_sub_y + SUB_EDIT_H],
                }));

                // Hover/selected action buttons (registered after card/title hits so they win).
                if card_hov || is_sel {
                    let btn_cy = cy0 + 6.0 + 10.0;
                    let mut bx = if has_star { cx1 - 38.0 } else { cx1 - 15.0 };
                    let del_hov = hovered == Some((HIT_DELETE, i, 0));
                    // SAFETY: dc and brush valid.
                    unsafe {
                        brush.SetColor(&rgba(t.on_card, if del_hov { 1.0 } else { 0.86 }));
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
                        rgba(0xffffff, 1.0),
                    );
                    if let Some(hr) = clip_rect(min_hit_box(bx, btn_cy, 18.0), feed_rect) {
                        hits.push((HIT_DELETE, i, 0, hr));
                    }

                    if !card.done {
                        bx -= 22.0;
                        let snz_hov = hovered == Some((HIT_SNOOZE, i, 0));
                        // SAFETY: dc and brush valid.
                        unsafe {
                            brush.SetColor(&rgba(t.on_card, if snz_hov { 1.0 } else { 0.86 }));
                            dc.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: Vector2 { X: bx, Y: btn_cy },
                                    radiusX: 9.0,
                                    radiusY: 9.0,
                                },
                                brush,
                            );
                            brush.SetColor(&rgba(0xffffff, 1.0));
                        }
                        icons::draw(dc, brush, Icon::Clock, bx - 5.0, btn_cy - 5.0, 10.0);
                        if let Some(hr) = clip_rect(min_hit_box(bx, btn_cy, 18.0), feed_rect) {
                            hits.push((HIT_SNOOZE, i, 0, hr));
                        }
                    }
                }
            }
            Ok(())
        })();

        if let Some(mask) = faded {
            // SAFETY: balances the PushLayer in push_fade, even on early Err.
            unsafe { dc.PopLayer() };
            drop(ManuallyDrop::into_inner(mask));
        }
        // SAFETY: balances PushAxisAlignedClip above even on early Err.
        unsafe { dc.PopAxisAlignedClip() };
        feed_res?;

        self.max_scroll = content_max_scroll;
        self.scroll = clamped_scroll;
        self.card_rects = card_rects;
        self.edit_rects = edit_rects;
        for (kind, a, b, rect) in hits {
            f.hit(kind, a, b, rect);
        }
        Ok(())
    }

    fn click(&mut self, hit: Hit, rect: [f32; 4], _data: &Shared) -> Option<Action> {
        let clip_v = |r: [f32; 4]| [r[0], r[1].max(self.feed[1]), r[2], r[3].min(self.feed[3])];
        match hit.kind {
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
            HIT_TITLE => {
                let c = self.cards.get(hit.a)?;
                let r = self
                    .edit_rects
                    .get(hit.a)
                    .copied()
                    .flatten()
                    .map(|rs| clamp_rect_y(rs.edit, self.feed))
                    .unwrap_or_else(|| clamp_rect_y(rect, self.feed));
                Some(Action::Edit(card_edit_request(c, r)))
            }
            HIT_SUB_TITLE => {
                let c = self.cards.get(hit.a)?;
                let s = c.subs.get(hit.b)?;
                Some(Action::Edit(EditRequest {
                    target: EditTarget::Title { project_id: c.project_id.clone(), task_id: s.id.clone() },
                    text: s.title.clone(),
                    // sub titles are drawn 1 DIP below their row
                    rect: clip_v([rect[0], rect[1] + 1.0, rect[2], rect[3]]),
                    color: c.color,
                    display: false,
                    size: 10.5,
                }))
            }
            HIT_DELETE => {
                let c = self.cards.get(hit.a)?;
                Some(Action::Delete {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
                })
            }
            HIT_SNOOZE => {
                let c = self.cards.get(hit.a)?;
                (!c.done).then(|| Action::Snooze {
                    project_id: c.project_id.clone(),
                    task_id: c.id.clone(),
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

    fn context(&mut self, hit: Hit, _data: &Shared) -> Option<Action> {
        let c = self.cards.get(hit.a)?;
        let rects = self.edit_rects.get(hit.a).copied().flatten()?;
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
        }))
    }

    fn key(&mut self, key: Key, _data: &Shared) -> Option<Option<Action>> {
        match key {
            Key::Left | Key::Right | Key::Up | Key::Down => {
                if self.cards.is_empty() {
                    return None;
                }
                let next_idx = match self.selected_index() {
                    Some(cur) => navigate_card(&self.card_rects, cur, key),
                    None => self
                        .card_rects
                        .iter()
                        .position(|r| r[3] > self.scroll && r[1] < self.scroll + self.view_h)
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

    fn wheel(&mut self, _y: f32, notches: f32, horizontal: bool) -> Option<bool> {
        if horizontal {
            return None;
        }
        let next = (self.scroll - notches * WHEEL_STEP).clamp(0.0, self.max_scroll);
        let changed = next != self.scroll;
        self.scroll = next;
        Some(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
