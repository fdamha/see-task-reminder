//! Layout and Direct2D drawing mirroring the Tauri UI (1 CSS px = 1 DIP).
use std::f32::consts::{FRAC_PI_2, TAU};
use std::mem::ManuallyDrop;

use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Brush, ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_LAYER_PARAMETERS1,
    D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
    D2D1_COLOR_SPACE_SRGB, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::fonts::Fonts;
use crate::icons::{self, Icon};
use crate::model::{Card, Hit, Model, Urgency};
use crate::theme::{DARK, LIGHT};

pub const WIN_W: f32 = 378.0; // panel 368 + 10 gap
pub const PANEL_W: f32 = 368.0;
pub const PANEL_H: f32 = 700.0;
pub const NOTCH_W: f32 = 22.0;
pub const NOTCH_H: f32 = 144.0; // body 116 + 14 concave fillet top & bottom

const NOTCH_BODY_H: f32 = 116.0;
const NOTCH_FILLET: f32 = 14.0;
const PANEL_R: f32 = 24.0;
const PANEL_PAD: f32 = 10.0;
const CARD_R: f32 = 12.0;
const TAB_FILLET: f32 = 10.0;
const FEED_CORNER: f32 = 16.0;
const GAP: f32 = 6.0;
const HEADER_H: f32 = 36.0;
const TAB_BAR_H: f32 = 38.0;
const TAB_INACTIVE_H: f32 = 32.0;
const TAB_COMPLETED_W: f32 = 32.0;
const FEED_PAD_X: f32 = 6.0;
const FEED_PAD_TOP: f32 = 16.0;
const FEED_PAD_BOT: f32 = 6.0;
const CHECK_MIN_HIT: f32 = 20.0;

const SHORT_DAYS: [&str; 7] = ["MIN", "SEN", "SEL", "RAB", "KAM", "JUM", "SAB"];
const SHORT_MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MEI", "JUN", "JUL", "AGU", "SEP", "OKT", "NOV", "DES",
];

#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp: *mut SystemTime);
}

