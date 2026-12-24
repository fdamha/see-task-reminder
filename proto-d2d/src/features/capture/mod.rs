//! Quick-capture bar (Alt+Shift+N): single-line input with date/project pills and hint below.

use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::data::Shared;
use crate::features::{Action, Clip, EditRequest, EditTarget, Face, Feature, Frame, Hit, NewTask};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, rect_f, rgba, rrect, GAP};
use crate::parse;
use crate::ui::{BOUNCE, PANEL_PAD, PANEL_W};

/// Total height (DIPs) of the quick-capture bar.
pub const H: f32 = 88.0;

const PANEL_R: f32 = 24.0;
const PAD_Y: f32 = 12.0;
const INPUT_H: f32 = 34.0;
const INPUT_R: f32 = 10.0;
const INPUT_PAD_X: f32 = 10.0;
const INPUT_TEXT_PAD_Y: f32 = 8.0;
const ROW_GAP: f32 = 8.0;
const PILL_H: f32 = 22.0;
const PILL_PAD_X: f32 = 8.0;
const MAX_PROJECT_PILL_W: f32 = 100.0;
const MAX_DATE_PILL_W: f32 = 96.0;
/// Date and time in one pill, e.g. "Hari ini · 14.00".
const MAX_WHEN_PILL_W: f32 = 112.0;
const DEFAULT_FILL: u32 = 0xd9e3ac;
const TODO_FILL: u32 = 0xd9e3ac;
const STAR_PILL_W: f32 = 24.0;
const STAR_FILL: u32 = 0xf4d18c;
const MAX_FILE_PILL_W: f32 = 120.0;
const CLIP_ICON_SZ: f32 = 12.0;
const MAX_LEN: usize = 1024;
const HINT_TEXT: &str = "Enter simpan · Esc batal · jam 14";

const HIT_INPUT: u8 = 1;
const HIT_PROJECT: u8 = 2;
const HIT_CLIP: u8 = 3;
/// The bar itself, so that every click inside it is seen before the editor reopens.
const HIT_BAR: u8 = 4;

#[derive(Default)]
pub struct Capture {
    draft: String,
    dismiss: parse::Dismiss,
    picked_id: Option<String>,
    last_project_id: Option<String>,
    rejected: Option<String>,
    /// What the next task is attached to, taken when the clip was turned on.
    file: Option<Clip>,
    /// The line last sent with a file, in case it comes back.
    sent: Option<(String, Clip)>,
    rejected_file: Option<Clip>,
}

fn normalize_line(s: &str) -> String {
    s.replace("\r\n", " ")
        .replace(['\r', '\n'], " ")
        .chars()
        .take(MAX_LEN)
        .collect()
}

fn bar_top(data: &Shared) -> f32 {
    crate::ui::capture_top(data.notch_y, data.panel_h)
}

fn input_box_rect(x0: f32, x1: f32, top: f32) -> [f32; 4] {
    let y0 = top + PAD_Y;
    [x0, y0, x1, y0 + INPUT_H]
}

fn input_text_rect(top: f32) -> [f32; 4] {
    let x0 = BOUNCE + PANEL_PAD;
    let x1 = BOUNCE + PANEL_W - PANEL_PAD;
    let b = input_box_rect(x0, x1, top);
    [
        b[0] + INPUT_PAD_X,
        b[1] + INPUT_TEXT_PAD_Y,
        b[2] - INPUT_PAD_X,
        b[3] - INPUT_TEXT_PAD_Y,
    ]
}

impl Capture {
    fn project_titles(data: &Shared) -> Vec<&str> {
        data.cache.projects.iter().map(|p| p.title.as_str()).collect()
    }

    fn parse_draft(&self, data: &Shared) -> parse::Tokens {
        let titles = Self::project_titles(data);
        parse::parse_line(&self.draft, &titles, &data.today, true, self.dismiss)
    }

    fn resolve_project_index(&self, parsed_project: Option<usize>, data: &Shared) -> Option<usize> {
        let projects = &data.cache.projects;
        if projects.is_empty() {
            return None;
        }
        if let Some(i) = parsed_project.filter(|&i| i < projects.len()) {
            return Some(i);
        }
        if let Some(id) = self.picked_id.as_deref() {
            if let Some(i) = projects.iter().position(|p| p.id == id) {
                return Some(i);
            }
        }
        if let Some(i) = projects.iter().position(|p| p.id == data.active) {
            return Some(i);
        }
        if let Some(id) = self.last_project_id.as_deref() {
            if let Some(i) = projects.iter().position(|p| p.id == id) {
                return Some(i);
            }
        }
        Some(0)
    }

