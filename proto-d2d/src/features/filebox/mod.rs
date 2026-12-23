//! In the panel: the file in front, the folder it came from and its notes.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect, CARD_R};

const HEAD_H: f32 = 28.0;
const ROW_H: f32 = 24.0;
const MAX_ROWS: usize = 3;
const FOLDER_MAX_W: f32 = 120.0;
/// Room kept under the box for the tab strip, one card and the quick-add row.
const BELOW_H: f32 = 180.0;

#[derive(Default)]
pub struct FileBox {
    /// Task ids of the rows as drawn.
    ids: Vec<String>,
    min_h: f32,
}

impl Feature for FileBox {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        self.ids.clear();
        self.min_h = 0.0;
        let Some(view) = &data.file else { return Ok(()) };
        let t = f.theme;
        let (x0, x1) = (f.x0, f.x1);
        let rows = view.notes.len().min(MAX_ROWS);
        let more = view.notes.len() - rows;
        let y = f.top + 6.0;
        let h = HEAD_H + rows as f32 * ROW_H + if more > 0 { 16.0 } else { 0.0 } + if rows > 0 { 4.0 } else { 0.0 };

        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let head = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, lead, mid, false, true)?;
        let side = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.0, DWRITE_TEXT_ALIGNMENT_TRAILING, mid, false, true)?;
        let line = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, mid, false, true)?;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, y, x1, y + h, CARD_R), &f.brush);
            f.brush.SetColor(&rgba(t.ink, 1.0));
        }
        icons::draw(f.dc, &f.brush, Icon::Clip, x0 + 10.0, y + (HEAD_H - 13.0) * 0.5, 13.0);
        let folder_w = match &view.folder {
            Some(folder) => {
                let w = measure_text(f.dw, &side, folder, FOLDER_MAX_W)?.1.ceil().min(FOLDER_MAX_W) + 1.0;
                draw_text(f.dc, &f.brush, &side, folder, rect_f(x1 - 10.0 - w, y, x1 - 10.0, y + HEAD_H), rgba(t.muted, 1.0));
                w + 8.0
            }
            None => 0.0,
        };
        draw_text(f.dc, &f.brush, &head, &view.name, rect_f(x0 + 28.0, y, x1 - 10.0 - folder_w, y + HEAD_H), rgba(t.ink, 1.0));

        let hov = f.hovered();
        for (i, note) in view.notes.iter().take(rows).enumerate() {
            let ry = y + HEAD_H + i as f32 * ROW_H;
            let project = data.tabs.iter().find(|tab| tab.id == note.project_id);
            let alpha = if hov == Some((0, i, 0)) { 1.0 - 0.2 * f.hover_t } else { 1.0 };
            // a note from a namesake elsewhere says which folder it came from, and gets more room for it
            let from = view.from.get(i).and_then(Option::as_deref);
            let tag_x = if from.is_some() { x1 - 154.0 } else { x1 - 94.0 };
            draw_text(f.dc, &f.brush, &line, &note.title, rect_f(x0 + 12.0, ry, tag_x - 6.0, ry + ROW_H), rgba(t.ink, alpha));
            let title = project.map(|p| p.title.as_str());
            let tag: Vec<&str> = from.into_iter().chain(title).collect();
            let color = project.map_or(t.muted, |p| p.color);
            draw_text(f.dc, &f.brush, &side, &tag.join(" · "), rect_f(tag_x, ry, x1 - 10.0, ry + ROW_H), rgba(color, 1.0));
            f.hit(0, i, 0, [x0 + 6.0, ry, x1 - 6.0, ry + ROW_H]);
            f.tip("Buka tugas");
            self.ids.push(note.id.clone());
        }
        if more > 0 {
            let my = y + HEAD_H + rows as f32 * ROW_H;
            draw_text(f.dc, &f.brush, &line, &format!("+{more} lagi"), rect_f(x0 + 12.0, my, x1 - 10.0, my + 16.0), rgba(t.muted, 1.0));
        }

        f.top = y + h + 5.0;
        let focused = data.cache.starred_task_ids.len().min(3);
        let focus_h = if focused > 0 { 36.0 + focused as f32 * 29.0 } else { 0.0 };
        self.min_h = f.top + focus_h + BELOW_H;
        Ok(())
    }

    fn min_height(&self) -> f32 {
        self.min_h
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        Some(Action::ShowTask(self.ids.get(hit.a)?.clone()))
    }
}