fn today_badge() -> String {
    let mut st = SystemTime {
        year: 0,
        month: 1,
        day_of_week: 0,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        ms: 0,
    };
    // SAFETY: st is a valid writable stack struct matching Win32 SYSTEMTIME.
    unsafe { GetLocalTime(&mut st) };
    let d = SHORT_DAYS.get(st.day_of_week as usize).copied().unwrap_or("");
    let m = SHORT_MONTHS
        .get(st.month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("");
    format!("{d} {} {m}", st.day)
}

pub struct Layout {
    pub content_max_scroll: f32,
    pub hits: Vec<(Hit, [f32; 4])>,
    pub feed: [f32; 4],
    /// Category tab row, its scroll range and the offset actually drawn.
    pub nav: [f32; 4],
    pub tab_scroll: f32,
    pub max_tab_scroll: f32,
}

const fn rgba(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

fn mix_hex(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix_c = |x: u32, y: u32| -> u32 { (x as f32 * t + y as f32 * (1.0 - t)).round() as u32 };
    (mix_c((a >> 16) & 0xFF, (b >> 16) & 0xFF) << 16)
        | (mix_c((a >> 8) & 0xFF, (b >> 8) & 0xFF) << 8)
        | mix_c(a & 0xFF, b & 0xFF)
}

const fn rect_f(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

const fn rrect(left: f32, top: f32, right: f32, bottom: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect_f(left, top, right, bottom),
        radiusX: r,
        radiusY: r,
    }
}

fn px_rect(left: f32, top: f32, right: f32, bottom: f32, scale: f32) -> RECT {
    RECT {
        left: (left * scale).floor() as i32,
        top: (top * scale).floor() as i32,
        right: (right * scale).ceil() as i32,
        bottom: (bottom * scale).ceil() as i32,
    }
}

fn notch_top(panel_h: f32) -> f32 {
    (panel_h - NOTCH_H) * 0.5
}

pub fn region_rects(open: bool, scale: f32, panel_h: f32) -> Vec<RECT> {
    if !open {
        let ny = notch_top(panel_h);
        return vec![px_rect(WIN_W - NOTCH_W, ny, WIN_W, ny + NOTCH_H, scale)];
    }
    vec![px_rect(0.0, 0.0, PANEL_W, panel_h, scale)]
}

pub fn hit_notch(x: i32, y: i32, scale: f32, panel_h: f32) -> bool {
    if scale <= 0.0 {
        return false;
    }
    let dx = x as f32 / scale;
    let dy = y as f32 / scale;
    let ny = notch_top(panel_h);
    dx >= WIN_W - NOTCH_W && dx <= WIN_W && dy >= ny && dy <= ny + NOTCH_H
}

fn min_hit_box(cx: f32, cy: f32, visual: f32) -> [f32; 4] {
    let half = visual.max(CHECK_MIN_HIT) * 0.5;
    [cx - half, cy - half, cx + half, cy + half]
}

fn clip_rect(a: [f32; 4], c: [f32; 4]) -> Option<[f32; 4]> {
    let r = [a[0].max(c[0]), a[1].max(c[1]), a[2].min(c[2]), a[3].min(c[3])];
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

fn make_format(
    dw: &IDWriteFactory,
    family: &str,
    col: Option<&IDWriteFontCollection>,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
    h_align: DWRITE_TEXT_ALIGNMENT,
    v_align: DWRITE_PARAGRAPH_ALIGNMENT,
    wrap: bool,
    ellipsis: bool,
) -> Result<IDWriteTextFormat> {
    let fam: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: fam is null-terminated and lives for the call; dw/col are valid.
    let fmt = unsafe {
        dw.CreateTextFormat(
            windows::core::PCWSTR(fam.as_ptr()),
            col,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("id-ID"),
        )?
    };
    // SAFETY: fmt is a valid newly created text format.
    unsafe {
        fmt.SetTextAlignment(h_align)?;
        fmt.SetParagraphAlignment(v_align)?;
        fmt.SetWordWrapping(if wrap {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        })?;
        if ellipsis && !wrap {
            let sign = dw.CreateEllipsisTrimmingSign(&fmt)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            fmt.SetTrimming(&trimming, Some(&sign))?;
        }
    }
    Ok(fmt)
}

fn measure_text(
    dw: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
    max_w: f32,
) -> Result<(IDWriteTextLayout, f32, f32)> {
    let utf16: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: dw, fmt are valid and utf16 lives for CreateTextLayout.
    let layout = unsafe { dw.CreateTextLayout(&utf16, fmt, max_w.max(1.0), 4096.0)? };
    let mut m = DWRITE_TEXT_METRICS::default();
    // SAFETY: layout is valid and m is writable.
    unsafe { layout.GetMetrics(&mut m)? };
    Ok((layout, m.widthIncludingTrailingWhitespace, m.height))
}

fn draw_text(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) {
    let utf16: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: dc, brush, fmt valid and utf16 lives for the call.
    unsafe {
        brush.SetColor(&color);
        dc.DrawText(
            &utf16,
            fmt,
            &rect,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

fn draw_layout(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    layout: &IDWriteTextLayout,
    char_len: usize,
    x: f32,
    y: f32,
    color: D2D1_COLOR_F,
    strike: bool,
) -> Result<()> {
    // SAFETY: layout, dc, brush are valid inside BeginDraw/EndDraw.
    unsafe {
        if strike && char_len > 0 {
            layout.SetStrikethrough(
                true,
                DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: char_len as u32,
                },
            )?;
        }
        brush.SetColor(&color);
        dc.DrawTextLayout(
            Vector2 { X: x, Y: y },
            layout,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    Ok(())
}

fn status_icon_color(status: &str, t: &crate::theme::Theme) -> (Icon, u32) {
    let s = status.to_ascii_lowercase();
    if s.contains("gagal") {
        (Icon::Warning, t.st_stuck)
    } else if s.contains("offline") {
        (Icon::Offline, t.st_warn)
    } else if s.contains("antrean") {
        (Icon::Queue, t.st_warn)
    } else if s.contains("menyinkron") || s.contains("...") {
        (Icon::Refresh, t.st_info)
    } else if s.contains("tersinkron") {
        (Icon::Synced, t.st_ok)
    } else {
        (Icon::Idle, t.muted)
    }
}

struct Formats {
    notch: IDWriteTextFormat,
    date: IDWriteTextFormat,
    status: IDWriteTextFormat,
    chip: IDWriteTextFormat,
    tab: IDWriteTextFormat,
    label_note: IDWriteTextFormat,
    label_todo: IDWriteTextFormat,
    note_title: IDWriteTextFormat,
    note_body: IDWriteTextFormat,
    todo_title: IDWriteTextFormat,
    todo_notes: IDWriteTextFormat,
    badge: IDWriteTextFormat,
    sub: IDWriteTextFormat,
    empty_title: IDWriteTextFormat,
    empty_sub: IDWriteTextFormat,
}

impl Formats {
    fn new(dw: &IDWriteFactory, fonts: &Fonts) -> Result<Self> {
        let col: Option<IDWriteFontCollection> =
            fonts.collection.as_ref().and_then(|c| c.cast().ok());
        let cref = col.as_ref();
        let (disp, body) = if cref.is_some() {
            ("Poppins", "Inter")
        } else {
            ("Segoe UI", "Segoe UI")
        };
        let near = DWRITE_PARAGRAPH_ALIGNMENT_NEAR;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        Ok(Self {
            notch: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, ctr, mid, false, false)?,
            date: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, lead, mid, false, false)?,
            status: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, lead, mid, false, true)?,
            chip: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, ctr, mid, false, false)?,
            tab: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, ctr, mid, false, true)?,
            label_note: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_BOLD, 9.5, lead, mid, false, true)?,
            label_todo: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_BOLD, 9.0, lead, mid, false, true)?,
            note_title: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.5, lead, near, true, false)?,
            note_body: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_NORMAL, 11.0, lead, near, true, false)?,
            todo_title: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5, lead, near, true, false)?,
            todo_notes: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, near, true, false)?,
            badge: make_format(dw, disp, cref, DWRITE_FONT_WEIGHT_SEMI_BOLD, 8.5, ctr, mid, false, false)?,
            sub: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, near, true, false)?,
            empty_title: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_BOLD, 12.0, ctr, mid, false, false)?,
            empty_sub: make_format(dw, body, cref, DWRITE_FONT_WEIGHT_MEDIUM, 11.0, ctr, mid, false, false)?,
        })
    }
}

