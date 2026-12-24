//! In the panel: the file in front, the folder it came from and its notes, and "Sedang kerjakan
//! ini" to pick that file by hand.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit, Key};
use crate::filemem::{self, FileView};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect, CARD_R};

const HEAD_H: f32 = 28.0;
const ROW_H: f32 = 24.0;
const MAX_ROWS: usize = 3;
const FOLDER_MAX_W: f32 = 120.0;
const HIT_NOTE: u8 = 0;
const HIT_PICK: u8 = 1;
const HIT_LIST: u8 = 2;
const HIT_WORK: u8 = 3;
const HIT_DIALOG: u8 = 4;
const HIT_STOP: u8 = 5;
const HIT_OPEN: u8 = 6;
const MAX_WORKS: usize = 5;
const STOP_W: f32 = 58.0;
const SWAP_W: f32 = 40.0;
/// Room kept under the box for the tab strip, one card and the quick-add row.
const BELOW_H: f32 = 180.0;

#[derive(Default)]
pub struct FileBox {
    /// Task ids of the rows as drawn.
    ids: Vec<String>,
    /// Full file paths of the folder-choice rows as drawn.
    picks: Vec<String>,
    /// First task id of each "Masih terbuka" row.
    still_open: Vec<String>,
    min_h: f32,
    /// The "Sedang kerjakan ini" list is up.
    open: bool,
    /// The file shown was picked by hand.
    manual: bool,
    /// Linked files of the list rows as drawn.
    works: Vec<String>,
}

impl FileBox {
    /// Room for what is below, so a tall box makes the panel grow.
    fn reserve(&mut self, top: f32, data: &Shared) {
        let focused = data.cache.starred_task_ids.len().min(3);
        let focus_h = if focused > 0 { 36.0 + focused as f32 * 29.0 } else { 0.0 };
        self.min_h = top + focus_h + BELOW_H;
    }

    fn draw_list(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let t = f.theme;
        let (x0, x1, y) = (f.x0, f.x1, f.top + 6.0);
        self.works = filemem::linked(&data.cache).into_iter().take(MAX_WORKS).map(str::to_owned).collect();
        let h = HEAD_H + (self.works.len() + 1) as f32 * ROW_H + 4.0;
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
        let hov = f.hovered();
        let dim = |kind, i, hover_t: f32| if hov == Some((kind, i, 0)) { 1.0 - 0.2 * hover_t } else { 1.0 };
        draw_text(f.dc, &f.brush, &head, "Sedang kerjakan yang mana?", rect_f(x0 + 12.0, y, x1 - 10.0 - SWAP_W, y + HEAD_H), rgba(t.ink, 1.0));
        let close = [x1 - 10.0 - SWAP_W, y, x1 - 10.0, y + HEAD_H];
        draw_text(f.dc, &f.brush, &side, "Batal", rect_f(close[0], close[1], close[2], close[3]), rgba(t.muted, dim(HIT_LIST, 0, f.hover_t)));
        f.hit(HIT_LIST, 0, 0, close);
        for (i, link) in self.works.iter().enumerate() {
            let ry = y + HEAD_H + i as f32 * ROW_H;
            let mut parts = link.rsplit('\\');
            let name = parts.next().unwrap_or(link);
            draw_text(f.dc, &f.brush, &line, name, rect_f(x0 + 12.0, ry, x1 - 104.0, ry + ROW_H), rgba(t.ink, dim(HIT_WORK, i, f.hover_t)));
            draw_text(f.dc, &f.brush, &side, parts.next().unwrap_or_default(), rect_f(x1 - 98.0, ry, x1 - 10.0, ry + ROW_H), rgba(t.muted, 1.0));
            f.hit(HIT_WORK, i, 0, [x0 + 6.0, ry, x1 - 6.0, ry + ROW_H]);
        }
        let ry = y + HEAD_H + self.works.len() as f32 * ROW_H;
        draw_text(f.dc, &f.brush, &line, "Pilih file…", rect_f(x0 + 12.0, ry, x1 - 10.0, ry + ROW_H), rgba(t.ink, dim(HIT_DIALOG, 0, f.hover_t)));
        f.hit(HIT_DIALOG, 0, 0, [x0 + 6.0, ry, x1 - 6.0, ry + ROW_H]);
        f.top = y + h + 5.0;
        self.reserve(f.top, data);
        Ok(())
    }

