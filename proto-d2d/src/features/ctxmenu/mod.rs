//! Custom-drawn card context menu and inline snooze popover matching the webview UI.

use std::time::Instant;

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
use windows_numerics::Vector2;

use crate::data::Shared;
use crate::features::popover::{self, EDGE, HIT_BACKDROP};
use crate::features::{Action, Face, Feature, Frame, Hit, Key, Link, MenuRequest, Pick};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, mix_hex, rect_f, rgba, rrect};
use crate::snooze;

const MENU_W: f32 = 200.0;
/// The link page: wide enough for its label.
const LINK_W: f32 = 264.0;
const PAD: f32 = 4.0;
const ITEM_H: f32 = 28.0;
const ITEM_R: f32 = 8.0;
const ITEM_PAD_L: f32 = 10.0;
const ICON_CIRCLE: f32 = 16.0;
const ICON_GAP: f32 = 8.0;
const ICON_SIZE: f32 = 10.0;
const GROUP_MY: f32 = 4.0;
const GROUP_PY: f32 = 6.0;
const LABEL_H: f32 = 14.0;
const LABEL_MB: f32 = 4.0;
const LABEL_PX: f32 = 8.0;
const GRID_GAP: f32 = 4.0;
const GRID_PX: f32 = 4.0;
const SNOOZE_H: f32 = 22.0;
const SIZE_H: f32 = 32.0;
const RESET_W: f32 = 40.0;
const RESET_H: f32 = 16.0;
const RESET_R: f32 = 4.0;

const HIT_ITEM: u8 = 2;

const CIRCLE_DONE: u32 = 0xd9e3ac;
const CIRCLE_EDIT: u32 = 0xa7e3d6;
const CIRCLE_SUBTASK: u32 = 0xb7d4f6;
const CIRCLE_COPY: u32 = 0xf4d18c;
const CIRCLE_DELETE: u32 = 0xf3b9aa;
const CIRCLE_ARRANGE: u32 = 0xa7e3d6;
const DELETE_HOVER_BG: u32 = 0x991b1b;
const WHITE: u32 = 0xffffff;
const SIZE_ACTIVE_BG: u32 = 0xf4d18c;

const PRESETS: [(u8, u8); 4] = [(1, 1), (2, 1), (1, 2), (2, 2)];
const SIZE_TIPS: [&str; 4] = [
    "Ukuran 1×1 (kecil)",
    "Ukuran 2×1 (lebar)",
    "Ukuran 1×2 (tinggi)",
    "Ukuran 2×2 (besar)",
];

enum Mode {
    Card(MenuRequest),
    /// Second page of the card menu.
    Link(MenuRequest),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    ToggleDone,
    Edit,
    AddSubtask,
    Snooze(u8),
    Copy,
    Delete,
    SizeReset,
    Size(u8),
    Arrange,
    Links,
    LinkFile,
    PickFile,
    PickProject,
    LinkApp,
    Unlink,
}

impl Item {
    fn to_ab(self) -> (usize, usize) {
        match self {
            Self::ToggleDone => (0, 0),
            Self::Edit => (1, 0),
            Self::AddSubtask => (2, 0),
            Self::Snooze(i) => (3, i as usize),
            Self::Copy => (4, 0),
            Self::Delete => (5, 0),
            Self::SizeReset => (6, 0),
            Self::Size(i) => (7, i as usize),
            Self::Arrange => (8, 0),
            Self::Links => (9, 0),
            Self::LinkFile => (10, 0),
            Self::PickFile => (11, 0),
            Self::LinkApp => (12, 0),
            Self::Unlink => (13, 0),
            Self::PickProject => (14, 0),
        }
    }