fn fill_notch(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    fmt: &IDWriteTextFormat,
    model: &Model,
) {
    let nx = WIN_W - NOTCH_W;
    let ny = notch_top(model.panel_h);
    let body_top = ny + NOTCH_FILLET;
    let body_bot = body_top + NOTCH_BODY_H;
    // Focus mode dims the whole notch.
    let a = if model.dim { 0.45 } else { 1.0 };
    let bg = rgba(0x0a0a0a, a);
    let fg = rgba(0xf5f1e8, a);

    // Extend right edge by radius so only left corners round.
    let rr = rrect(nx, body_top, WIN_W + 14.0, body_bot, 14.0);
    // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
    unsafe {
        brush.SetColor(&bg);
        dc.FillRoundedRectangle(&rr, brush);
    }
    icons::draw(dc, brush, Icon::FilletTop, WIN_W - NOTCH_FILLET, body_top - 13.0, NOTCH_FILLET);
    icons::draw(dc, brush, Icon::FilletBottom, WIN_W - NOTCH_FILLET, body_bot - 1.0, NOTCH_FILLET);

    // Top document icon (py-3 = 12px padding).
    // SAFETY: brush valid.
    unsafe { brush.SetColor(&fg) };
    icons::draw(dc, brush, Icon::Note, nx + (NOTCH_W - 14.0) * 0.5, body_top + 13.0, 14.0);

    if model.open_count > 0 {
        let label = if model.open_count > 99 {
            "99+".to_string()
        } else {
            format!("{:02}", model.open_count)
        };
        let urg = match model.urgency {
            Urgency::Overdue => 0xf87171,
            Urgency::Today => 0xfacc15,
            Urgency::Upcoming | Urgency::None => 0xf5f1e8,
        };
        draw_text(
            dc,
            brush,
            fmt,
            &label,
            rect_f(nx, body_top + 48.0, WIN_W, body_bot - 30.0),
            rgba(urg, a),
        );
    }

    let pill = rrect(nx + (NOTCH_W - 10.0) * 0.5, body_bot - 16.0, nx + (NOTCH_W + 10.0) * 0.5, body_bot - 12.0, 2.0);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(0xf5f1e8, 0.35 * a));
        dc.FillRoundedRectangle(&pill, brush);
    }
}

fn draw_ring(dc: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, cx: f32, cy: f32, ratio: f32, base: D2D1_COLOR_F, fg: D2D1_COLOR_F) {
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

fn draw_fillet_right(dc: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, x: f32, y: f32, size: f32) {
    let flip = Matrix3x2 {
        M11: -1.0,
        M12: 0.0,
        M21: 0.0,
        M22: 1.0,
        M31: 2.0 * x + size,
        M32: 0.0,
    };
    let id = Matrix3x2 {
        M11: 1.0,
        M12: 0.0,
        M21: 0.0,
        M22: 1.0,
        M31: 0.0,
        M32: 0.0,
    };
    // SAFETY: dc valid; transform restored immediately.
    unsafe { dc.SetTransform(&flip) };
    icons::draw(dc, brush, Icon::FilletTop, x, y, size);
    // SAFETY: restore identity transform.
    unsafe { dc.SetTransform(&id) };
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

fn draw_feed_backdrop(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    tab_hex: u32,
    t: &crate::theme::Theme,
    square: Option<f32>, // left edge of the corner that meets the active tab
) -> Result<()> {
    let base = mix_hex(tab_hex, t.canvas, t.feed_base_alpha);
    let bg = rrect(x0, y0, x1, y1, FEED_CORNER);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(base, 1.0));
        dc.FillRoundedRectangle(&bg, brush);
    }

    // 88px vertical tint, same stops as .feed-tint-backdrop::before.
    let grad_h = 88.0_f32.min(y1 - y0);
    let stops = [(0.0, 1.0), (0.05, t.tab_tint_alpha), (0.18, 0.24), (0.54, 0.08), (1.0, 0.0)]
        .map(|(position, a)| D2D1_GRADIENT_STOP { position, color: rgba(tab_hex, a) });
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: Vector2 { X: x0, Y: y0 },
        endPoint: Vector2 { X: x0, Y: y0 + grad_h },
    };
    // SAFETY: dc is active and stops/props live for the calls.
    unsafe {
        let coll = dc.CreateGradientStopCollection(
            &stops,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_BUFFER_PRECISION_8BPC_UNORM,
            D2D1_EXTEND_MODE_CLAMP,
            D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
        )?;
        let grad = dc.CreateLinearGradientBrush(&props, None, &coll)?;
        dc.FillRoundedRectangle(&bg, &grad);
        if let Some(cx) = square {
            let corner = rect_f(cx, y0, cx + FEED_CORNER, y0 + FEED_CORNER);
            brush.SetColor(&rgba(base, 1.0));
            dc.FillRectangle(&corner, brush);
            dc.FillRectangle(&corner, &grad);
        }
    }
    Ok(())
}

/// Horizontal fade, opaque `color` at `from` to clear at `to`.
fn fade(dc: &ID2D1DeviceContext, color: u32, from: f32, to: f32, top: f32, bottom: f32) -> Result<()> {
    let stops = [(0.0, 1.0), (1.0, 0.0)].map(|(position, a)| D2D1_GRADIENT_STOP { position, color: rgba(color, a) });
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: Vector2 { X: from, Y: top },
        endPoint: Vector2 { X: to, Y: top },
    };
    // SAFETY: dc is active and stops/props live for the calls.
    unsafe {
        let coll = dc.CreateGradientStopCollection(
            &stops,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_BUFFER_PRECISION_8BPC_UNORM,
            D2D1_EXTEND_MODE_CLAMP,
            D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
        )?;
        let grad = dc.CreateLinearGradientBrush(&props, None, &coll)?;
        dc.FillRectangle(&rect_f(from.min(to), top, from.max(to), bottom), &grad);
    }
    Ok(())
}

