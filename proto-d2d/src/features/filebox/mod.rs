//! In the panel: the file in front, the folder it came from and its notes.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::data::Shared;
use crate::filemem::FileView;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect, CARD_R};

const HEAD_H: f32 = 28.0;
const ROW_H: f32 = 24.0;
const MAX_ROWS: usize = 3;
const FOLDER_MAX_W: f32 = 120.0;
const HIT_NOTE: u8 = 0;
const HIT_PICK: u8 = 1;
const HIT_OPEN: u8 = 2;
/// Room kept under the box for the tab strip, one card and the quick-add row.
const BELOW_H: f32 = 180.0;

#[derive(Default)]
pub struct FileBox {
    /// Task ids of the rows as drawn.
    ids: Vec<String>,
    /// Full file paths of the folder-choice rows as drawn.
    picks: Vec<String>,
    /// First task id of each "Masih terbuka" row.
    open: Vec<String>,
    min_h: f32,
}

impl Feature for FileBox {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        self.ids.clear();
        self.picks.clear();
        self.open.clear();
        self.min_h = 0.0;
        self.front(f, data)?;
        self.others(f, data)?;
        if !self.ids.is_empty() || !self.open.is_empty() || data.file.is_some() {
            let focused = data.cache.starred_task_ids.len().min(3);
            let focus_h = if focused > 0 { 36.0 + focused as f32 * 29.0 } else { 0.0 };
            self.min_h = f.top + focus_h + BELOW_H;
        }
        Ok(())
    }

    fn min_height(&self) -> f32 {
        self.min_h
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_PICK => Some(Action::PickFolder(self.picks.get(hit.a)?.clone())),
            HIT_OPEN => Some(Action::ShowTask(self.open.get(hit.a)?.clone())),
            _ => Some(Action::ShowTask(self.ids.get(hit.a)?.clone())),
        }
    }
}

/// Open linked files other than the one in the box above.
fn elsewhere(data: &Shared) -> Vec<&FileView> {
    let shown = |id: &str| data.file.as_ref().is_some_and(|v| v.notes.iter().any(|n| n.id == id));
    data.open.iter().filter(|v| v.notes.iter().any(|n| !shown(&n.id))).collect()
}

impl FileBox {
    fn front(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let Some(view) = &data.file else { return Ok(()) };
        let t = f.theme;
        let (x0, x1) = (f.x0, f.x1);
        let ask = view.choices.len().min(MAX_ROWS);
        let rows = view.notes.len().min(if ask > 0 { 1 } else { MAX_ROWS });
        let more = view.notes.len() - rows;
        let ask_h = if ask > 0 { (ask + 1) as f32 * ROW_H } else { 0.0 };
        let y = f.top + 6.0;
        let pad = if rows > 0 || ask > 0 { 4.0 } else { 0.0 };
        let h = HEAD_H + ask_h + rows as f32 * ROW_H + if more > 0 { 16.0 } else { 0.0 } + pad;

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
        if ask > 0 {
            let py = y + HEAD_H;
            draw_text(f.dc, &f.brush, &line, "File ini dari folder mana?", rect_f(x0 + 12.0, py, x1 - 10.0, py + ROW_H), rgba(t.muted, 1.0));
            for (i, path) in view.choices.iter().take(ask).enumerate() {
                let ry = py + (i + 1) as f32 * ROW_H;
                let alpha = if hov == Some((HIT_PICK, i, 0)) { 1.0 - 0.2 * f.hover_t } else { 1.0 };
                draw_text(f.dc, &f.brush, &line, &place(path), rect_f(x0 + 12.0, ry, x1 - 10.0, ry + ROW_H), rgba(t.ink, alpha));
                f.hit(HIT_PICK, i, 0, [x0 + 6.0, ry, x1 - 6.0, ry + ROW_H]);
                f.tip("Pilih folder ini");
                self.picks.push(path.clone());
            }
        }
        for (i, note) in view.notes.iter().take(rows).enumerate() {
            let ry = y + HEAD_H + ask_h + i as f32 * ROW_H;
            let project = data.tabs.iter().find(|tab| tab.id == note.project_id);
            let alpha = if hov == Some((HIT_NOTE, i, 0)) { 1.0 - 0.2 * f.hover_t } else { 1.0 };
            // a note from a namesake elsewhere says which folder it came from, and gets more room for it
            let from = view.from.get(i).and_then(Option::as_deref);
            let tag_x = if from.is_some() { x1 - 154.0 } else { x1 - 94.0 };
            draw_text(f.dc, &f.brush, &line, &note.title, rect_f(x0 + 12.0, ry, tag_x - 6.0, ry + ROW_H), rgba(t.ink, alpha));
            let title = project.map(|p| p.title.as_str());
            let tag: Vec<&str> = from.into_iter().chain(title).collect();
            let color = project.map_or(t.muted, |p| p.color);
            draw_text(f.dc, &f.brush, &side, &tag.join(" · "), rect_f(tag_x, ry, x1 - 10.0, ry + ROW_H), rgba(color, 1.0));
            f.hit(HIT_NOTE, i, 0, [x0 + 6.0, ry, x1 - 6.0, ry + ROW_H]);
            f.tip("Buka tugas");
            self.ids.push(note.id.clone());
        }
        if more > 0 {
            let my = y + HEAD_H + ask_h + rows as f32 * ROW_H;
            draw_text(f.dc, &f.brush, &line, &format!("+{more} lagi"), rect_f(x0 + 12.0, my, x1 - 10.0, my + 16.0), rgba(t.muted, 1.0));
        }

        f.top = y + h + 5.0;
        Ok(())
    }