    fn from_ab(a: usize, b: usize) -> Option<Self> {
        match a {
            0 => Some(Self::ToggleDone),
            1 => Some(Self::Edit),
            2 => Some(Self::AddSubtask),
            3 if b < snooze::ITEMS.len() => Some(Self::Snooze(b as u8)),
            4 => Some(Self::Copy),
            5 => Some(Self::Delete),
            6 => Some(Self::SizeReset),
            7 if b < PRESETS.len() => Some(Self::Size(b as u8)),
            8 => Some(Self::Arrange),
            9 => Some(Self::Links),
            10 => Some(Self::LinkFile),
            11 => Some(Self::PickFile),
            12 => Some(Self::LinkApp),
            13 => Some(Self::Unlink),
            14 => Some(Self::PickProject),
            _ => None,
        }
    }
}

/// Interactive items in visual/keyboard order (disabled Reset is omitted).
fn focus_items(mode: &Mode) -> Vec<Item> {
    let mut out = Vec::with_capacity(16);
    match mode {
        Mode::Card(req) => {
            out.push(Item::ToggleDone);
            out.push(Item::Edit);
            if req.add_subtask.is_some() {
                out.push(Item::AddSubtask);
            }
            if !req.done {
                for i in 0..snooze::ITEMS.len() {
                    out.push(Item::Snooze(i as u8));
                }
            }
            if shows_links(req) {
                out.push(Item::Links);
            }
            out.push(Item::Copy);
            out.push(Item::Delete);
            if !req.done {
                if req.size.is_some() {
                    out.push(Item::SizeReset);
                }
                for i in 0..PRESETS.len() {
                    out.push(Item::Size(i as u8));
                }
                out.push(Item::Arrange);
            }
        }
        Mode::Link(req) => {
            if !req.done {
                if req.file.is_some() {
                    out.push(Item::LinkFile);
                }
                out.push(Item::PickFile);
                out.push(Item::PickProject);
                if req.app.is_some() {
                    out.push(Item::LinkApp);
                }
            }
            if req.linked {
                out.push(Item::Unlink);
            }
        }
    }
    out
}

fn shows_links(req: &MenuRequest) -> bool {
    !req.done || req.linked
}

fn menu_width(mode: &Mode) -> f32 {
    match mode {
        Mode::Card(_) => MENU_W,
        Mode::Link(_) => LINK_W,
    }
}

fn menu_height(mode: &Mode) -> f32 {
    match mode {
        Mode::Card(req) => {
            let mut h = PAD + ITEM_H * 2.0; // ToggleDone, Edit
            if req.add_subtask.is_some() {
                h += ITEM_H;
            }
            if !req.done {
                h += GROUP_MY + GROUP_PY + LABEL_H + LABEL_MB + SNOOZE_H * 2.0 + GRID_GAP + GROUP_PY + GROUP_MY;
            }
            if shows_links(req) {
                h += ITEM_H;
            }
            h += ITEM_H * 2.0; // Copy, Delete
            if !req.done {
                h += GROUP_MY + GROUP_PY + LABEL_H + LABEL_MB + SIZE_H + GROUP_PY + GROUP_MY;
                h += ITEM_H; // Arrange
            }
            h + PAD
        }
        Mode::Link(_) => {
            let items = focus_items(mode);
            let mut h = PAD * 2.0 + ITEM_H * items.len() as f32;
            if items.contains(&Item::LinkApp) {
                h += GROUP_MY + GROUP_PY + LABEL_H + LABEL_MB;
            }
            if items.contains(&Item::Unlink) && items.len() > 1 {
                h += GROUP_MY * 2.0;
            }
            h
        }
    }
}

#[derive(Default)]
pub struct CtxMenu {
    mode: Option<Mode>,
    cursor: (f32, f32),
    focus: Option<usize>,
    opened: Option<Instant>,
}

impl CtxMenu {
    fn open(&mut self, mode: Mode, x: f32, y: f32) {
        self.mode = Some(mode);
        self.cursor = (x, y);
        self.focus = None;
        self.opened = Some(Instant::now());
    }