/// Fade the cards out at the edges that hide more content. Returns the mask to
/// release after PopLayer; None means no layer was pushed.
fn push_fade(dc: &ID2D1DeviceContext, r: [f32; 4], top: bool, bottom: bool) -> Result<Option<ManuallyDrop<Option<ID2D1Brush>>>> {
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

pub fn draw(
    dc: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    fonts: &Fonts,
    value: f32,
    model: &Model,
) -> Result<Layout> {
    let v = value.clamp(0.0, 1.0);
    let t = if model.dark { &DARK } else { &LIGHT };
    let fmt = Formats::new(dw, fonts)?;
    // SAFETY: dc is active between BeginDraw and EndDraw.
    let brush = unsafe { dc.CreateSolidColorBrush(&rgba(t.canvas, 1.0), None)? };

    if v <= 0.0 {
        fill_notch(dc, &brush, &fmt.notch, model);
        return Ok(Layout {
            content_max_scroll: 0.0,
            hits: Vec::new(),
            feed: [0.0; 4],
            nav: [0.0; 4],
            tab_scroll: model.tab_scroll,
            max_tab_scroll: 0.0,
        });
    }

    let px = (1.0 - v) * WIN_W;
    let x0 = px + PANEL_PAD;
    let x1 = px + PANEL_W - PANEL_PAD;
    let inner_w = x1 - x0;
    let mut hits: Vec<(Hit, [f32; 4])> = Vec::new();

    // Panel background (rounded 24).
    let panel_rr = rrect(px, 0.0, px + PANEL_W, model.panel_h, PANEL_R);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(t.canvas, 1.0));
        dc.FillRoundedRectangle(&panel_rr, &brush);
    }

    // ---- Header (StatusBar.tsx) ----
    let hy = PANEL_PAD;
    let right_w = 4.0 + 3.0 * (28.0 + 4.0); // 100
    let right_x = x1 - right_w;
    let left_w = right_x - GAP - x0;

    let left_box = rrect(x0, hy, x0 + left_w, hy + HEADER_H, CARD_R);
    let right_box = rrect(right_x, hy, x1, hy + HEADER_H, CARD_R);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(t.surface, 1.0));
        dc.FillRoundedRectangle(&left_box, &brush);
        dc.FillRoundedRectangle(&right_box, &brush);
    }

    // Date label.
    let date_str = today_badge();
    let (_, date_w, _) = measure_text(dw, &fmt.date, &date_str, 120.0)?;
    let date_x = x0 + 10.0;
    draw_text(
        dc,
        &brush,
        &fmt.date,
        &date_str,
        rect_f(date_x, hy, date_x + date_w + 2.0, hy + HEADER_H),
        rgba(t.ink, 1.0),
    );

    // Done-today chip "✓ N" at right edge of left box.
    let chip_str = format!("✓ {}", model.done_today);
    let (_, chip_tw, _) = measure_text(dw, &fmt.chip, &chip_str, 64.0)?;
    let chip_w = chip_tw + 12.0;
    let chip_x1 = x0 + left_w - 8.0;
    let chip_x0 = chip_x1 - chip_w;
    let chip_rr = rrect(chip_x0, hy + 8.0, chip_x1, hy + HEADER_H - 8.0, 10.0);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(t.surface_strong, 1.0));
        dc.FillRoundedRectangle(&chip_rr, &brush);
    }
    draw_text(
        dc,
        &brush,
        &fmt.chip,
        &chip_str,
        rect_f(chip_x0, hy + 8.0, chip_x1, hy + HEADER_H - 8.0),
        rgba(t.st_ok, 1.0),
    );

    // Status icon + model.status text (clickable Sync).
    let (st_icon, st_color) = status_icon_color(&model.status, t);
    let st_x = date_x + date_w + 8.0;
    let st_max_x = chip_x0 - 6.0;
    if st_max_x > st_x + 14.0 {
        // SAFETY: brush valid.
        unsafe { brush.SetColor(&rgba(st_color, 1.0)) };
        icons::draw(dc, &brush, st_icon, st_x, hy + (HEADER_H - 14.0) * 0.5, 14.0);
        if !model.status.is_empty() && st_max_x > st_x + 22.0 {
            draw_text(
                dc,
                &brush,
                &fmt.status,
                &model.status,
                rect_f(st_x + 18.0, hy, st_max_x, hy + HEADER_H),
                rgba(st_color, 1.0),
            );
        }
    }

    // Right buttons: Refresh (Sync) & Close.
    let btn_y = hy + 4.0;
    let pin_x = right_x + 4.0;
    let sync_x = pin_x + 28.0 + 4.0;
    let close_x = sync_x + 28.0 + 4.0;
    let pin_bg = if model.pinned {
        t.st_warn
    } else if model.hover == Some(Hit::Pin) {
        t.surface_hover
    } else {
        t.surface_strong
    };
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(pin_bg, 1.0));
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: Vector2 { X: pin_x + 14.0, Y: btn_y + 14.0 },
                radiusX: 14.0,
                radiusY: 14.0,
            },
            &brush,
        );
        brush.SetColor(&rgba(if model.pinned { t.canvas } else { t.ink }, 1.0));
    }
    icons::draw(dc, &brush, Icon::Pin, pin_x + 7.0, btn_y + 7.0, 14.0);
    let sync_hov = model.hover == Some(Hit::Sync);
    let close_hov = model.hover == Some(Hit::Close);
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(
            if sync_hov { t.surface_hover } else { t.surface_strong },
            1.0,
        ));
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: Vector2 { X: sync_x + 14.0, Y: btn_y + 14.0 },
                radiusX: 14.0,
                radiusY: 14.0,
            },
            &brush,
        );
        brush.SetColor(&rgba(t.ink, 1.0));
    }
    icons::draw(dc, &brush, Icon::Refresh, sync_x + 7.0, btn_y + 7.0, 14.0);

    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(
            if close_hov { 0xf3b9aa } else { t.surface_strong },
            1.0,
        ));
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: Vector2 { X: close_x + 14.0, Y: btn_y + 14.0 },
                radiusX: 14.0,
                radiusY: 14.0,
            },
            &brush,
        );
        brush.SetColor(&rgba(if close_hov { t.on_card } else { t.ink }, 1.0));
    }
    icons::draw(dc, &brush, Icon::Close, close_x + 7.0, btn_y + 7.0, 14.0);

    // Header bottom divider (pb-1.5 = 6px + 1px hairline_soft).
    let div_y = hy + HEADER_H + 6.0;
    // SAFETY: dc and brush valid.
    unsafe {
        brush.SetColor(&rgba(t.hairline_soft.0, t.hairline_soft.1));
        dc.FillRectangle(&rect_f(x0, div_y, x1, div_y + 1.0), &brush);
    }

    // ---- Category tabs (ProjectList.tsx) ----
    // "Fokus hari ini": 24 px heading, 25 px rows with 4 px gaps, 6 px bottom padding.
    let mut nav_top = div_y + 4.0;
    if !model.focus.is_empty() {
        let sy = div_y + 1.0;
        let h = 26.0 + model.focus.len() as f32 * 29.0;
        // SAFETY: dc and brush valid.
        unsafe {
            brush.SetColor(&rgba(t.surface, 1.0));
            dc.FillRoundedRectangle(&rrect(x0, sy, x1, sy + h, CARD_R), &brush);
            brush.SetColor(&rgba(t.st_warn, 1.0));
        }
        icons::draw(dc, &brush, Icon::Star, x0 + 8.0, sy + 8.0, 10.0);
        draw_text(dc, &brush, &fmt.label_note, "FOKUS HARI INI", rect_f(x0 + 22.0, sy + 6.0, x1 - 40.0, sy + 20.0), rgba(t.muted, 1.0));
        draw_text(dc, &brush, &fmt.chip, &format!("{}/3", model.focus.len()), rect_f(x1 - 30.0, sy + 6.0, x1 - 8.0, sy + 20.0), rgba(t.muted_2, 1.0));
        for (i, f) in model.focus.iter().enumerate() {
            let ry = sy + 24.0 + i as f32 * 29.0;
            let cy = ry + 12.5;
            let dot = |cx: f32, r: f32| D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r };
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.canvas, 1.0));
                dc.FillRoundedRectangle(&rrect(x0 + 8.0, ry, x1 - 8.0, ry + 25.0, 8.0), &brush);
                brush.SetColor(&rgba(t.ink, 0.15));
                dc.FillEllipse(&dot(x0 + 23.0, 7.0), &brush);
                brush.SetColor(&rgba(f.swatch, 1.0));
                dc.FillEllipse(&dot(x0 + 40.0, 4.0), &brush);
            }
            draw_text(dc, &brush, &fmt.status, &f.title, rect_f(x0 + 50.0, ry, x1 - 32.0, ry + 25.0), rgba(t.ink, 1.0));
            // SAFETY: brush valid.
            unsafe { brush.SetColor(&rgba(t.st_warn, 1.0)) };
            icons::draw(dc, &brush, Icon::Star, x1 - 27.0, cy - 5.0, 10.0);
            hits.push((Hit::FocusCheck(i), min_hit_box(x0 + 23.0, cy, 14.0)));
        }
        nav_top = sy + h + 9.0;
    }
    let nav_bot = nav_top + TAB_BAR_H;
    let completed_idx = model.tabs.iter().position(|tab| tab.id == "completed");
    let has_completed = completed_idx.is_some();
    let scroll_area_w = inner_w - if has_completed { TAB_COMPLETED_W + GAP } else { 0.0 };

    let mut scroll_tabs: Vec<(usize, f32)> = Vec::new();
    for (i, tab) in model.tabs.iter().enumerate() {
        if Some(i) == completed_idx {
            continue;
        }
        let (_, tw, _) = measure_text(dw, &fmt.tab, &tab.title, 200.0)?;
        scroll_tabs.push((i, (tw + 24.0).max(46.0)));
    }

    let raw_sum: f32 = scroll_tabs.iter().map(|(_, w)| *w).sum::<f32>()
        + GAP * scroll_tabs.len().saturating_sub(1) as f32;
    let extra = (scroll_area_w - raw_sum).max(0.0);
    let per_tab_extra = if !scroll_tabs.is_empty() && extra > 0.0 {
        extra / scroll_tabs.len() as f32
    } else {
        0.0
    };

    // Compute tab rects and auto-shift horizontally so active tab is visible.
    let mut tab_rects: Vec<(usize, f32, f32)> = Vec::with_capacity(scroll_tabs.len());
    let mut cur_x = 0.0;
    let mut active_span = (0.0_f32, 0.0_f32);
    for (idx, w) in scroll_tabs {
        let tw = w + per_tab_extra;
        if model.tabs[idx].id == model.active {
            active_span = (cur_x, cur_x + tw);
        }
        tab_rects.push((idx, cur_x, cur_x + tw));
        cur_x += tw + GAP;
    }
    let total_tabs_w = (cur_x - GAP).max(0.0);
    let max_tab_scroll = (total_tabs_w - scroll_area_w).max(0.0);
    let mut tab_shift = model.tab_scroll;
    if model.tab_reveal {
        // bring the newly picked tab into view, with a small margin
        tab_shift = tab_shift.min(active_span.0 - 12.0).max(active_span.1 + 12.0 - scroll_area_w);
    }
    let tab_shift = tab_shift.clamp(0.0, max_tab_scroll);

    let mut active_tab_color = 0xd9e3ac_u32;
    for tab in &model.tabs {
        if tab.id == model.active {
            active_tab_color = tab.color;
            break;
        }
    }

    // Feed backdrop (starts at nav_bot - 1.0 to close subpixel seam).
    let feed_top = nav_bot - 1.0;
    let feed_bot = model.panel_h - PANEL_PAD;
    let square = match model.active.as_str() {
        "all" => Some(x0),
        "completed" => Some(x1 - FEED_CORNER),
        _ => None,
    };
    draw_feed_backdrop(dc, &brush, x0, feed_top, x1, feed_bot, active_tab_color, t, square)?;

    // Draw scrollable tabs clipped to nav row.
    let nav_clip = rect_f(x0, nav_top - 2.0, x0 + scroll_area_w, nav_bot + 1.0);
    // SAFETY: balanced by PopAxisAlignedClip below.
    unsafe { dc.PushAxisAlignedClip(&nav_clip, D2D1_ANTIALIAS_MODE_ALIASED) };
    let mut tab_hits: Vec<(Hit, [f32; 4])> = Vec::new();
    for (idx, lx, rx) in tab_rects {
        let tx0 = x0 + lx - tab_shift;
        let tx1 = x0 + rx - tab_shift;
        if tx1 <= x0 || tx0 >= x0 + scroll_area_w {
            continue;
        }
        let tab = &model.tabs[idx];
        let is_active = tab.id == model.active;
        let is_hov = model.hover == Some(Hit::Tab(idx));
        let alpha = if is_active {
            1.0
        } else if is_hov {
            0.95
        } else {
            0.70
        };
        let fill = rgba(tab.color, alpha);
        if is_active {
            // Top-rounded 10, flat bottom connecting to feed.
            let rr = rrect(tx0, nav_top, tx1, nav_bot + TAB_FILLET, TAB_FILLET);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&fill);
                dc.FillRoundedRectangle(&rr, &brush);
            }
            if tab.id != "all" && tx0 > x0 + 2.0 {
                icons::draw(dc, &brush, Icon::FilletTop, tx0 - TAB_FILLET + 1.0, nav_bot - TAB_FILLET, TAB_FILLET);
            }
            if tx1 < x0 + scroll_area_w - 2.0 {
                draw_fillet_right(dc, &brush, tx1 - 1.0, nav_bot - TAB_FILLET, TAB_FILLET);
            }
            draw_text(
                dc,
                &brush,
                &fmt.tab,
                &tab.title,
                rect_f(tx0 + 6.0, nav_top, tx1 - 6.0, nav_bot - 6.0),
                rgba(t.on_card, 1.0),
            );
            tab_hits.push((Hit::Tab(idx), [tx0.max(x0), nav_top, tx1.min(x0 + scroll_area_w), nav_bot]));
        } else {
            let ty0 = nav_bot - 6.0 - TAB_INACTIVE_H;
            let ty1 = nav_bot - 6.0;
            let rr = rrect(tx0, ty0, tx1, ty1, CARD_R);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&fill);
                dc.FillRoundedRectangle(&rr, &brush);
            }
            draw_text(
                dc,
                &brush,
                &fmt.tab,
                &tab.title,
                rect_f(tx0 + 6.0, ty0, tx1 - 6.0, ty1),
                rgba(t.on_card, alpha),
            );
            tab_hits.push((Hit::Tab(idx), [tx0.max(x0), ty0, tx1.min(x0 + scroll_area_w), ty1]));
        }
    }
    for (show, from, to) in [
        (tab_shift > 0.5, x0, x0 + 12.0),
        (tab_shift < max_tab_scroll - 0.5, x0 + scroll_area_w, x0 + scroll_area_w - 20.0),
    ] {
        if show {
            fade(dc, t.canvas, from, to, nav_top - 2.0, nav_bot - 1.0)?;
        }
    }
    // SAFETY: balances PushAxisAlignedClip above.
    unsafe { dc.PopAxisAlignedClip() };

    // Completed tab pinned on the right (width 32).
    // SAFETY: balanced by PopAxisAlignedClip after the completed tab.
    unsafe { dc.PushAxisAlignedClip(&rect_f(x0, nav_top - 2.0, x1, nav_bot), D2D1_ANTIALIAS_MODE_ALIASED) };
    if let Some(ci) = completed_idx {
        let tab = &model.tabs[ci];
        let cx0 = x1 - TAB_COMPLETED_W;
        let is_active = tab.id == model.active;
        let is_hov = model.hover == Some(Hit::Tab(ci));
        let alpha = if is_active {
            1.0
        } else if is_hov {
            0.95
        } else {
            0.70
        };
        let fill = rgba(tab.color, alpha);
        if is_active {
            let rr = rrect(cx0, nav_top, x1, nav_bot + TAB_FILLET, TAB_FILLET);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&fill);
                dc.FillRoundedRectangle(&rr, &brush);
            }
            icons::draw(dc, &brush, Icon::FilletTop, cx0 - TAB_FILLET + 1.0, nav_bot - TAB_FILLET, TAB_FILLET);
            // SAFETY: brush valid.
            unsafe { brush.SetColor(&rgba(t.on_card, 1.0)) };
            icons::draw(dc, &brush, Icon::Check, cx0 + (TAB_COMPLETED_W - 14.0) * 0.5, nav_top + (TAB_BAR_H - 6.0 - 14.0) * 0.5, 14.0);
            tab_hits.push((Hit::Tab(ci), [cx0, nav_top, x1, nav_bot]));
        } else {
            let ty0 = nav_bot - 6.0 - TAB_INACTIVE_H;
            let ty1 = nav_bot - 6.0;
            let rr = rrect(cx0, ty0, x1, ty1, CARD_R);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&fill);
                dc.FillRoundedRectangle(&rr, &brush);
                brush.SetColor(&rgba(t.on_card, alpha));
            }
            icons::draw(dc, &brush, Icon::Check, cx0 + (TAB_COMPLETED_W - 14.0) * 0.5, ty0 + (TAB_INACTIVE_H - 14.0) * 0.5, 14.0);
            tab_hits.push((Hit::Tab(ci), [cx0, ty0, x1, ty1]));
        }
    }

    // SAFETY: balances the completed-tab clip.
    unsafe { dc.PopAxisAlignedClip() };

    // ---- Feed cards (2-column CSS grid) ----
    // cards scroll inside the padding, so the tint band under the tabs stays visible
    let feed_rect = [x0, feed_top + FEED_PAD_TOP, x1, feed_bot - FEED_PAD_BOT];
    let gx0 = x0 + FEED_PAD_X;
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
    let mut faded = None;
    let feed_res = (|| -> Result<()> {
        if model.cards.is_empty() {
            let ey = feed_top + FEED_PAD_TOP;
            let eh = if model.active == "completed" { 52.0 } else { 72.0 };
            let box_rr = rrect(gx0, ey, gx0 + grid_w, ey + eh, CARD_R);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(t.surface, 1.0));
                dc.FillRoundedRectangle(&box_rr, &brush);
            }
            if model.active == "completed" {
                draw_text(
                    dc,
                    &brush,
                    &fmt.empty_sub,
                    "Belum ada catatan atau tugas selesai.",
                    rect_f(gx0 + 12.0, ey, gx0 + grid_w - 12.0, ey + eh),
                    rgba(t.muted, 1.0),
                );
            } else {
                let title = if model.done_today > 0 {
                    "Semua beres"
                } else {
                    "Belum ada tugas aktif"
                };
                let sub = if model.done_today > 0 {
                    format!("{} selesai hari ini", model.done_today)
                } else {
                    "Belum ada tugas selesai hari ini".to_string()
                };
                draw_text(
                    dc,
                    &brush,
                    &fmt.empty_title,
                    title,
                    rect_f(gx0 + 12.0, ey + 14.0, gx0 + grid_w - 12.0, ey + 34.0),
                    rgba(t.ink, 1.0),
                );
                draw_text(
                    dc,
                    &brush,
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
            Vec::with_capacity(model.cards.len());
        let mut num_rows = 0usize;

        for card in &model.cards {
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
        let scroll = model.scroll.clamp(0.0, content_max_scroll);

        faded = push_fade(dc, feed_rect, scroll > 0.5, scroll < content_max_scroll - 0.5)?;
        for (i, (r, c, cs, rs, mc)) in places.iter().enumerate() {
            let card = &model.cards[i];
            let cx0 = gx0 + (*c as f32) * (col_w + GAP);
            let cw = if *cs == 2 { grid_w } else { col_w };
            let cx1 = cx0 + cw;
            let cy0 = feed_top + FEED_PAD_TOP + row_y[*r] - scroll;
            let ch = if *rs == 2 {
                row_h[*r] + GAP + row_h[*r + 1]
            } else {
                row_h[*r]
            };
            let cy1 = cy0 + ch;
            if cy1 < feed_rect[1] || cy0 > feed_rect[3] {
                continue;
            }

            let op = if card.done { 0.75 } else { 1.0 };
            let ink_on = rgba(t.on_card, op);
            let card_hov = matches!(
                model.hover,
                Some(Hit::Card(ci)) | Some(Hit::Check(ci)) | Some(Hit::Title(ci)) | Some(Hit::SubCheck(ci, _)) | Some(Hit::SubTitle(ci, _)) if ci == i
            );

            let rr = rrect(cx0, cy0, cx1, cy1, CARD_R);
            // SAFETY: dc and brush valid.
            unsafe {
                brush.SetColor(&rgba(card.color, op));
                dc.FillRoundedRectangle(&rr, &brush);
                if card_hov {
                    brush.SetColor(&rgba(t.on_card, 0.16));
                    dc.DrawRoundedRectangle(&rr, &brush, 1.0, None);
                }
            }
            if let Some(hr) = clip_rect([cx0, cy0, cx1, cy1], feed_rect) {
                hits.push((Hit::Card(i), hr));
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
                        &brush,
                    );
                    brush.SetColor(&rgba(0xf4d18c, 1.0));
                }
                icons::draw(dc, &brush, Icon::Star, sx - 5.0, sy - 5.0, 10.0);
            }

            let draw_pills = |dc: &ID2D1DeviceContext,
                              brush: &ID2D1SolidColorBrush,
                              rx_end: f32,
                              mid_y: f32|
             -> f32 {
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

            let sub_top = if card.is_note {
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
                        &brush,
                    );
                }
                if card.done {
                    // SAFETY: brush valid.
                    unsafe { brush.SetColor(&rgba(0xffffff, op)) };
                    icons::draw(dc, &brush, Icon::Check, chk_cx - 5.0, chk_cy - 5.0, 10.0);
                }
                if let Some(hr) = clip_rect(min_hit_box(chk_cx, chk_cy, 16.0), feed_rect) {
                    hits.push((Hit::Check(i), hr));
                }

                let up = card.label.to_uppercase();
                let lbl_rx = draw_pills(dc, &brush, rx, chk_cy);
                draw_text(
                    dc,
                    &brush,
                    &fmt.label_note,
                    &up,
                    rect_f(lx + 22.0, cy0 + 8.0, lbl_rx.max(lx + 24.0), cy0 + 24.0),
                    rgba(t.on_card, 0.75 * op),
                );

                let ty = cy0 + 28.0;
                draw_layout(dc, &brush, &mc.title, card.title.encode_utf16().count(), lx, ty, ink_on, card.done)?;
                if let Some(hr) = clip_rect([lx, ty, rx, ty + mc.title_h], feed_rect) {
                    hits.push((Hit::Title(i), hr));
                }
                let mut cur_y = ty + mc.title_h;
                if let Some((ref nl, nh)) = mc.notes {
                    cur_y += 2.0;
                    draw_layout(
                        dc,
                        &brush,
                        nl,
                        card.notes.encode_utf16().count(),
                        lx,
                        cur_y,
                        rgba(t.on_card, 0.90 * op),
                        card.done,
                    )?;
                    cur_y += nh;
                }
                cur_y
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
                        &brush,
                    );
                }
                if card.done {
                    // SAFETY: brush valid.
                    unsafe { brush.SetColor(&rgba(0xffffff, op)) };
                    icons::draw(dc, &brush, Icon::Check, chk_cx - 4.0, chk_cy - 4.0, 8.0);
                }
                if let Some(hr) = clip_rect(min_hit_box(chk_cx, chk_cy, 14.0), feed_rect) {
                    hits.push((Hit::Check(i), hr));
                }

                let tx = lx + 22.0;
                let ty = cy0 + 8.0;
                let trx = rx - if has_star { 20.0 } else { 0.0 };
                draw_layout(dc, &brush, &mc.title, card.title.encode_utf16().count(), tx, ty, ink_on, card.done)?;
                if let Some(hr) = clip_rect([tx, ty, trx, ty + mc.title_h], feed_rect) {
                    hits.push((Hit::Title(i), hr));
                }
                let mut cur_y = ty + mc.title_h;
                if let Some((ref nl, nh)) = mc.notes {
                    cur_y += 2.0;
                    draw_layout(
                        dc,
                        &brush,
                        nl,
                        card.notes.encode_utf16().count(),
                        tx,
                        cur_y,
                        rgba(t.on_card, 0.80 * op),
                        card.done,
                    )?;
                    cur_y += nh;
                }

                // Footer row anchored to bottom of card.
                let fy_mid = cy1 - 8.0 - 8.0;
                let lbl_rx = draw_pills(dc, &brush, rx, fy_mid);
                let up = card.label.to_uppercase();
                draw_text(
                    dc,
                    &brush,
                    &fmt.label_todo,
                    &up,
                    rect_f(lx + 20.0, fy_mid - 8.0, lbl_rx.max(lx + 22.0), fy_mid + 8.0),
                    rgba(t.on_card, 0.75 * op),
                );
                cur_y.max(ty + 16.0)
            };

            if !card.subs.is_empty() {
                let lx = cx0 + if card.is_note { 12.0 } else { 10.0 };
                let rx = cx1 - if card.is_note { 12.0 } else { 10.0 };
                let div_sy = sub_top + 6.0;
                // SAFETY: dc and brush valid.
                unsafe {
                    brush.SetColor(&rgba(t.on_card, 0.10 * op));
                    dc.FillRectangle(&rect_f(lx, div_sy, rx, div_sy + 1.0), &brush);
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
                            &brush,
                        );
                    }
                    if sub.done {
                        // SAFETY: brush valid.
                        unsafe { brush.SetColor(&rgba(0xffffff, op)) };
                        icons::draw(dc, &brush, Icon::Check, scx - 4.0, scy - 4.0, 8.0);
                    }
                    if let Some(hr) = clip_rect(min_hit_box(scx, scy, 12.0), feed_rect) {
                        hits.push((Hit::SubCheck(i, si), hr));
                    }
                    let stx = lx + 18.0;
                    let sop = if sub.done { 0.75 * op } else { op };
                    draw_layout(dc, &brush, sl, sub.title.encode_utf16().count(), stx, sy + 1.0, rgba(t.on_card, sop), sub.done)?;
                    if let Some(hr) = clip_rect([stx, sy, rx, sy + sh], feed_rect) {
                        hits.push((Hit::SubTitle(i, si), hr));
                    }
                    sy += sh + 4.0;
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

    // Header and tabs sit above scrolled cards (last hit wins).
    hits.extend(tab_hits);
    hits.push((Hit::Sync, [st_x, hy, st_max_x.max(st_x + 20.0), hy + HEADER_H]));
    hits.push((Hit::Sync, [sync_x, btn_y, sync_x + 28.0, btn_y + 28.0]));
    hits.push((Hit::Pin, [pin_x, btn_y, pin_x + 28.0, btn_y + 28.0]));
    hits.push((Hit::Close, [close_x, btn_y, close_x + 28.0, btn_y + 28.0]));

    Ok(Layout {
        content_max_scroll,
        hits,
        feed: feed_rect,
        nav: [x0, nav_top, x1, nav_bot],
        tab_scroll: tab_shift,
        max_tab_scroll,
    })
}
