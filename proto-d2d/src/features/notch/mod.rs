//! Collapsed screen-edge notch showing the open task count and urgency color.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};

use crate::data::{Shared, Urgency};
use crate::features::{Face, Feature, Frame};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, rect_f, rgba, rrect};
use crate::ui;

#[derive(Default)]
pub struct Notch;

impl Feature for Notch {
    fn collapsed(&self) -> bool {
        true
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let fmt = f.format(
            Face::Display,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            11.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            false,
        )?;
        let nx = ui::WIN_W - ui::NOTCH_W;
        let ny = ui::notch_top(data.win_h);
        let body_top = ny + ui::NOTCH_FILLET;
        let body_bot = body_top + ui::NOTCH_BODY_H;
        // Focus mode dims the whole notch.
        let a = if data.dim { 0.45 } else { 1.0 };
        let bg = rgba(ui::NOTCH_BG, a);
        let fg = rgba(0xf5f1e8, a);

        // Extend right edge by radius so only left corners round.
        let rr = rrect(nx, body_top, ui::WIN_W + 14.0, body_bot, 14.0);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&bg);
            f.dc.FillRoundedRectangle(&rr, &f.brush);
        }
        icons::draw(f.dc, &f.brush, Icon::FilletTop, ui::WIN_W - ui::NOTCH_FILLET, body_top - 13.0, ui::NOTCH_FILLET);
        icons::draw(f.dc, &f.brush, Icon::FilletBottom, ui::WIN_W - ui::NOTCH_FILLET, body_bot - 1.0, ui::NOTCH_FILLET);

        // Top document icon (py-3 = 12px padding).
        // SAFETY: f.brush is valid.
        unsafe { f.brush.SetColor(&fg) };
        icons::draw(f.dc, &f.brush, Icon::Note, nx + (ui::NOTCH_W - 14.0) * 0.5, body_top + 13.0, 14.0);

        if data.open_count > 0 {
            let label = if data.open_count > 99 {
                "99+".to_string()
            } else {
                format!("{:02}", data.open_count)
            };
            let urg = match data.urgency {
                Urgency::Overdue => 0xf87171,
                Urgency::Today => 0xfacc15,
                Urgency::Upcoming | Urgency::None => 0xf5f1e8,
            };
            draw_text(
                f.dc,
                &f.brush,
                &fmt,
                &label,
                rect_f(nx, body_top + 48.0, ui::WIN_W, body_bot - 30.0),
                rgba(urg, a),
            );
        }

        let pill = rrect(
            nx + (ui::NOTCH_W - 10.0) * 0.5,
            body_bot - 16.0,
            nx + (ui::NOTCH_W + 10.0) * 0.5,
            body_bot - 12.0,
            2.0,
        );
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(0xf5f1e8, 0.35 * a));
            f.dc.FillRoundedRectangle(&pill, &f.brush);
        }
        Ok(())
    }
}