    /// "Masih terbuka": the other linked files still open, a row each, without the breathing.
    fn others(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let views = elsewhere(data);
        if views.is_empty() {
            return Ok(());
        }
        let t = f.theme;
        let (x0, x1) = (f.x0, f.x1);
        let rows = views.len().min(MAX_ROWS);
        let more = views.len() - rows;
        let y = f.top + 6.0;
        let h = HEAD_H + rows as f32 * ROW_H + if more > 0 { 16.0 } else { 0.0 } + 4.0;

        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let head = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0, lead, mid, false, true)?;
        let side = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.0, DWRITE_TEXT_ALIGNMENT_TRAILING, mid, false, true)?;
        let line = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, lead, mid, false, true)?;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, y, x1, y + h, CARD_R), &f.brush);
        }
        draw_text(f.dc, &f.brush, &head, "Masih terbuka", rect_f(x0 + 12.0, y, x1 - 10.0, y + HEAD_H), rgba(t.muted, 1.0));
        let hov = f.hovered();
        for (i, view) in views.iter().take(rows).enumerate() {
            let ry = y + HEAD_H + i as f32 * ROW_H;
            let alpha = if hov == Some((HIT_OPEN, i, 0)) { 1.0 - 0.2 * f.hover_t } else { 1.0 };
            let Some(note) = view.notes.first() else { continue };
            let text = match view.notes.len() {
                1 => note.title.clone(),
                n => format!("{} (+{})", note.title, n - 1),
            };
            draw_text(f.dc, &f.brush, &line, &text, rect_f(x0 + 12.0, ry, x1 - 130.0, ry + ROW_H), rgba(t.ink, alpha));
            draw_text(f.dc, &f.brush, &side, &view.name, rect_f(x1 - 124.0, ry, x1 - 10.0, ry + ROW_H), rgba(t.muted, 1.0));
            f.hit(HIT_OPEN, i, 0, [x0 + 6.0, ry, x1 - 6.0, ry + ROW_H]);
            f.tip("Buka tugas");
            self.open.push(note.id.clone());
        }
        if more > 0 {
            let my = y + HEAD_H + rows as f32 * ROW_H;
            draw_text(f.dc, &f.brush, &line, &format!("+{more} file lagi"), rect_f(x0 + 12.0, my, x1 - 10.0, my + 16.0), rgba(t.muted, 1.0));
        }
        f.top = y + h + 5.0;
        Ok(())
    }
}

/// "parent\folder" of a full file path.
// shortcut: two choices sharing their last two folders look alike; add a third part if that happens
fn place(path: &str) -> String {
    let dir = path.rsplit_once('\\').map_or(path, |(dir, _)| dir);
    let parts: Vec<&str> = dir.split('\\').collect();
    parts[parts.len().saturating_sub(2)..].join("\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_shows_its_last_two_folders() {
        assert_eq!(place(r"D:\Proyek\Waduk Sari\Denah.skp"), r"Proyek\Waduk Sari");
        assert_eq!(place(r"D:\RS TUV\Denah.skp"), r"D:\RS TUV");
        assert_eq!(place(r"D:\Denah.skp"), "D:");
    }

    #[test]
    fn a_file_comes_before_an_app_until_answered() {
        use crate::filemem::Glow;
        let view = |name: &str, glow| {
            let note = see_core::models::TaskItem { id: name.into(), project_id: "p".into(), title: name.into(), notes: None, due_date: None, parent_id: None, completed: false, completed_at: None };
            Some(FileView { id: name.into(), name: name.into(), folder: None, notes: vec![note], from: vec![None], glow, choices: Vec::new() })
        };
        let mut data = Shared::new(600.0);
        let noted = |d: &Shared| d.noted().map(|v| v.name.clone());
        (data.file, data.app) = (view("file", Glow::Breathe), view("app", Glow::Breathe));
        assert_eq!(noted(&data).as_deref(), Some("file"));
        data.file = view("file", Glow::Off);
        assert_eq!(noted(&data).as_deref(), Some("app"));
        data.app = view("app", Glow::Off);
        assert_eq!(noted(&data).as_deref(), Some("file"));
        data.file = None;
        assert_eq!(noted(&data), None);
    }

    #[test]
    fn a_choice_click_picks_the_folder_and_a_note_click_opens_it() {
        let mut fb = FileBox { ids: vec!["t1".into()], picks: vec![r"D:\RS TUV\Denah.skp".into()], open: vec!["t2".into()], min_h: 0.0 };
        let data = Shared::new(600.0);
        assert!(matches!(
            fb.click(Hit { owner: 0, kind: 1, a: 0, b: 0 }, [0.0; 4], &data),
            Some(Action::PickFolder(path)) if path == r"D:\RS TUV\Denah.skp"
        ));
        assert!(matches!(
            fb.click(Hit { owner: 0, kind: 0, a: 0, b: 0 }, [0.0; 4], &data),
            Some(Action::ShowTask(id)) if id == "t1"
        ));
        assert!(matches!(
            fb.click(Hit { owner: 0, kind: 2, a: 0, b: 0 }, [0.0; 4], &data),
            Some(Action::ShowTask(id)) if id == "t2"
        ));
        assert!(fb.click(Hit { owner: 0, kind: 1, a: 5, b: 0 }, [0.0; 4], &data).is_none());
    }
}