    /// No file recognised: one slim row that opens the list.
    fn draw_button(&mut self, f: &mut Frame) -> Result<()> {
        let t = f.theme;
        let (x0, x1, y) = (f.x0, f.x1, f.top + 6.0);
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let line = f.format(Face::Body, DWRITE_FONT_WEIGHT_NORMAL, 10.5, DWRITE_TEXT_ALIGNMENT_LEADING, mid, false, true)?;
        let alpha = if f.hovered() == Some((HIT_LIST, 0, 0)) { 1.0 - 0.2 * f.hover_t } else { 1.0 };
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, y, x1, y + ROW_H, 12.0), &f.brush);
            f.brush.SetColor(&rgba(t.muted, 1.0));
        }
        icons::draw(f.dc, &f.brush, Icon::Clip, x0 + 10.0, y + (ROW_H - 12.0) * 0.5, 12.0);
        draw_text(f.dc, &f.brush, &line, "Sedang kerjakan ini…", rect_f(x0 + 28.0, y, x1 - 10.0, y + ROW_H), rgba(t.muted, alpha));
        f.hit(HIT_LIST, 0, 0, [x0, y, x1, y + ROW_H]);
        f.tip("Pilih sendiri file yang sedang dikerjakan");
        f.top = y + ROW_H;
        Ok(())
    }
}

impl Feature for FileBox {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        self.ids.clear();
        self.picks.clear();
        self.still_open.clear();
        self.min_h = 0.0;
        if self.open {
            return self.draw_list(f, data);
        }
        match &data.file {
            Some(_) => self.front(f, data)?,
            None => self.draw_button(f)?,
        }
        self.others(f, data)
    }

    fn min_height(&self) -> f32 {
        self.min_h
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_PICK => Some(Action::PickFolder(self.picks.get(hit.a)?.clone())),
            HIT_LIST => {
                self.open = !self.open;
                None
            }
            HIT_WORK => {
                let link = self.works.get(hit.a)?.clone();
                self.open = false;
                Some(Action::Work(Some(link)))
            }
            HIT_OPEN => Some(Action::ShowTask(self.still_open.get(hit.a)?.clone())),
            HIT_DIALOG => {
                self.open = false;
                Some(Action::PickWork)
            }
            HIT_STOP => Some(Action::Work(None)),
            _ => Some(Action::ShowTask(self.ids.get(hit.a)?.clone())),
        }
    }

    fn key(&mut self, key: Key, _data: &Shared) -> Option<Option<Action>> {
        (key == Key::Escape && std::mem::take(&mut self.open)).then_some(None)
    }

    fn manual_changed(&mut self, on: bool) {
        self.manual = on;
    }

    fn panel_opened(&mut self) {
        self.open = false;
    }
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
        let hov = f.hovered();
        // far right: stop the hand-picked file, or swap a wrongly recognised one
        let (kind, label, bw) = if self.manual { (HIT_STOP, "Berhenti", STOP_W) } else { (HIT_LIST, "Ganti", SWAP_W) };
        let button = [x1 - 8.0 - bw, y + 4.0, x1 - 8.0, y + HEAD_H - 4.0];
        let alpha = if hov == Some((kind, 0, 0)) { 1.0 - 0.2 * f.hover_t } else { 1.0 };
        if self.manual {
            // SAFETY: f.brush is valid.
            unsafe {
                f.brush.SetColor(&rgba(t.surface_strong, 1.0));
                f.dc.FillRoundedRectangle(&rrect(button[0], button[1], button[2], button[3], 10.0), &f.brush);
            }
        }
        let center = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, DWRITE_TEXT_ALIGNMENT_CENTER, mid, false, false)?;
        draw_text(f.dc, &f.brush, &center, label, rect_f(button[0], button[1], button[2], button[3]), rgba(if self.manual { t.ink } else { t.muted }, alpha));
        f.hit(kind, 0, 0, button);
        f.tip(if self.manual { "Kembali ke pengenalan otomatis" } else { "Pilih sendiri file yang sedang dikerjakan" });
        let right = button[0] - 6.0;
        let folder_w = match &view.folder {
            Some(folder) => {
                let w = measure_text(f.dw, &side, folder, FOLDER_MAX_W)?.1.ceil().min(FOLDER_MAX_W) + 1.0;
                draw_text(f.dc, &f.brush, &side, folder, rect_f(right - w, y, right, y + HEAD_H), rgba(t.muted, 1.0));
                w + 8.0
            }
            None => 0.0,
        };
        let name_x = if self.manual {
            let w = measure_text(f.dw, &center, "MANUAL", 80.0)?.1.ceil() + 1.0;
            draw_text(f.dc, &f.brush, &center, "MANUAL", rect_f(x0 + 28.0, y, x0 + 28.0 + w, y + HEAD_H), rgba(t.st_warn, 1.0));
            x0 + 34.0 + w
        } else {
            x0 + 28.0
        };
        draw_text(f.dc, &f.brush, &head, &view.name, rect_f(name_x, y, right - folder_w, y + HEAD_H), rgba(t.ink, 1.0));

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
        self.reserve(f.top, data);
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
            self.still_open.push(note.id.clone());
        }
        if more > 0 {
            let my = y + HEAD_H + rows as f32 * ROW_H;
            draw_text(f.dc, &f.brush, &line, &format!("+{more} file lagi"), rect_f(x0 + 12.0, my, x1 - 10.0, my + 16.0), rgba(t.muted, 1.0));
        }
        f.top = y + h + 5.0;
        self.reserve(f.top, data);
        Ok(())
    }
}

