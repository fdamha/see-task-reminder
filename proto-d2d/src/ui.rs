//! Panel parent: window geometry, the panel background and the feature draw loop.
use windows::core::Result;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;

use crate::data::Shared;
use crate::features::{self, Feature, Frame, Hit};
use crate::fonts::Fonts;
use crate::paint::{rgba, rrect};
use crate::theme::{DARK, LIGHT};

pub const BOUNCE: f32 = 6.0;
pub const WIN_W: f32 = BOUNCE + PANEL_W + 10.0; // bounce 6 + panel 368 + 10 gap = 384
pub const PANEL_W: f32 = 368.0;
pub const PANEL_H: f32 = 700.0;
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

pub fn region_rects(open: bool, scale: f32, panel_h: f32) -> Vec<RECT> {
    if !open {
        let ny = notch_top(panel_h);
        return vec![px_rect(WIN_W - NOTCH_W, ny, WIN_W, ny + NOTCH_H, scale)];
    }
    vec![px_rect(0.0, 0.0, BOUNCE + PANEL_W, panel_h, scale)]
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

/// Draw one frame and return the clickable areas (later ones win).
pub fn draw(
    dc: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    fonts: &Fonts,
    value: f32,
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
        fonts: features::font_collection(fonts),
        x0: px + PANEL_PAD,
        x1: px + PANEL_W - PANEL_PAD,
        top: PANEL_PAD,
        bottom: data.panel_h - PANEL_PAD,
        hover,
        hits: Vec::new(),
        owner: 0,
    };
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
    Ok(f.hits)
}
