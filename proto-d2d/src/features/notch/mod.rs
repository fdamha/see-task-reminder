//! Collapsed screen-edge notch: open task count and urgency color, or the deadline reminder.

mod card;
mod file;

use windows::core::Result;
use windows_numerics::{Matrix3x2, Vector2};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};

use crate::data::{Shared, Urgency};
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, rect_f, rgba, rrect};
use crate::ui;

use card::RED;

/// First task's name top to bottom, with "+N" under it, in place of the open-task number.
fn draw_reminder(f: &mut Frame, data: &Shared, nx: f32, body_top: f32, body_bot: f32, a: f32) -> Result<()> {
    let Some(first) = data.reminder.first() else { return Ok(()) };
    let fmt = f.format(
        Face::Display,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        10.5,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        false,
        true,
    )?;
    let more = data.reminder.len() - 1;
    let top = body_top + 31.0;
    let bot = body_bot - if more > 0 { 33.0 } else { 20.0 };
    let (cx, cy, half) = (nx + ui::NOTCH_W * 0.5, (top + bot) * 0.5, (bot - top) * 0.5);
    let mut prev = Matrix3x2::default();
    // SAFETY: f.dc is valid inside BeginDraw/EndDraw; restored right after the text.
    unsafe {
        f.dc.GetTransform(&mut prev);
        f.dc.SetTransform(&(Matrix3x2::rotation_around(90.0, Vector2 { X: cx, Y: cy }) * prev));
    }
    let r = rect_f(cx - half, cy - ui::NOTCH_W * 0.5, cx + half, cy + ui::NOTCH_W * 0.5);
    draw_text(f.dc, &f.brush, &fmt, &first.title, r, rgba(RED, a));
    // SAFETY: f.dc is valid.
    unsafe { f.dc.SetTransform(&prev) };
    if more > 0 {
        let label = if more > 99 { "99+".to_string() } else { format!("+{more}") };
        draw_text(f.dc, &f.brush, &fmt, &label, rect_f(nx, body_bot - 32.0, ui::WIN_W, body_bot - 19.0), rgba(RED, a));
    }
    Ok(())
}

#[derive(Default)]
pub struct Notch {
    file: file::Card,
}

impl Notch {
    /// The file's notes own the card: there is no deadline, or their line was clicked.
    fn file_front(&self, data: &Shared) -> bool {
        data.file.as_ref().is_some_and(|v| !v.notes.is_empty()) && (data.reminder.is_empty() || self.file.front)
    }
}

impl Feature for Notch {
    fn collapsed(&self) -> bool {
        true
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        if hit.kind >= file::FIRST_HIT {
            self.file.click(hit, data)
        } else {
            card::click(hit, data)
        }
    }

    fn press(&mut self, hit: Hit, _x: f32, y: f32, _data: &Shared) -> bool {
        self.file.press(hit, y)
    }

    fn drag(&mut self, _x: f32, y: f32) -> bool {
        self.file.drag(y)
    }

    fn release(&mut self, _x: f32, _y: f32, _data: &Shared) -> Option<Action> {
        self.file.release()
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
        let ny = data.notch_y;
        let body_top = ny + ui::NOTCH_FILLET;
        let body_bot = body_top + ui::NOTCH_BODY_H;
        // Focus mode dims the closed notch; a card that was opened is read at full strength.
        let a = if data.dim { 0.45 + 0.55 * data.card } else { 1.0 };
        let bg = rgba(ui::NOTCH_BG, a);
        let fg = rgba(0xf5f1e8, a);

        let remind = !data.reminder.is_empty();
        if data.card <= 0.0 {
            self.file.closed();
        }
        let notes = data.file.as_ref().filter(|v| !v.notes.is_empty());
        let front = self.file_front(data);
        let lit = notes.map(|v| file::color(data, v));
        if remind || (notes.is_some() && (data.card > 0.0 || data.glow > 0.0)) {
            let hovered = f.hovered().and_then(|(kind, ..)| {
                let button = if front { kind.checked_sub(file::FIRST_HIT) } else { Some(kind) };
                card::BTN_YS.get(button? as usize).copied()
            });
            let (color, glow) = match (front, lit) {
                // grown, the card is readable: its line stays even when the light is out
                (true, Some(color)) => (color, if data.card > 0.0 { data.glow.max(0.6) } else { data.glow }),
                _ => (RED, 1.0),
            };
            card::shape(f, data, a, color, glow, hovered)?;
            if data.card > 0.0 {
                return match notes.filter(|_| front) {
                    Some(view) => self.file.content(f, data, view, a),
                    None => card::content(f, data, a),
                };
            }
        } else {
            // Extend right edge by radius so only left corners round.
            let rr = rrect(nx, body_top, ui::WIN_W + 14.0, body_bot, 14.0);
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&bg);
                f.dc.FillRoundedRectangle(&rr, &f.brush);
            }
            icons::draw(f.dc, &f.brush, Icon::FilletTop, ui::WIN_W - ui::NOTCH_FILLET, body_top - 13.0, ui::NOTCH_FILLET);
            icons::draw(f.dc, &f.brush, Icon::FilletBottom, ui::WIN_W - ui::NOTCH_FILLET, body_bot - 1.0, ui::NOTCH_FILLET);
        }

        // Top icon (py-3 = 12px padding).
        let (icon, tint) = match lit.filter(|_| data.glow > 0.0) {
            _ if remind => (Icon::Clock, rgba(RED, a)),
            Some(color) => (Icon::Clip, rgba(color, a)),
            None => (Icon::Note, fg),
        };
        // SAFETY: f.brush is valid.
        unsafe { f.brush.SetColor(&tint) };
        icons::draw(f.dc, &f.brush, icon, nx + (ui::NOTCH_W - 14.0) * 0.5, body_top + 13.0, 14.0);

        if remind {
            draw_reminder(f, data, nx, body_top, body_bot, a)?;
        } else if data.open_count > 0 {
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
        // a deadline wins the tab; a paperclip says the file has notes too
        if let Some(color) = lit.filter(|_| remind) {
            // SAFETY: f.brush is valid.
            unsafe { f.brush.SetColor(&rgba(color, a)) };
            icons::draw(f.dc, &f.brush, Icon::Clip, nx + (ui::NOTCH_W - 11.0) * 0.5, body_bot - 19.0, 11.0);
            return Ok(());
        }
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(0xf5f1e8, 0.35 * a));
            f.dc.FillRoundedRectangle(&pill, &f.brush);
        }
        Ok(())
    }
}