    fn project_color(data: &Shared, project_id: &str) -> u32 {
        data.tabs
            .iter()
            .find(|t| t.id == project_id)
            .map_or(DEFAULT_FILL, |t| t.color)
    }

    fn edit_request(&self, data: &Shared, parsed_project: Option<usize>) -> Option<Action> {
        // no project, nothing to add to
        self.resolve_project_index(parsed_project, data)?;
        Some(Action::Edit(EditRequest {
            target: EditTarget::Capture,
            text: self.draft.clone(),
            rect: input_text_rect(bar_top(data)),
            color: DEFAULT_FILL,
            display: false,
            size: 12.0,
        }))
    }
}

impl Feature for Capture {
    fn capture(&self) -> bool {
        true
    }

    fn open_capture(&mut self, prefill: &str, data: &Shared) -> Option<Action> {
        if data.cache.projects.is_empty() {
            return None;
        }
        let source = if prefill.is_empty() {
            self.file = self.rejected_file.take().or(self.file.take());
            self.rejected.take().unwrap_or_default()
        } else {
            self.rejected = None;
            prefill.to_owned()
        };
        let line = normalize_line(&source);
        // reopened after a click on the bar: keep the picked project
        if line != self.draft {
            self.picked_id = None;
        }
        self.draft = line;
        self.dismiss = parse::Dismiss::default();
        let tokens = self.parse_draft(data);
        self.edit_request(data, tokens.project)
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let t = f.theme;
        let top = bar_top(data);
        let bot = top + H;
        let px0 = f.x0 - PANEL_PAD;
        let px1 = f.x1 + PANEL_PAD;
        let hov = f.hovered();

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.canvas, 1.0));
            f.dc.FillRoundedRectangle(&rrect(px0, top, px1, bot, PANEL_R), &f.brush);
        }
        // registered first: everything inside the bar wins
        f.hit(HIT_BAR, 0, 0, [px0, top, px1, bot]);

        let tokens = self.parse_draft(data);
        let target_idx = self.resolve_project_index(tokens.project, data);
        let target_project = target_idx.map(|i| &data.cache.projects[i]);
        let target_color = target_project.map_or(DEFAULT_FILL, |p| Self::project_color(data, &p.id));

        // One fixed fill: the open editor cannot change color while typing.
        let ib = input_box_rect(f.x0, f.x1, top);
        let in_rr = rrect(ib[0], ib[1], ib[2], ib[3], INPUT_R);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(DEFAULT_FILL, 1.0));
            f.dc.FillRoundedRectangle(&in_rr, &f.brush);
            if hov == Some((HIT_INPUT, 0, 0)) {
                f.brush.SetColor(&rgba(t.on_card, 0.28 * f.hover_t));
                f.dc.DrawRoundedRectangle(&in_rr, &f.brush, 1.0, None);
            }
        }

        let input_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_NORMAL,
            12.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;
        let (preview, alpha) = if self.draft.is_empty() {
            ("Tangkap cepat…", 0.55)
        } else {
            (self.draft.as_str(), 1.0)
        };
        draw_text(
            f.dc,
            &f.brush,
            &input_fmt,
            preview,
            rect_f(ib[0] + INPUT_PAD_X, ib[1], ib[2] - INPUT_PAD_X, ib[3]),
            rgba(t.on_card, alpha),
        );
        f.hit(HIT_INPUT, 0, 0, ib);

        // Bottom row stays outside the input box so the open editor never covers pills or hint.
        let row_y0 = ib[3] + ROW_GAP;
        let row_y1 = row_y0 + PILL_H;
        let mut right = f.x1;

        let pill_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            9.5,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;

        if let Some(proj) = target_project {
            let (_, tw, _) = measure_text(f.dw, &pill_fmt, &proj.title, 200.0)?;
            let pw = (tw + PILL_PAD_X * 2.0).min(MAX_PROJECT_PILL_W);
            let x0 = right - pw;
            let alpha = if hov == Some((HIT_PROJECT, 0, 0)) { 1.0 - 0.12 * f.hover_t } else { 1.0 };
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(target_color, alpha));
                f.dc.FillRoundedRectangle(&rrect(x0, row_y0, right, row_y1, PILL_H * 0.5), &f.brush);
            }
            draw_text(
                f.dc,
                &f.brush,
                &pill_fmt,
                &proj.title,
                rect_f(x0 + PILL_PAD_X * 0.5, row_y0, right - PILL_PAD_X * 0.5, row_y1),
                rgba(t.on_card, 1.0),
            );
            f.hit(HIT_PROJECT, 0, 0, [x0, row_y0, right, row_y1]);
            right = x0 - GAP;
        }

        if let Some(label) = parse::when_label(tokens.date.as_ref(), tokens.time.as_ref()) {
            let (_, tw, _) = measure_text(f.dw, &pill_fmt, &label, 140.0)?;
            let max_w = if tokens.time.is_some() { MAX_WHEN_PILL_W } else { MAX_DATE_PILL_W };
            let pw = (tw + PILL_PAD_X * 2.0).min(max_w);
            let x0 = right - pw;
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(TODO_FILL, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0, row_y0, right, row_y1, PILL_H * 0.5), &f.brush);
            }
            draw_text(
                f.dc,
                &f.brush,
                &pill_fmt,
                &label,
                rect_f(x0 + PILL_PAD_X * 0.5, row_y0, right - PILL_PAD_X * 0.5, row_y1),
                rgba(t.on_card, 1.0),
            );
            right = x0 - GAP;
        }

        if tokens.starred {
            let x0 = right - STAR_PILL_W;
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(STAR_FILL, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0, row_y0, right, row_y1, PILL_H * 0.5), &f.brush);
            }
            draw_text(f.dc, &f.brush, &pill_fmt, "★", rect_f(x0, row_y0, right, row_y1), rgba(t.on_card, 1.0));
            right = x0 - GAP;
        }

        // Paperclip: a round button, or a pill naming the file once it is on.
        if let Some(clip) = &self.file {
            let name = &clip.label();
            let (_, tw, _) = measure_text(f.dw, &pill_fmt, name, MAX_FILE_PILL_W)?;
            let pw = (tw + CLIP_ICON_SZ + 3.0 + PILL_PAD_X * 2.0).min(MAX_FILE_PILL_W);
            let x0 = right - pw;
            let ix = x0 + PILL_PAD_X * 0.75;
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(STAR_FILL, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0, row_y0, right, row_y1, PILL_H * 0.5), &f.brush);
                f.brush.SetColor(&rgba(t.on_card, 1.0));
            }
            icons::draw(f.dc, &f.brush, Icon::Clip, ix, row_y0 + (PILL_H - CLIP_ICON_SZ) * 0.5, CLIP_ICON_SZ);
            let text = rect_f(ix + CLIP_ICON_SZ + 3.0, row_y0, right - PILL_PAD_X * 0.5, row_y1);
            draw_text(f.dc, &f.brush, &pill_fmt, name, text, rgba(t.on_card, 1.0));
            f.hit(HIT_CLIP, 0, 0, [x0, row_y0, right, row_y1]);
            f.tip(clip.tip());
            right = x0 - GAP;
        } else if data.file.is_some() {
            let x0 = right - PILL_H;
            let inset = (PILL_H - CLIP_ICON_SZ) * 0.5;
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(if hov == Some((HIT_CLIP, 0, 0)) { t.surface_hover } else { t.surface }, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0, row_y0, right, row_y1, PILL_H * 0.5), &f.brush);
                f.brush.SetColor(&rgba(t.ink, 1.0));
            }
            icons::draw(f.dc, &f.brush, Icon::Clip, x0 + inset, row_y0 + inset, CLIP_ICON_SZ);
            f.hit(HIT_CLIP, 0, 0, [x0, row_y0, right, row_y1]);
            f.tip("Tempelkan ke file yang terbuka");
            right = x0 - GAP;
        }

        let hint_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_NORMAL,
            9.5,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;
        draw_text(
            f.dc,
            &f.brush,
            &hint_fmt,
            HINT_TEXT,
            rect_f(f.x0 + 2.0, row_y0, right.max(f.x0 + 2.0), row_y1),
            rgba(t.muted, 1.0),
        );
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_CLIP => {
                self.file = Clip::next(self.file.take(), data.file.as_ref());
                None
            }
            HIT_PROJECT => {
                let projects = &data.cache.projects;
                if !projects.is_empty() {
                    let tokens = self.parse_draft(data);
                    let cur = self.resolve_project_index(tokens.project, data).unwrap_or(0);
                    let next = (cur + 1) % projects.len();
                    self.picked_id = Some(projects[next].id.clone());
                }
                None
            }
            HIT_INPUT => {
                let tokens = self.parse_draft(data);
                self.edit_request(data, tokens.project)
            }
            _ => None,
        }
    }

    fn draft(&mut self, text: &str, submit: bool, data: &Shared) -> Option<Action> {
        self.draft = normalize_line(text);
        if !submit {
            return None;
        }
        let tokens = self.parse_draft(data);
        let idx = self.resolve_project_index(tokens.project, data)?;
        let title: String = tokens.title.trim().chars().take(MAX_LEN).collect();
        if title.is_empty() {
            return None;
        }
        let project_id = data.cache.projects[idx].id.clone();
        self.last_project_id = Some(project_id.clone());
        let due = tokens
            .date
            .map(|d| d.due_date)
            .or_else(|| (!data.today.is_empty()).then(|| data.today.clone()));
        let raw = std::mem::take(&mut self.draft);
        self.dismiss = parse::Dismiss::default();
        self.picked_id = None;
        self.sent = self.file.take().map(|f| (raw.clone(), f));
        Some(Action::Add(NewTask {
            file: self.sent.as_ref().map(|s| s.1.link()),
            time: tokens.time.map(|t| t.hhmm),
            project_id,
            title,
            notes: None,
            due,
            subtasks: Vec::new(),
            raw,
            starred: tokens.starred,
        }))
    }

    fn draft_rejected(&mut self, raw: &str) {
        if !raw.is_empty() {
            self.rejected = Some(raw.to_owned());
            self.rejected_file = self.sent.take().filter(|s| s.0 == raw).map(|s| s.1);
        }
    }

    /// The bar is opened anew: the last capture's file is not this one's.
    fn dismiss(&mut self) {
        self.file = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Link;
    use see_core::models::{AppCache, Project};

    fn shared_with_projects() -> Shared {
        let mut cache = AppCache::default();
        cache.projects = vec![
            Project { id: "p1".into(), title: "Kerja".into() },
            Project { id: "p2".into(), title: "Rumah".into() },
        ];
        let mut data = Shared::new(700.0);
        data.set_data(&cache, "2026-12-20");
        data
    }

    #[test]
    fn open_capture_requires_project_and_uses_rejected_prefill() {
        let mut cap = Capture::default();
        let empty = Shared::new(700.0);
        assert!(cap.open_capture("tes", &empty).is_none());

        let data = shared_with_projects();
        cap.draft_rejected("tersimpan\nbaris2");
        let Some(Action::Edit(req)) = cap.open_capture("", &data) else {
            panic!("expected Edit action");
        };
        assert!(matches!(req.target, EditTarget::Capture));
        assert_eq!(req.text, "tersimpan baris2");
        assert!(!req.display);
        assert_eq!(req.size, 12.0);
        assert_eq!(req.rect, input_text_rect(bar_top(&data)));
        assert!(req.rect[1] > bar_top(&data));
        assert!(req.rect[3] < bar_top(&data) + H);

        // Consumed once.
        let Some(Action::Edit(req2)) = cap.open_capture("", &data) else {
            panic!("expected Edit action");
        };
        assert_eq!(req2.text, "");
    }

    #[test]
    fn project_resolution_precedence_and_cycle() {
        let mut cap = Capture::default();
        let mut data = shared_with_projects();

        // Fallback to first project.
        assert_eq!(cap.resolve_project_index(None, &data), Some(0));

        // Last used by capture beats first.
        cap.last_project_id = Some("p2".into());
        assert_eq!(cap.resolve_project_index(None, &data), Some(1));

        // Active project beats last used.
        assert!(data.select_tab("p1"));
        assert_eq!(cap.resolve_project_index(None, &data), Some(0));

        // Clicking pill cycles forward.
        cap.click(Hit { owner: 0, kind: HIT_PROJECT, a: 0, b: 0 }, [0.0; 4], &data);
        assert_eq!(cap.resolve_project_index(None, &data), Some(1));

        // Parsed #tag wins over everything.
        assert_eq!(cap.resolve_project_index(Some(0), &data), Some(0));
    }

    #[test]
    fn submit_creates_todo_and_remembers_project() {
        let mut cap = Capture::default();
        let mut data = shared_with_projects();
        assert!(data.select_tab("p2"));

        assert!(cap.draft("   ", true, &data).is_none());

        let Some(Action::Add(task)) = cap.draft("Beli susu", true, &data) else {
            panic!("expected Add action");
        };
        assert_eq!(task.project_id, "p2");
        assert_eq!(task.title, "Beli susu");
        assert_eq!(task.due.as_deref(), Some("2026-12-20"));
        assert!(task.notes.is_none());
        assert!(task.subtasks.is_empty());
        assert_eq!(task.raw, "Beli susu");
        assert_eq!(cap.last_project_id.as_deref(), Some("p2"));

        let Some(Action::Add(dated)) = cap.draft("Kirim laporan besok", true, &data) else {
            panic!("expected Add action");
        };
        assert_eq!(dated.title, "Kirim laporan");
        assert_eq!(dated.due.as_deref(), Some("2026-12-21"));
        assert!(dated.time.is_none());

        let Some(Action::Add(timed)) = cap.draft("Telepon Budi jam 14", true, &data) else {
            panic!("expected Add action");
        };
        assert_eq!(timed.title, "Telepon Budi");
        assert_eq!(timed.due.as_deref(), Some("2026-12-20"));
        assert_eq!(timed.time.as_deref(), Some("14:00"));
    }

    #[test]
    fn a_task_is_attached_only_when_the_clip_is_on() {
        let mut cap = Capture::default();
        let mut data = shared_with_projects();
        data.file = Some(crate::filemem::FileView {
            project: Some(r"D:\Waduk Sari".into()),
            id: "D:/Waduk Sari/denah.dwg".into(),
            name: "denah.dwg".into(),
            folder: Some("Waduk Sari".into()),
            notes: Vec::new(),
            from: Vec::new(),
            choices: Vec::new(),
            glow: crate::filemem::Glow::Off,
        });
        let clip = Hit { owner: 0, kind: HIT_CLIP, a: 0, b: 0 };
        let send = |cap: &mut Capture, data: &Shared| match cap.draft("Cek pintu", true, data) {
            Some(Action::Add(task)) => task.file,
            _ => panic!("expected Add action"),
        };

        assert_eq!(send(&mut cap, &data), None);

        // a click reopens the editor and keeps the clip on
        cap.click(clip, [0.0; 4], &data);
        cap.open_capture("", &data);
        assert_eq!(send(&mut cap, &data), Some(Link::File("D:/Waduk Sari/denah.dwg".into())));
        assert_eq!(send(&mut cap, &data), None);

        // off, file, project, off
        cap.click(clip, [0.0; 4], &data);
        cap.click(clip, [0.0; 4], &data);
        assert_eq!(send(&mut cap, &data), Some(Link::Folder(r"D:\Waduk Sari".into())));
        for _ in 0..3 {
            cap.click(clip, [0.0; 4], &data);
        }
        assert_eq!(send(&mut cap, &data), None);

        // folder not surely known: no project step
        data.file.as_mut().unwrap().project = None;
        cap.click(clip, [0.0; 4], &data);
        cap.click(clip, [0.0; 4], &data);
        assert_eq!(send(&mut cap, &data), None);

        // closed without sending: the next capture starts off
        cap.click(clip, [0.0; 4], &data);
        cap.dismiss();
        cap.open_capture("", &data);
        assert_eq!(send(&mut cap, &data), None);
    }

    #[test]
    fn normalize_line_flattens_and_clamps() {
        let long = format!("a\r\nb\n{}", "x".repeat(MAX_LEN + 20));
        let norm = normalize_line(&long);
        assert!(!norm.contains('\n') && !norm.contains('\r'));
        assert_eq!(norm.chars().count(), MAX_LEN);
    }

    #[test]
    fn the_file_stays_until_the_bar_is_opened_anew() {
        let mut data = Shared::new(600.0);
        data.cache.projects.push(Project { id: "p".into(), title: "RS TUV".into() });
        let file = Clip { id: r"D:\Waduk Sari\Denah.skp".into(), name: "Denah · Waduk Sari".into(), folder: None, project: false };
        let mut cap = Capture { file: Some(file.clone()), ..Capture::default() };
        // the button released elsewhere: the bar reopens without a click
        cap.open_capture("", &data);
        assert_eq!(cap.file, Some(file.clone()));
        // a rejected line comes back with its file, even after the bar was closed
        assert!(matches!(cap.draft("revisi atap", true, &data), Some(Action::Add(t)) if t.file.is_some()));
        cap.draft_rejected("revisi atap");
        cap.dismiss();
        cap.open_capture("", &data);
        assert_eq!(cap.file, Some(file));
        cap.dismiss();
        assert_eq!(cap.file, None);
    }
}
