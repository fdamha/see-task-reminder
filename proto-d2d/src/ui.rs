//! Panel parent: window geometry, the panel background and the feature draw loop.
use windows::core::Result;
use windows::Win32::Foundation::RECT;
use windows_numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER,
};

use crate::data::Shared;
use crate::features::{self, Face, Feature, Frame, Hit};
use crate::fonts::Fonts;
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect};
use crate::theme::{DARK, LIGHT};

pub const BOUNCE: f32 = 6.0;
pub const WIN_W: f32 = BOUNCE + PANEL_W + 10.0; // bounce 6 + panel 368 + 10 gap = 384
pub const PANEL_W: f32 = 368.0;
pub const MIN_H: f32 = 320.0;
pub const NOTCH_W: f32 = 22.0;
pub const NOTCH_H: f32 = 144.0; // body 116 + 14 concave fillet top & bottom
pub const NOTCH_BODY_H: f32 = 116.0;
pub const NOTCH_FILLET: f32 = 14.0;
pub const PANEL_PAD: f32 = 10.0;
const PANEL_R: f32 = 24.0;
/// Height of the quick-capture bar, centred on the notch.
const CAPTURE_H: f32 = 88.0;

pub fn capture_region(scale: f32, panel_h: f32) -> Vec<RECT> {
    let y = (panel_h - CAPTURE_H) * 0.5;
    vec![px_rect(BOUNCE, y, BOUNCE + PANEL_W, y + CAPTURE_H, scale)]
}

fn px_rect(left: f32, top: f32, right: f32, bottom: f32, scale: f32) -> RECT {
    RECT {
        left: (left * scale).floor() as i32,
        top: (top * scale).floor() as i32,
        right: (right * scale).ceil() as i32,
        bottom: (bottom * scale).ceil() as i32,
    }
}

pub fn notch_top(panel_h: f32) -> f32 {
    (panel_h - NOTCH_H) * 0.5
}

/// `panel_h` is the window height when closed, the panel height (at `panel_y`) when open.
pub fn region_rects(open: bool, scale: f32, panel_y: f32, panel_h: f32) -> Vec<RECT> {
    if !open {
        let ny = notch_top(panel_h);
        return vec![px_rect(WIN_W - NOTCH_W, ny, WIN_W, ny + NOTCH_H, scale)];
    }
    vec![px_rect(0.0, panel_y, BOUNCE + PANEL_W, panel_y + panel_h, scale)]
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

/// Tooltip of the hovered hit, above it (below when there is no room), inside the panel.
fn draw_tooltip(f: &mut Frame) -> Result<()> {
    let Some(hover) = f.hover else { return Ok(()) };
    let Some(text) = f.tips.iter().find(|(h, _)| *h == hover).map(|t| t.1) else { return Ok(()) };
    let Some(r) = f.hits.iter().rev().find(|(h, _)| *h == hover).map(|h| h.1) else { return Ok(()) };
    let fmt = f.format(
        Face::Body,
        DWRITE_FONT_WEIGHT_NORMAL,
        10.0,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        false,
        false,
    )?;
    let (_, tw, _) = measure_text(f.dw, &fmt, text, 240.0)?;
    let (w, h) = (tw + 16.0, 22.0);
    let x = ((r[0] + r[2] - w) * 0.5).min(f.x1 - w).max(f.x0);
    let y = if r[1] - h - 4.0 >= PANEL_PAD { r[1] - h - 4.0 } else { r[3] + 4.0 };
    let t = f.theme;
    let rr = rrect(x, y, x + w, y + h, 8.0);
    // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(t.popover, 1.0));
        f.dc.FillRoundedRectangle(&rr, &f.brush);
        f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1));
        f.dc.DrawRoundedRectangle(&rr, &f.brush, 1.0, None);
    }
    draw_text(f.dc, &f.brush, &fmt, text, rect_f(x, y, x + w, y + h), rgba(t.ink, 1.0));
    Ok(())
}

/// Draw one frame and return the clickable areas (later ones win).
pub fn draw(
    dc: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    fonts: &Fonts,
    value: f32,
    scale: f32,
    data: &Shared,
    hover: Option<Hit>,
    list: &mut [Box<dyn Feature>],
) -> Result<Vec<(Hit, [f32; 4])>> {
    let v = value.max(0.0);
    let t = if data.dark { &DARK } else { &LIGHT };
    let collapsed = !data.capture && v <= 0.0;
    let px = if data.capture { BOUNCE } else { BOUNCE + (1.0 - v) * (WIN_W - BOUNCE) };
    // SAFETY: dc is active between BeginDraw and EndDraw.
    let brush = unsafe { dc.CreateSolidColorBrush(&rgba(t.canvas, 1.0), None)? };
    let mut f = Frame {
        dc,
        dw,
        brush,
        theme: t,
        scale,
        fonts: features::font_collection(fonts),
        x0: px + PANEL_PAD,
        x1: px + PANEL_W - PANEL_PAD,
        top: PANEL_PAD,
        bottom: data.panel_h - PANEL_PAD,
        hover,
        hover_t: data.hover_t,
        hits: Vec::new(),
        owner: 0,
        tips: Vec::new(),
    };
    // every feature draws from y = 0; a shorter panel is just shifted down
    // SAFETY: dc is active.
    unsafe { dc.SetTransform(&Matrix3x2::translation(0.0, data.panel_y)) };
    if !collapsed && !data.capture {
        // SAFETY: dc and brush valid.
        unsafe {
            f.brush.SetColor(&rgba(t.canvas, 1.0));
            dc.FillRoundedRectangle(&rrect(px, 0.0, px + PANEL_W, data.panel_h, PANEL_R), &f.brush);
        }
    }
    for (i, feature) in list.iter_mut().enumerate() {
        if feature.capture() == data.capture && (data.capture || feature.collapsed() == collapsed) {
            f.owner = i;
            feature.draw(&mut f, data)?;
        }
    }
    if data.tooltip {
        draw_tooltip(&mut f)?;
    }
    // SAFETY: dc is active.
    unsafe { dc.SetTransform(&Matrix3x2::identity()) };
    Ok(f.hits)
}
