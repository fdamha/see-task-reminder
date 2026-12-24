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
use crate::icons::{self, Icon};
use crate::paint::mix_hex;
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED;

pub const BOUNCE: f32 = 6.0;
pub const WIN_W: f32 = BOUNCE + PANEL_W + 10.0; // bounce 6 + panel 368 + 10 gap = 384
pub const PANEL_W: f32 = 368.0;
/// The panel is flush with the screen edge: it is the notch, grown.
pub const PANEL_X: f32 = WIN_W - PANEL_W;
pub const MIN_H: f32 = 320.0;
pub const NOTCH_W: f32 = 22.0;
pub const NOTCH_H: f32 = 144.0; // body 116 + 14 concave fillet top & bottom
pub const NOTCH_BODY_H: f32 = 116.0;
pub const NOTCH_FILLET: f32 = 14.0;
pub const PANEL_PAD: f32 = 10.0;
const PANEL_R: f32 = 24.0;
pub const NOTCH_BG: u32 = 0x0a0a0a;
/// Height of the quick-capture bar, centred on the notch.
const CAPTURE_H: f32 = 88.0;

/// Top of the quick-capture bar: centred on the notch, inside the window.
pub fn capture_top(notch_y: f32, win_h: f32) -> f32 {
    (notch_y + (NOTCH_H - CAPTURE_H) * 0.5).min(win_h - CAPTURE_H).max(0.0)
}