    fn pick(&mut self, item: Item) -> Option<Action> {
        let mode = self.mode.take()?;
        self.focus = None;
        self.opened = None;
        let (Mode::Card(req) | Mode::Link(req)) = mode;
        let pick = match item {
            Item::Links => {
                self.open(Mode::Link(req), self.cursor.0, self.cursor.1);
                return None;
            }
            Item::ToggleDone => Pick::ToggleDone,
            Item::Edit => Pick::Edit,
            Item::AddSubtask => Pick::AddSubtask,
            Item::Snooze(i) => Pick::Snooze(snooze::ITEMS.get(i as usize)?.0),
            Item::Copy => Pick::Copy,
            Item::Delete => Pick::Delete,
            Item::SizeReset => Pick::Size(None),
            Item::Size(i) => Pick::Size(Some(*PRESETS.get(i as usize)?)),
            Item::Arrange => Pick::Arrange,
            Item::LinkFile => Pick::Link(Link::File(req.file.as_ref()?.0.clone())),
            Item::PickFile => Pick::PickFile,
            Item::PickProject => Pick::PickProject,
            Item::LinkApp => Pick::Link(Link::App(req.app.clone()?)),
            Item::Unlink => Pick::Link(Link::Clear),
        };
        Some(Action::Picked(Box::new(req), pick))
    }
}

impl Feature for CtxMenu {
    fn modal_host(&self) -> bool {
        true
    }

    fn modal(&self) -> bool {
        self.mode.is_some()
    }

    fn holds_open(&self) -> bool {
        self.mode.is_some()
    }

    fn animating(&self) -> bool {
        self.opened.is_some_and(popover::animating)
    }

    fn min_height(&self) -> f32 {
        self.mode.as_ref().map_or(0.0, |m| menu_height(m) + EDGE * 2.0)
    }

    fn dismiss(&mut self) {
        self.mode = None;
        self.focus = None;
        self.opened = None;
    }

