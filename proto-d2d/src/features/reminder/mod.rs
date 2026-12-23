//! Banner in the panel for unanswered deadline reminders.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, mix_hex, rect_f, rgba, rrect, CARD_R};

const HEAD_H: f32 = 30.0;
const ROW_H: f32 = 26.0;
const ROW_STEP: f32 = 29.0;
const MORE_H: f32 = 16.0;
const MAX_ROWS: usize = 3;
const BTN_H: f32 = 20.0;
const LABEL_MAX_W: f32 = 84.0;
/// Room kept under the banner for the tab strip, one card and the quick-add row.
const BELOW_H: f32 = 180.0;
const HIT_LATER: u8 = 0;
const HIT_ACK: u8 = 1;
const HIT_SHOW: u8 = 2;

#[derive(Default)]
pub struct Banner {
    /// Task ids of the rows as drawn, so a click hits what was on screen.
    ids: Vec<String>,
    min_h: f32,
}

impl Feature for Banner {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        self.ids.clear();
        self.min_h = 0.0;
        if data.reminder.is_empty() {
            return Ok(());
        }
        let t = f.theme;
        let (x0, x1) = (f.x0, f.x1);
        let rows = data.reminder.len().min(MAX_ROWS);
        let more = data.reminder.len() - rows;
        let y = f.top + 6.0;
        let h = HEAD_H + rows as f32 * ROW_STEP + if more > 0 { MORE_H } else { 0.0 } + 3.0;

        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let head_fmt = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, lead, mid, false, false)?;
        let label_fmt = f.format(Face::Body, DWRITE_FONT_WEIGHT_BOLD, 10.0, lead, mid, false, true)?;
        let title_fmt = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, lead, mid, false, true)?;
        let btn_fmt = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, DWRITE_TEXT_ALIGNMENT_CENTER, mid, false, false)?;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, y, x1, y + h, CARD_R), &f.brush);
            f.brush.SetColor(&rgba(t.st_warn, 1.0));
        }
        icons::draw(f.dc, &f.brush, Icon::Clock, x0 + 10.0, y + (HEAD_H - 13.0) * 0.5, 13.0);
        draw_text(f.dc, &f.brush, &head_fmt, "Pengingat", rect_f(x0 + 28.0, y, x1 - 70.0, y + HEAD_H), rgba(t.st_warn, 1.0));

        let hov = f.hovered();
        let hover_t = f.hover_t;
        let button = |f: &mut Frame, r: [f32; 4], text: &str, hovered: bool| {
            let bg = if hovered { mix_hex(t.surface_hover, t.surface_strong, hover_t) } else { t.surface_strong };
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(bg, 1.0));
                f.dc.FillRoundedRectangle(&rrect(r[0], r[1], r[2], r[3], BTN_H * 0.5), &f.brush);
            }
            draw_text(f.dc, &f.brush, &btn_fmt, text, rect_f(r[0], r[1], r[2], r[3]), rgba(t.ink, 1.0));
        };

        let by = y + (HEAD_H - BTN_H) * 0.5;
        let later = [x1 - 62.0, by, x1 - 8.0, by + BTN_H];
        button(f, later, "Nanti", hov == Some((HIT_LATER, 0, 0)));
        f.hit(HIT_LATER, 0, 0, later);
        f.tip("Ingatkan lagi pada waktu berikutnya");

        let ack_w = measure_text(f.dw, &btn_fmt, "Sudah tahu", 160.0)?.1.ceil() + 16.0;
        for (i, alert) in data.reminder.iter().take(rows).enumerate() {
            let ry = y + HEAD_H + i as f32 * ROW_STEP;
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(t.canvas, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0 + 6.0, ry, x1 - 6.0, ry + ROW_H, 8.0), &f.brush);
            }
            let ack_y = ry + (ROW_H - BTN_H) * 0.5;
            let ack = [x1 - 9.0 - ack_w, ack_y, x1 - 9.0, ack_y + BTN_H];
            let label_w = measure_text(f.dw, &label_fmt, &alert.label, 200.0)?.1.ceil().min(LABEL_MAX_W);
            let label_x = x0 + 14.0;
            let title_x = label_x + label_w + 8.0;
            draw_text(f.dc, &f.brush, &label_fmt, &alert.label, rect_f(label_x, ry, label_x + label_w + 1.0, ry + ROW_H), rgba(t.st_warn, 1.0));
            let title_alpha = if hov == Some((HIT_SHOW, i, 0)) { 1.0 - 0.15 * hover_t } else { 1.0 };
            draw_text(f.dc, &f.brush, &title_fmt, &alert.title, rect_f(title_x, ry, ack[0] - 8.0, ry + ROW_H), rgba(t.ink, title_alpha));
            button(f, ack, "Sudah tahu", hov == Some((HIT_ACK, i, 0)));
            f.hit(HIT_SHOW, i, 0, [x0 + 6.0, ry, ack[0] - 4.0, ry + ROW_H]);
            f.tip("Buka tugas");
            f.hit(HIT_ACK, i, 0, ack);
            f.tip("Tutup pengingat tugas ini");
            self.ids.push(alert.task_id.clone());
        }

        if more > 0 {
            let my = y + HEAD_H + rows as f32 * ROW_STEP;
            draw_text(f.dc, &f.brush, &label_fmt, &format!("+{more} lagi"), rect_f(x0 + 14.0, my, x1 - 8.0, my + MORE_H), rgba(t.muted, 1.0));
        }

        // a little more than the focus section's own 1 DIP offset
        f.top = y + h + 5.0;
        // the focus section sits between the banner and the tabs
        let focused = data.cache.starred_task_ids.len().min(3);
        let focus_h = if focused > 0 { 36.0 + focused as f32 * 29.0 } else { 0.0 };
        self.min_h = f.top + focus_h + BELOW_H;
        Ok(())
    }

    fn min_height(&self) -> f32 {
        self.min_h
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_LATER => Some(Action::RemindLater),
            HIT_ACK => Some(Action::RemindAck(self.ids.get(hit.a)?.clone())),
            _ => Some(Action::ShowTask(self.ids.get(hit.a)?.clone())),
        }
    }
}
