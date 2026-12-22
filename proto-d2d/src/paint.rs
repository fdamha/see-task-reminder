//! Shared drawing primitives for the features (1 CSS px = 1 DIP).
use std::{cell::RefCell, collections::HashMap};
use windows::core::{w, Interface, Result};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows_numerics::Vector2;

pub const CARD_R: f32 = 12.0;
pub const GAP: f32 = 6.0;
const CHECK_MIN_HIT: f32 = 20.0;

pub const fn rgba(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

pub fn mix_hex(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix_c = |x: u32, y: u32| -> u32 { (x as f32 * t + y as f32 * (1.0 - t)).round() as u32 };
    (mix_c((a >> 16) & 0xFF, (b >> 16) & 0xFF) << 16)
        | (mix_c((a >> 8) & 0xFF, (b >> 8) & 0xFF) << 8)
        | mix_c(a & 0xFF, b & 0xFF)
}

pub const fn rect_f(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

pub const fn rrect(left: f32, top: f32, right: f32, bottom: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect_f(left, top, right, bottom),
        radiusX: r,
        radiusY: r,
    }
}

pub fn min_hit_box(cx: f32, cy: f32, visual: f32) -> [f32; 4] {
    let half = visual.max(CHECK_MIN_HIT) * 0.5;
    [cx - half, cy - half, cx + half, cy + half]
}

pub fn clip_rect(a: [f32; 4], c: [f32; 4]) -> Option<[f32; 4]> {
    let r = [a[0].max(c[0]), a[1].max(c[1]), a[2].min(c[2]), a[3].min(c[3])];
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

type FormatKey = (usize, String, usize, i32, u32, i32, i32, bool, bool);

thread_local! {
    static FORMATS: RefCell<HashMap<FormatKey, IDWriteTextFormat>> = RefCell::default();
}

/// Drop cached formats (call after the graphics chain is rebuilt or the panel closes).
pub fn clear_cache() {
    FORMATS.with(|c| *c.borrow_mut() = HashMap::new());
}

/// Cached: the returned format is shared, callers must not call SetXxx on it.
pub fn make_format(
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
    // A cached format keeps its font collection alive, so the pointer is not reused.
    let key: FormatKey = (
        dw.as_raw() as usize,
        family.to_owned(),
        col.map_or(0, |c| c.as_raw() as usize),
        weight.0,
        size.to_bits(),
        h_align.0,
        v_align.0,
        wrap,
        ellipsis,
    );
    if let Some(fmt) = FORMATS.with(|c| c.borrow().get(&key).cloned()) {
        return Ok(fmt);
    }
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
    FORMATS.with(|c| c.borrow_mut().insert(key, fmt.clone()));
    Ok(fmt)
}

pub fn measure_text(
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

pub fn draw_text(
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

pub fn draw_layout(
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