pub fn capture_region(scale: f32, notch_y: f32, win_h: f32) -> Vec<RECT> {
    let y = capture_top(notch_y, win_h);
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

/// Open: the panel is at `panel_y`, `panel_h` tall. Closed: `panel_y` is the notch top.
pub fn region_rects(open: bool, scale: f32, panel_y: f32, panel_h: f32) -> Vec<RECT> {
    if !open {
        let ny = panel_y;
        return vec![px_rect(WIN_W - NOTCH_W, ny, WIN_W, ny + NOTCH_H, scale)];
    }
    let ear = |top: f32| px_rect(WIN_W - NOTCH_FILLET, top, WIN_W, top + NOTCH_FILLET, scale);
    vec![
        px_rect(PANEL_X, panel_y, WIN_W, panel_y + panel_h, scale),
        ear(panel_y - NOTCH_FILLET),
        ear(panel_y + panel_h),
    ]
}

/// The notch with a reminder on it: its glow needs room, and the card more.
pub fn card_region(scale: f32, notch_y: f32, wide: bool) -> Vec<RECT> {
    let left = if wide { 0.0 } else { WIN_W - NOTCH_W - PANEL_PAD };
    vec![px_rect(left, (notch_y - PANEL_PAD).max(0.0), WIN_W, notch_y + NOTCH_H + PANEL_PAD, scale)]
}

/// Inside `card_region` but off the tab or card: only light there, so clicks are for the app behind.
pub fn glow_only(x: f32, y: f32, notch_y: f32, grow: f32, wide: bool) -> bool {
    let left = if wide { 0.0 } else { WIN_W - NOTCH_W - PANEL_PAD };
    let lit = x >= left && x <= WIN_W && y >= notch_y - PANEL_PAD && y <= notch_y + NOTCH_H + PANEL_PAD;
    lit && !on_card(x, y, notch_y, grow)
}

/// Window DIPs inside the tab (`grow` 0) or the card as far as it has grown.
pub fn on_card(x: f32, y: f32, notch_y: f32, grow: f32) -> bool {
    let left = WIN_W - (NOTCH_W + (PANEL_W - NOTCH_W) * grow);
    x >= left && x <= WIN_W && y >= notch_y && y <= notch_y + NOTCH_H
}

pub fn hit_notch(x: i32, y: i32, scale: f32, ny: f32) -> bool {
    if scale <= 0.0 {
        return false;
    }
    let dx = x as f32 / scale;
    let dy = y as f32 / scale;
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
    let px = if data.capture { BOUNCE } else { PANEL_X };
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
    // the open panel grows out of the notch: its content rides the left edge and fades in, so both read as one object
    let morph = !collapsed && !data.capture;
    let shape = morph.then(|| {
        let mix = |from: f32, to: f32| from + (to - from) * v;
        let notch_y = data.notch_y + NOTCH_FILLET;
        let top = mix(notch_y, data.panel_y);
        let bottom = mix(notch_y + NOTCH_BODY_H, data.panel_y + data.panel_h);
        let left = mix(WIN_W - NOTCH_W, PANEL_X);
        // only the left corners round: the right side runs off the window
        let r = mix(NOTCH_FILLET, PANEL_R);
        (rrect(left, top, WIN_W + r, bottom, r), top, bottom, left - PANEL_X)
    });
    let content = if morph { ((v - 0.3) / 0.6).clamp(0.0, 1.0) } else { 1.0 };
    let fill = mix_hex(t.canvas, NOTCH_BG, v.min(1.0));
    // focus mode dims the notch; the shape must land at the same strength
    let solid = if data.dim { (0.45 + 0.55 * v).min(1.0) } else { 1.0 };
    if let Some((rr, top, bottom, _)) = &shape {
        // SAFETY: dc and brush valid.
        unsafe {
            f.brush.SetColor(&rgba(fill, solid));
            dc.FillRoundedRectangle(rr, &f.brush);
        }
        icons::draw(dc, &f.brush, Icon::FilletTop, WIN_W - NOTCH_FILLET, top - 13.0, NOTCH_FILLET);
        icons::draw(dc, &f.brush, Icon::FilletBottom, WIN_W - NOTCH_FILLET, bottom - 1.0, NOTCH_FILLET);
        // SAFETY: popped below, after the content.
        unsafe { dc.PushAxisAlignedClip(&rr.rect, D2D1_ANTIALIAS_MODE_ALIASED) };
    }
    let mut err: Result<()> = Ok(());
    // drawn even while still invisible: the cards measure the height the shape grows to
    if !collapsed || data.capture || content > 0.0 {
        // every feature draws from y = 0; a shorter panel is just shifted down
        // SAFETY: dc is active.
        let dx = shape.as_ref().map_or(0.0, |s| s.3);
        let dy = if collapsed { 0.0 } else { data.panel_y };
        unsafe { dc.SetTransform(&Matrix3x2::translation(dx, dy)) };
        for (i, feature) in list.iter_mut().enumerate() {
            if feature.capture() == data.capture && (data.capture || feature.collapsed() == collapsed) {
                f.owner = i;
                if let Err(e) = feature.draw(&mut f, data) {
                    err = Err(e);
                    break;
                }
            }
        }
        if err.is_ok() && data.tooltip {
            err = draw_tooltip(&mut f);
        }
        // SAFETY: dc is active.
        unsafe { dc.SetTransform(&Matrix3x2::identity()) };
    }
    if let Some((rr, ..)) = &shape {
        // fading is a veil of the panel's own colour: no layer texture to pay for
        // SAFETY: dc and brush valid; matches the push above.
        unsafe {
            if content < 1.0 && err.is_ok() {
                f.brush.SetColor(&rgba(fill, 1.0 - content));
                dc.FillRoundedRectangle(rr, &f.brush);
            }
            dc.PopAxisAlignedClip();
        }
        // the notch's own marks come back as the shape lands on it
        if v < 0.12 && err.is_ok() {
            for feature in list.iter_mut().filter(|x| x.collapsed()) {
                if let Err(e) = feature.draw(&mut f, data) {
                    err = Err(e);
                    break;
                }
            }
        }
    }
    err?;
    Ok(f.hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_around_the_notch_is_not_the_notch() {
        let (ny, tab) = (100.0, WIN_W - NOTCH_W);
        // the tab itself
        assert!(!glow_only(tab + 1.0, ny + 1.0, ny, 0.0, false));
        // left of, above and below the tab
        assert!(glow_only(tab - 5.0, ny + 70.0, ny, 0.0, false));
        assert!(glow_only(tab + 5.0, ny - 5.0, ny, 0.0, false));
        assert!(glow_only(tab + 5.0, ny + NOTCH_H + 5.0, ny, 0.0, false));
        // outside the region altogether
        assert!(!glow_only(tab - 20.0, ny + 70.0, ny, 0.0, false));
        assert!(!glow_only(tab + 5.0, ny - 20.0, ny, 0.0, false));
        // the grown card, and the strip left of it
        assert!(!glow_only(WIN_W - PANEL_W + 1.0, ny + 70.0, ny, 1.0, true));
        assert!(glow_only(5.0, ny + 70.0, ny, 1.0, true));
    }
}
