//! Floating undo toast pill drawn over the bottom of the panel.

use std::time::Instant;

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::anim::ease_out;
use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect};

const TOAST_H: f32 = 34.0;
const TOAST_PAD_X: f32 = 8.0;
const TOAST_GAP_BOTTOM: f32 = 8.0;
const ENTER_MS: f32 = 180.0;
const ENTER_DY: f32 = 6.0;
const COUNT_H: f32 = 2.5;
const HIT_BODY: u8 = 0;
const HIT_UNDO: u8 = 1;
const UNDO_LABEL: &str = "Urungkan";

#[derive(Default)]
pub struct Toast {
    /// Text on screen and when it appeared (restarts when the text changes).
    shown: Option<(String, Instant)>,
    toast_ms: u32,
    animate: bool,
    undo: bool,
}

impl Toast {
    fn age_ms(&self) -> f32 {
        self.shown.as_ref().map_or(0.0, |(_, t)| t.elapsed().as_secs_f32() * 1000.0)
    }
}

impl Feature for Toast {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let Some(text) = data.toast.as_deref() else {
            self.shown = None;
            return Ok(());
        };
        if self.shown.as_ref().map(|(s, _)| s.as_str()) != Some(text) {
            self.shown = Some((text.to_owned(), Instant::now()));
        }
        self.toast_ms = data.toast_ms;
        self.animate = data.animate;
        self.undo = data.toast_undo;
        let age = self.age_ms();
        let k = if self.animate { ease_out(age / ENTER_MS) } else { 1.0 };

        let t = f.theme;
        let left = f.x0 + TOAST_PAD_X;
        let right = f.x1 - TOAST_PAD_X;
        // Entrance: rises 6 DIP while fading in, snapped to whole pixels.
        let dy = ((1.0 - k) * ENTER_DY * f.scale).round() / f.scale;
        let bottom = f.bottom - TOAST_GAP_BOTTOM - dy;
        let top = bottom - TOAST_H;
        if right <= left {
            return Ok(());
        }

        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        // Without undo the text has the whole pill to itself, so it is centred.
        let text_align = if self.undo { lead } else { ctr };
        let fmt_text = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.5, text_align, mid, false, true)?;
        let fmt_btn = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, ctr, mid, false, false)?;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.ink, k));
            f.dc.FillRoundedRectangle(&rrect(left, top, right, bottom, TOAST_H * 0.5), &f.brush);
        }

        // Countdown line along the bottom; inset by the pill radius so it stays inside the rounded ends.
        if self.undo && self.toast_ms > 0 {
            let (frac, a) = if self.animate {
                ((age / self.toast_ms as f32).min(1.0), k)
            } else {
                (0.0, 0.45)
            };
            let inset = TOAST_H * 0.5;
            let x0 = left + inset;
            let x1 = x0 + (right - left - 2.0 * inset) * (1.0 - frac);
            // SAFETY: f.dc and f.brush are valid.
            unsafe {
                f.brush.SetColor(&rgba(t.canvas, a));
                f.dc.FillRectangle(&rect_f(x0, bottom - COUNT_H, x1, bottom), &f.brush);
            }
        }

        let mut text_r = right - 12.0;
        let mut btn = None;
        if self.undo {
            let (_, btn_tw, _) = measure_text(f.dw, &fmt_btn, UNDO_LABEL, 120.0)?;
            let btn_w = btn_tw + 16.0;
            let btn_x1 = right - 6.0;
            let btn_x0 = (btn_x1 - btn_w).max(left + 12.0);
            let btn_y0 = top + 5.0;
            let btn_y1 = bottom - 5.0;
            let hov = f.hovered().map(|h| h.0) == Some(HIT_UNDO);
            let btn_a = if hov { 0.14 + 0.10 * f.hover_t } else { 0.14 };
            // SAFETY: f.dc and f.brush are valid.
            unsafe {
                f.brush.SetColor(&rgba(t.canvas, btn_a * k));
                f.dc.FillRoundedRectangle(&rrect(btn_x0, btn_y0, btn_x1, btn_y1, 12.0), &f.brush);
            }
            draw_text(
                f.dc,
                &f.brush,
                &fmt_btn,
                UNDO_LABEL,
                rect_f(btn_x0, btn_y0, btn_x1, btn_y1),
                rgba(t.canvas, k),
            );
            text_r = btn_x0 - 8.0;
            btn = Some([btn_x0, btn_y0, btn_x1, btn_y1]);
        }

        if text_r > left + 12.0 {
            draw_text(
                f.dc,
                &f.brush,
                &fmt_text,
                text,
                rect_f(left + 12.0, top, text_r, bottom),
                rgba(t.canvas, k),
            );
        }

        // Body hit swallows clicks so they do not reach cards underneath; button hit wins on top.
        f.hit(HIT_BODY, 0, 0, [left, top, right, bottom]);
        if let Some(r) = btn {
            f.hit(HIT_UNDO, 0, 0, r);
        }
        Ok(())
    }

    fn animating(&self) -> bool {
        if !self.animate || self.shown.is_none() {
            return false;
        }
        let age = self.age_ms();
        (self.undo && age < self.toast_ms as f32) || age < ENTER_MS
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        (hit.kind == HIT_UNDO).then_some(Action::Undo)
    }
}