    fn open_menu(&mut self, req: MenuRequest, x: f32, y: f32) {
        self.open(Mode::Card(req), x, y);
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        if self.mode.is_none() {
            return Ok(());
        }
        let fade = self.opened.map_or(1.0, |t0| popover::progress(t0, data.animate));
        if fade >= 1.0 {
            self.opened = None;
        }
        let Some(mode) = self.mode.as_ref() else {
            return Ok(());
        };
        let t = f.theme;
        let (w, h) = (menu_width(mode), menu_height(mode));
        let panel = [f.x0 - 10.0, 0.0, f.x1 + 10.0, data.panel_h];
        let (left, top) = popover::place(self.cursor.0, self.cursor.1, w, h, panel, EDGE);
        let right = left + w;
        let bottom = top + h;
        let rect = [left, top, right, bottom];
        let inner_l = left + PAD;
        let inner_r = right - PAD;
        let inner_w = inner_r - inner_l;

        let items = focus_items(mode);
        let focused = self.focus.and_then(|i| items.get(i).copied());
        let hov_item = f
            .hovered()
            .filter(|(k, _, _)| *k == HIT_ITEM)
            .and_then(|(_, a, b)| Item::from_ab(a, b));

        popover::hit_frame(f, rect);

        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        let fmt_item = f.format(Face::Body, DWRITE_FONT_WEIGHT_REGULAR, 12.0, lead, mid, false, true)?;
        let fmt_label = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, lead, mid, false, false)?;
        let fmt_snooze = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 10.5, lead, mid, false, true)?;
        let fmt_reset = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 9.5, ctr, mid, false, false)?;

        let prev_xf = popover::begin_anim(f, rect, fade);

        let draw_res = (|| -> Result<()> {
            popover::draw_box(f, rect, fade);

            let draw_focus = |f: &Frame, r: [f32; 4], rad: f32| {
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&rgba(t.ink, fade));
                    f.dc.DrawRoundedRectangle(&rrect(r[0] + 1.0, r[1] + 1.0, r[2] - 1.0, r[3] - 1.0, rad), &f.brush, 2.0, None);
                }
            };

            let draw_row = |f: &mut Frame, y: f32, item: Item, circle: u32, icon: Icon, label: &str, danger: bool| {
                let r = [inner_l, y, inner_r, y + ITEM_H];
                let (a, b) = item.to_ab();
                f.hit(HIT_ITEM, a, b, r);

                let is_hov = hov_item == Some(item);
                let fg = if danger {
                    if is_hov {
                        let bg = mix_hex(DELETE_HOVER_BG, t.popover, f.hover_t);
                        fill_rrect(f, r, ITEM_R, bg, fade);
                        mix_hex(WHITE, t.st_danger, f.hover_t)
                    } else {
                        t.st_danger
                    }
                } else {
                    if is_hov {
                        let bg = mix_hex(t.surface_hover, t.popover, f.hover_t);
                        fill_rrect(f, r, ITEM_R, bg, fade);
                    }
                    t.ink
                };

                let cx = r[0] + ITEM_PAD_L + ICON_CIRCLE * 0.5;
                let cy = (r[1] + r[3]) * 0.5;
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&rgba(circle, fade));
                    f.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: ICON_CIRCLE * 0.5, radiusY: ICON_CIRCLE * 0.5 }, &f.brush);
                    f.brush.SetColor(&rgba(t.on_card, fade));
                }
                icons::draw(f.dc, &f.brush, icon, cx - ICON_SIZE * 0.5, cy - ICON_SIZE * 0.5, ICON_SIZE);

                let tx = r[0] + ITEM_PAD_L + ICON_CIRCLE + ICON_GAP;
                draw_text(f.dc, &f.brush, &fmt_item, label, rect_f(tx, r[1], r[2] - 8.0, r[3]), rgba(fg, fade));

                if focused == Some(item) {
                    draw_focus(f, r, ITEM_R);
                }
            };

            let draw_divider = |f: &Frame, y: f32| {
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1 * fade));
                    f.dc.DrawLine(Vector2 { X: inner_l, Y: y + 0.5 }, Vector2 { X: inner_r, Y: y + 0.5 }, &f.brush, 1.0, None);
                }
            };

            let draw_snooze_grid = |f: &mut Frame, mut y: f32| {
                draw_text(f.dc, &f.brush, &fmt_label, "Snooze", rect_f(inner_l + LABEL_PX, y, inner_r - LABEL_PX, y + LABEL_H), rgba(t.muted, fade));
                y += LABEL_H + LABEL_MB;
                let col_w = (inner_w - GRID_PX * 2.0 - GRID_GAP) * 0.5;
                for (i, (_, label)) in snooze::ITEMS.iter().enumerate() {
                    let col = (i % 2) as f32;
                    let row = (i / 2) as f32;
                    let bx = inner_l + GRID_PX + col * (col_w + GRID_GAP);
                    let by = y + row * (SNOOZE_H + GRID_GAP);
                    let r = [bx, by, bx + col_w, by + SNOOZE_H];
                    let item = Item::Snooze(i as u8);
                    let (a, b) = item.to_ab();
                    f.hit(HIT_ITEM, a, b, r);

                    let is_hov = hov_item == Some(item);
                    let (bg, alpha) = if is_hov {
                        (mix_hex(t.surface_press, t.surface_hover, f.hover_t), 0.7 + 0.3 * f.hover_t)
                    } else {
                        (t.surface_hover, 0.7)
                    };
                    fill_rrect(f, r, ITEM_R, bg, alpha * fade);
                    draw_text(f.dc, &f.brush, &fmt_snooze, label, rect_f(r[0] + 8.0, r[1], r[2] - 6.0, r[3]), rgba(t.ink, fade));
                    if focused == Some(item) {
                        draw_focus(f, r, ITEM_R);
                    }
                }
                y + SNOOZE_H * 2.0 + GRID_GAP
            };

            let mut y = top + PAD;
            match mode {
                Mode::Card(req) => {
                    let toggle_label = if req.done { "Kembalikan ke Aktif" } else { "Tandai Selesai" };
                    draw_row(f, y, Item::ToggleDone, CIRCLE_DONE, Icon::Check, toggle_label, false);
                    y += ITEM_H;

                    draw_row(f, y, Item::Edit, CIRCLE_EDIT, Icon::Pencil, "Edit", false);
                    y += ITEM_H;

                    if req.add_subtask.is_some() {
                        draw_row(f, y, Item::AddSubtask, CIRCLE_SUBTASK, Icon::Plus, "Tambah Subtask", false);
                        y += ITEM_H;
                    }

                    if !req.done {
                        y += GROUP_MY;
                        draw_divider(f, y);
                        y += GROUP_PY;
                        y = draw_snooze_grid(f, y);
                        y += GROUP_PY;
                        draw_divider(f, y);
                        y += GROUP_MY;
                    }

                    if shows_links(req) {
                        draw_row(f, y, Item::Links, CIRCLE_SUBTASK, Icon::Clip, "Tautkan…", false);
                        y += ITEM_H;
                    }

                    draw_row(f, y, Item::Copy, CIRCLE_COPY, Icon::Copy, "Salin Teks", false);
                    y += ITEM_H;

                    draw_row(f, y, Item::Delete, CIRCLE_DELETE, Icon::Trash, "Hapus", true);
                    y += ITEM_H;

                    if !req.done {
                        y += GROUP_MY;
                        draw_divider(f, y);
                        y += GROUP_PY;

                        // Header: "Ukuran Kotak" + "Reset"
                        draw_text(f.dc, &f.brush, &fmt_label, "Ukuran Kotak", rect_f(inner_l + LABEL_PX, y, inner_r - RESET_W - LABEL_PX, y + LABEL_H), rgba(t.muted, fade));
                        let rx1 = inner_r - LABEL_PX;
                        let rx0 = rx1 - RESET_W;
                        let ry0 = y + (LABEL_H - RESET_H) * 0.5;
                        let rr = [rx0, ry0, rx1, ry0 + RESET_H];
                        let reset_enabled = req.size.is_some();
                        if reset_enabled {
                            let (a, b) = Item::SizeReset.to_ab();
                            // taller than it looks: 16 DIPs is too small to aim at
                            f.hit(HIT_ITEM, a, b, [rr[0], rr[1] - 3.0, rr[2], rr[3] + 3.0]);
                            let is_hov = hov_item == Some(Item::SizeReset);
                            let fg = if is_hov {
                                fill_rrect(f, rr, RESET_R, mix_hex(t.surface_hover, t.popover, f.hover_t), fade);
                                mix_hex(t.ink, t.muted, f.hover_t)
                            } else {
                                t.muted
                            };
                            draw_text(f.dc, &f.brush, &fmt_reset, "Reset", rect_f(rr[0], rr[1], rr[2], rr[3]), rgba(fg, fade));
                            if focused == Some(Item::SizeReset) {
                                draw_focus(f, rr, RESET_R);
                            }
                        } else {
                            draw_text(f.dc, &f.brush, &fmt_reset, "Reset", rect_f(rr[0], rr[1], rr[2], rr[3]), rgba(t.muted, 0.45 * fade));
                        }
                        y += LABEL_H + LABEL_MB;

                        // 4-column size glyph grid
                        let col_w = (inner_w - GRID_PX * 2.0 - GRID_GAP * 3.0) * 0.25;
                        for (i, &preset) in PRESETS.iter().enumerate() {
                            let bx = inner_l + GRID_PX + i as f32 * (col_w + GRID_GAP);
                            let r = [bx, y, bx + col_w, y + SIZE_H];
                            let item = Item::Size(i as u8);
                            let (a, b) = item.to_ab();
                            f.hit(HIT_ITEM, a, b, r);
                            f.tip(SIZE_TIPS[i]);

                            let active = req.size == Some(preset);
                            let is_hov = hov_item == Some(item);
                            let (bg, alpha, glyph_color) = if active {
                                (SIZE_ACTIVE_BG, 1.0, t.on_card)
                            } else if is_hov {
                                (mix_hex(t.surface_press, t.surface_hover, f.hover_t), 0.7 + 0.3 * f.hover_t, t.ink)
                            } else {
                                (t.surface_hover, 0.7, t.ink)
                            };
                            fill_rrect(f, r, ITEM_R, bg, alpha * fade);
                            draw_size_glyph(f, r, preset.0, preset.1, glyph_color, fade);
                            if focused == Some(item) {
                                draw_focus(f, r, ITEM_R);
                            }
                        }
                        y += SIZE_H + GROUP_PY;
                        draw_divider(f, y);
                        y += GROUP_MY;

                        draw_row(f, y, Item::Arrange, CIRCLE_ARRANGE, Icon::Grid, "Atur layout...", false);
                    }
                }
                Mode::Link(req) => {
                    for &item in &items {
                        match item {
                            Item::LinkFile => {
                                let name = req.file.as_ref().map_or("", |f| f.1.as_str());
                                draw_row(f, y, item, CIRCLE_EDIT, Icon::Clip, &format!("Tautkan ke {name}"), false);
                            }
                            Item::PickFile => draw_row(f, y, item, CIRCLE_COPY, Icon::Note, "Pilih file…", false),
                            Item::PickProject => draw_row(f, y, item, CIRCLE_SUBTASK, Icon::Grid, "Pilih folder proyek…", false),
                            Item::LinkApp => {
                                y += GROUP_MY;
                                draw_divider(f, y);
                                y += GROUP_PY;
                                draw_text(f.dc, &f.brush, &fmt_label, "Tautkan ke aplikasi yang terbuka saat ini", rect_f(inner_l + LABEL_PX, y, inner_r - LABEL_PX, y + LABEL_H), rgba(t.muted, fade));
                                y += LABEL_H + LABEL_MB;
                                let name = req.app.as_ref().map_or("", |a| a.name.as_str());
                                draw_row(f, y, item, CIRCLE_ARRANGE, Icon::Grid, name, false);
                            }
                            _ => {
                                if items.len() > 1 {
                                    y += GROUP_MY;
                                    draw_divider(f, y);
                                    y += GROUP_MY;
                                }
                                draw_row(f, y, item, CIRCLE_DONE, Icon::Close, "Lepas tautan", false);
                            }
                        }
                        y += ITEM_H;
                    }
                }
            }
            Ok(())
        })();

        popover::end_anim(f, prev_xf);
        draw_res
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_BACKDROP => {
                self.dismiss();
                None
            }
            HIT_ITEM => Item::from_ab(hit.a, hit.b).and_then(|item| self.pick(item)),
            _ => None,
        }
    }

    fn context(&mut self, hit: Hit, _data: &Shared) -> Option<Action> {
        if hit.kind == HIT_BACKDROP {
            self.dismiss();
        }
        None
    }

    fn wheel(&mut self, _y: f32, _notches: f32, _horizontal: bool) -> Option<bool> {
        self.mode.is_some().then_some(false)
    }

    fn key(&mut self, key: Key, _data: &Shared) -> Option<Option<Action>> {
        let mode = self.mode.as_ref()?;
        let items = focus_items(mode);
        let len = items.len();
        if len == 0 {
            self.dismiss();
            return Some(None);
        }
        match key {
            Key::Escape => {
                self.dismiss();
                Some(None)
            }
            Key::Down => {
                self.focus = Some(self.focus.map_or(0, |i| (i + 1) % len));
                Some(None)
            }
            Key::Up => {
                self.focus = Some(self.focus.map_or(len - 1, |i| (i + len - 1) % len));
                Some(None)
            }
            Key::Right => {
                if let Some(idx) = self.focus {
                    match items[idx] {
                        Item::Snooze(s) => {
                            let target = Item::Snooze(s ^ 1);
                            self.focus = items.iter().position(|&x| x == target).or(Some(idx));
                        }
                        Item::Size(s) => {
                            let target = Item::Size((s + 1) % 4);
                            self.focus = items.iter().position(|&x| x == target).or(Some(idx));
                        }
                        _ => {}
                    }
                } else {
                    self.focus = Some(0);
                }
                Some(None)
            }
            Key::Left => {
                if let Some(idx) = self.focus {
                    match items[idx] {
                        Item::Snooze(s) => {
                            let target = Item::Snooze(s ^ 1);
                            self.focus = items.iter().position(|&x| x == target).or(Some(idx));
                        }
                        Item::Size(s) => {
                            let target = Item::Size((s + 3) % 4);
                            self.focus = items.iter().position(|&x| x == target).or(Some(idx));
                        }
                        _ => {}
                    }
                } else {
                    self.focus = Some(len - 1);
                }
                Some(None)
            }
            Key::Enter | Key::Space => {
                let chosen = self.focus.and_then(|i| items.get(i).copied());
                let action = chosen.and_then(|item| self.pick(item));
                if chosen == Some(Item::Links) {
                    self.focus = Some(0);
                }
                Some(action)
            }
            _ => Some(None),
        }
    }
}