/// Open linked files other than the one in the box above.
fn elsewhere(data: &Shared) -> Vec<&FileView> {
    let shown = |id: &str| data.file.as_ref().is_some_and(|v| v.notes.iter().any(|n| n.id == id));
    data.open.iter().filter(|v| v.notes.iter().any(|n| !shown(&n.id))).collect()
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
            Some(FileView { id: name.into(), name: name.into(), folder: None, project: None, notes: vec![note], from: vec![None], glow, choices: Vec::new() })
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
        let mut fb = FileBox { ids: vec!["t1".into()], picks: vec![r"D:\RS TUV\Denah.skp".into()], ..FileBox::default() };
        let data = Shared::new(600.0);
        assert!(matches!(
            fb.click(Hit { owner: 0, kind: 1, a: 0, b: 0 }, [0.0; 4], &data),
            Some(Action::PickFolder(path)) if path == r"D:\RS TUV\Denah.skp"
        ));
        assert!(matches!(
            fb.click(Hit { owner: 0, kind: 0, a: 0, b: 0 }, [0.0; 4], &data),
            Some(Action::ShowTask(id)) if id == "t1"
        ));
        fb.still_open = vec!["t2".into()];
        assert!(matches!(
            fb.click(Hit { owner: 0, kind: HIT_OPEN, a: 0, b: 0 }, [0.0; 4], &data),
            Some(Action::ShowTask(id)) if id == "t2"
        ));
        assert!(fb.click(Hit { owner: 0, kind: 1, a: 5, b: 0 }, [0.0; 4], &data).is_none());
    }

    #[test]
    fn the_list_picks_a_file_and_stop_returns_to_recognising() {
        let data = Shared::new(600.0);
        let mut fb = FileBox { works: vec!["logo.psd".into()], ..FileBox::default() };
        let click = |fb: &mut FileBox, kind| fb.click(Hit { owner: 0, kind, a: 0, b: 0 }, [0.0; 4], &data);
        assert!(click(&mut fb, HIT_LIST).is_none() && fb.open);
        assert!(fb.key(Key::Escape, &data).is_some() && !fb.open);
        assert!(fb.key(Key::Escape, &data).is_none());
        click(&mut fb, HIT_LIST);
        assert!(matches!(click(&mut fb, HIT_WORK), Some(Action::Work(Some(f))) if f == "logo.psd"));
        assert!(!fb.open);
        assert!(matches!(click(&mut fb, HIT_DIALOG), Some(Action::PickWork)));
        assert!(matches!(click(&mut fb, HIT_STOP), Some(Action::Work(None))));
    }
}
