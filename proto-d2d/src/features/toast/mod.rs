//! Floating undo toast pill drawn over the bottom of the panel.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect};

const TOAST_H: f32 = 34.0;
const TOAST_PAD_X: f32 = 8.0;
const TOAST_GAP_BOTTOM: f32 = 8.0;
const HIT_BODY: u8 = 0;
const HIT_UNDO: u8 = 1;
const UNDO_LABEL: &str = "Urungkan";

#[derive(Default)]
pub struct Toast;

impl Feature for Toast {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let Some(text) = data.toast.as_deref() else {
            return Ok(());
        };
        let t = f.theme;
        let left = f.x0 + TOAST_PAD_X;
        let right = f.x1 - TOAST_PAD_X;
        let bottom = f.bottom - TOAST_GAP_BOTTOM;
        let top = bottom - TOAST_H;
        if right <= left {
            return Ok(());
        }

        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        let fmt_text = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 11.5, lead, mid, false, true)?;
        let fmt_btn = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, ctr, mid, false, false)?;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.ink, 1.0));
            f.dc.FillRoundedRectangle(&rrect(left, top, right, bottom, TOAST_H * 0.5), &f.brush);
        }

        let (_, btn_tw, _) = measure_text(f.dw, &fmt_btn, UNDO_LABEL, 120.0)?;
        let btn_w = btn_tw + 16.0;
        let btn_x1 = right - 6.0;
        let btn_x0 = (btn_x1 - btn_w).max(left + 12.0);
        let btn_y0 = top + 5.0;
        let btn_y1 = bottom - 5.0;
        let hov = f.hovered().map(|h| h.0) == Some(HIT_UNDO);
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.canvas, if hov { 0.14 + 0.10 * f.hover_t } else { 0.14 }));
            f.dc.FillRoundedRectangle(&rrect(btn_x0, btn_y0, btn_x1, btn_y1, 12.0), &f.brush);
        }
        draw_text(
            f.dc,
            &f.brush,
            &fmt_btn,
            UNDO_LABEL,
            rect_f(btn_x0, btn_y0, btn_x1, btn_y1),
            rgba(t.canvas, 1.0),
        );

        let text_r = btn_x0 - 8.0;
        if text_r > left + 12.0 {
            draw_text(
                f.dc,
                &f.brush,
                &fmt_text,
                text,
                rect_f(left + 12.0, top, text_r, bottom),
                rgba(t.canvas, 1.0),
            );
        }

        // Body hit swallows clicks so they do not reach cards underneath; button hit wins on top.
        f.hit(HIT_BODY, 0, 0, [left, top, right, bottom]);
        f.hit(HIT_UNDO, 0, 0, [btn_x0, btn_y0, btn_x1, btn_y1]);
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        (hit.kind == HIT_UNDO).then_some(Action::Undo)
    }
}