/// The system's folder dialog; `None` when it was cancelled.
pub fn pick_folder(owner: HWND) -> Option<String> {
    // SAFETY: COM calls on the UI thread; owner is our window, and the returned string is freed once.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS).ok()?;
        dialog.Show(Some(owner)).ok()?;
        let name = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

fn fill_rrect(f: &Frame, r: [f32; 4], rad: f32, hex: u32, alpha: f32) {
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(hex, alpha));
        f.dc.FillRoundedRectangle(&rrect(r[0], r[1], r[2], r[3], rad), &f.brush);
    }
}

/// 14x14 glyph mapped from viewBox 16: four faint 6x6 cells plus the active span.
fn draw_size_glyph(f: &Frame, rect: [f32; 4], col: u8, row: u8, hex: u32, fade: f32) {
    let glyph = 14.0;
    let s = glyph / 16.0;
    let gx = (rect[0] + rect[2] - glyph) * 0.5;
    let gy = (rect[1] + rect[3] - glyph) * 0.5;
    let rad = 1.5 * s;
    let cell = 6.0 * s;

    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(hex, 0.24 * fade));
        for &(cx, cy) in &[(1.0f32, 1.0f32), (9.0, 1.0), (1.0, 9.0), (9.0, 9.0)] {
            let x = gx + cx * s;
            let y = gy + cy * s;
            f.dc.FillRoundedRectangle(&rrect(x, y, x + cell, y + cell, rad), &f.brush);
        }
        let aw = (if col == 2 { 14.0 } else { 6.0 }) * s;
        let ah = (if row == 2 { 14.0 } else { 6.0 }) * s;
        let ax = gx + 1.0 * s;
        let ay = gy + 1.0 * s;
        f.brush.SetColor(&rgba(hex, fade));
        f.dc.FillRoundedRectangle(&rrect(ax, ay, ax + aw, ay + ah, rad), &f.brush);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::popover::place as clamp_menu;
    use crate::features::{EditRequest, EditTarget};
    use see_core::models::AppLink;

    fn request(done: bool, file: bool, app: bool, linked: bool) -> MenuRequest {
        let edit = || EditRequest { target: EditTarget::Capture, text: String::new(), rect: [0.0; 4], color: 0, display: false, size: 10.5 };
        MenuRequest {
            project_id: "p1".into(),
            task_id: "t1".into(),
            done,
            copy: String::new(),
            edit: edit(),
            add_subtask: (!done).then(edit),
            size: Some((1, 1)),
            file: file.then(|| ("C:/kerja/Denah.skp".into(), "Denah.skp".into())),
            app: app.then(|| AppLink { key: "excel.exe".into(), name: "Excel".into() }),
            title: "Denah".into(),
            linked,
        }
    }

    #[test]
    fn link_items_follow_the_card_state() {
        for bits in 0..16u8 {
            let [done, file, app, linked] = [8, 4, 2, 1].map(|b| bits & b != 0);
            let card = focus_items(&Mode::Card(request(done, file, app, linked)));
            assert_eq!(card.contains(&Item::Links), !done || linked);
            let mut want = Vec::new();
            if !done {
                want.extend(file.then_some(Item::LinkFile));
                want.push(Item::PickFile);
                want.push(Item::PickProject);
                want.extend(app.then_some(Item::LinkApp));
            }
            want.extend(linked.then_some(Item::Unlink));
            assert!(focus_items(&Mode::Link(request(done, file, app, linked))) == want, "state {bits}");
        }
    }

    #[test]
    fn links_row_opens_the_link_page() {
        let data = Shared::new(700.0);
        let mut menu = CtxMenu::default();
        menu.open_menu(request(false, true, true, false), 10.0, 20.0);
        let (a, b) = Item::Links.to_ab();
        assert!(menu.click(Hit { owner: 0, kind: HIT_ITEM, a, b }, [0.0; 4], &data).is_none());
        assert!(menu.modal() && matches!(menu.mode, Some(Mode::Link(_))));
        assert_eq!((menu.cursor, menu.focus), ((10.0, 20.0), None));

        menu.open_menu(request(false, true, true, false), 10.0, 20.0);
        menu.focus = focus_items(menu.mode.as_ref().unwrap()).iter().position(|&i| i == Item::Links);
        assert!(matches!(menu.key(Key::Enter, &data), Some(None)));
        assert!(menu.modal() && menu.focus == Some(0));
        let Some(Some(Action::Picked(_, Pick::Link(link)))) = menu.key(Key::Enter, &data) else { panic!("no link pick") };
        assert_eq!(link, Link::File("C:/kerja/Denah.skp".into()));
        assert!(!menu.modal());
    }

    #[test]
    fn every_item_survives_the_hit_round_trip() {
        for mode in [Mode::Card(request(false, true, true, true)), Mode::Link(request(false, true, true, true))] {
            for item in focus_items(&mode) {
                let (a, b) = item.to_ab();
                assert!(Item::from_ab(a, b) == Some(item));
            }
        }
    }

    #[test]
    fn menus_fit_the_smallest_panel() {
        for mode in [Mode::Card(request(false, true, true, true)), Mode::Link(request(false, true, true, true))] {
            let (w, h) = (menu_width(&mode), menu_height(&mode));
            assert!(h + 2.0 * EDGE <= 395.0, "{h}");
            let (_, top) = clamp_menu(50.0, 390.0, w, h, [0.0, 0.0, 368.0, 395.0], EDGE);
            assert!(top >= EDGE && top + h <= 395.0 - EDGE);
        }
    }

    #[test]
    fn clamp_keeps_menu_inside_panel() {
        let panel = [0.0, 0.0, 368.0, 700.0];
        // Normal placement stays at cursor.
        assert_eq!(clamp_menu(50.0, 100.0, 188.0, 200.0, panel, 8.0), (50.0, 100.0));
        // Overflows right edge -> clamped inside right margin.
        assert_eq!(clamp_menu(300.0, 100.0, 188.0, 200.0, panel, 8.0), (172.0, 100.0));
        // Overflows bottom edge -> shifted above cursor.
        assert_eq!(clamp_menu(50.0, 650.0, 188.0, 300.0, panel, 8.0), (50.0, 350.0));
        // Taller than panel -> pinned to top margin.
        assert_eq!(clamp_menu(50.0, 100.0, 188.0, 800.0, panel, 8.0), (50.0, 8.0));
        // Left/top negative cursor -> clamped to margin.
        assert_eq!(clamp_menu(-10.0, -5.0, 188.0, 200.0, panel, 8.0), (8.0, 8.0));
    }
}
