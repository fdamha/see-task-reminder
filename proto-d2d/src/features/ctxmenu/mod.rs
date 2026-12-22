//! Custom-drawn card context menu and inline snooze popover matching the webview UI.

use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::anim::ease_out;
use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit, Key, MenuRequest, Pick};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, mix_hex, rect_f, rgba, rrect};
use crate::snooze;

const MENU_W: f32 = 200.0;
const PAD: f32 = 4.0;
const RADIUS: f32 = 12.0;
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
const EDGE_MARGIN: f32 = 8.0;
const ANIM_MS: f32 = 160.0;
const ANIM_DURATION: Duration = Duration::from_millis(160);

const HIT_BACKDROP: u8 = 0;
const HIT_BOX: u8 = 1;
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
    Snooze { project_id: String, task_id: String },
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
            _ => None,
        }
    }
}

/// Interactive items in visual/keyboard order (disabled Reset is omitted).
fn focus_items(mode: &Mode) -> Vec<Item> {
    let mut out = Vec::with_capacity(16);
    match mode {
        Mode::Snooze { .. } => {
            for i in 0..snooze::ITEMS.len() {
                out.push(Item::Snooze(i as u8));
            }
        }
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
    }
    out
}

fn menu_height(mode: &Mode) -> f32 {
    match mode {
        Mode::Snooze { .. } => PAD + GROUP_PY + LABEL_H + LABEL_MB + SNOOZE_H * 2.0 + GRID_GAP + GROUP_PY + PAD,
        Mode::Card(req) => {
            let mut h = PAD + ITEM_H * 2.0; // ToggleDone, Edit
            if req.add_subtask.is_some() {
                h += ITEM_H;
            }
            if !req.done {
                h += GROUP_MY + GROUP_PY + LABEL_H + LABEL_MB + SNOOZE_H * 2.0 + GRID_GAP + GROUP_PY + GROUP_MY;
            }
            h += ITEM_H * 2.0; // Copy, Delete
            if !req.done {
                h += GROUP_MY + GROUP_PY + LABEL_H + LABEL_MB + SIZE_H + GROUP_PY + GROUP_MY;
                h += ITEM_H; // Arrange
            }
            h + PAD
        }
    }
}

/// Clamp a menu of size `(w, h)` so it stays `margin` DIPs inside `bounds = [left, top, right, bottom]`.
fn clamp_menu(x: f32, y: f32, w: f32, h: f32, bounds: [f32; 4], margin: f32) -> (f32, f32) {
    let [bl, bt, br, bb] = bounds;
    let min_x = bl + margin;
    let max_x = (br - margin - w).max(min_x);
    let left = x.clamp(min_x, max_x);

    let min_y = bt + margin;
    let max_y = (bb - margin - h).max(min_y);
    let top = if h > (bb - bt - 2.0 * margin) {
        min_y
    } else if y + h > bb - margin {
        (y - h).clamp(min_y, max_y)
    } else {
        y.clamp(min_y, max_y)
    };
    (left, top)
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

    fn anim_progress(&mut self, animate: bool) -> f32 {
        if !animate {
            self.opened = None;
            return 1.0;
        }
        let Some(t0) = self.opened else { return 1.0 };
        let t = (t0.elapsed().as_secs_f32() * 1000.0 / ANIM_MS).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.opened = None;
            return 1.0;
        }
        ease_out(t)
    }

    fn pick(&mut self, item: Item) -> Option<Action> {
        let mode = self.mode.take()?;
        self.focus = None;
        self.opened = None;
        match mode {
            Mode::Snooze { project_id, task_id } => match item {
                Item::Snooze(i) => {
                    let choice = snooze::ITEMS.get(i as usize)?.0;
                    Some(Action::Snoozed { project_id, task_id, choice })
                }
                _ => None,
            },
            Mode::Card(req) => {
                let pick = match item {
                    Item::ToggleDone => Pick::ToggleDone,
                    Item::Edit => Pick::Edit,
                    Item::AddSubtask => Pick::AddSubtask,
                    Item::Snooze(i) => Pick::Snooze(snooze::ITEMS.get(i as usize)?.0),
                    Item::Copy => Pick::Copy,
                    Item::Delete => Pick::Delete,
                    Item::SizeReset => Pick::Size(None),
                    Item::Size(i) => Pick::Size(Some(*PRESETS.get(i as usize)?)),
                    Item::Arrange => Pick::Arrange,
                };
                Some(Action::Picked(Box::new(req), pick))
            }
        }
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
        self.opened.is_some_and(|t| t.elapsed() < ANIM_DURATION)
    }

    fn min_height(&self) -> f32 {
        self.mode.as_ref().map_or(0.0, |m| menu_height(m) + EDGE_MARGIN * 2.0)
    }

    fn dismiss(&mut self) {
        self.mode = None;
        self.focus = None;
        self.opened = None;
    }

    fn open_menu(&mut self, req: MenuRequest, x: f32, y: f32) {
        self.open(Mode::Card(req), x, y);
    }

    fn open_snooze(&mut self, project_id: String, task_id: String, x: f32, y: f32) {
        self.open(Mode::Snooze { project_id, task_id }, x, y);
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        if self.mode.is_none() {
            return Ok(());
        }
        let progress = self.anim_progress(data.animate);
        let dy = -4.0 * (1.0 - progress);
        let scale = 0.98 + 0.02 * progress;
        let fade = progress;
        let Some(mode) = self.mode.as_ref() else {
            return Ok(());
        };
        let t = f.theme;
        let h = menu_height(mode);
        let panel = [f.x0 - 10.0, 0.0, f.x1 + 10.0, data.panel_h];
        let (left, top) = clamp_menu(self.cursor.0, self.cursor.1, MENU_W, h, panel, EDGE_MARGIN);
        let right = left + MENU_W;
        let bottom = top + h;
        let inner_l = left + PAD;
        let inner_r = right - PAD;
        let inner_w = inner_r - inner_l;

        let items = focus_items(mode);
        let focused = self.focus.and_then(|i| items.get(i).copied());
        let hov_item = f
            .hovered()
            .filter(|(k, _, _)| *k == HIT_ITEM)
            .and_then(|(_, a, b)| Item::from_ab(a, b));

        // Backdrop hit covers the whole window, then the box swallows gaps, then items win on top.
        f.hit(HIT_BACKDROP, 0, 0, [0.0, 0.0, 10_000.0, 10_000.0]);
        f.hit(HIT_BOX, 0, 0, [left, top, right, bottom]);

        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;
        let fmt_item = f.format(Face::Body, DWRITE_FONT_WEIGHT_REGULAR, 12.0, lead, mid, false, true)?;
        let fmt_label = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, lead, mid, false, false)?;
        let fmt_snooze = f.format(Face::Body, DWRITE_FONT_WEIGHT_MEDIUM, 10.5, lead, mid, false, true)?;
        let fmt_reset = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 9.5, ctr, mid, false, false)?;

        // Shift and scale visual draw (popoverIn: -4 -> 0, 0.98 -> 1) while keeping hit rects at final position.
        let mut prev_xf = Matrix3x2::default();
        let animating = progress < 1.0;
        if animating {
            let cx = left + MENU_W * 0.5;
            let cy = top + h * 0.5;
            let local = Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: cx * (1.0 - scale),
                M32: cy * (1.0 - scale) + dy,
            };
            // SAFETY: f.dc is valid inside BeginDraw/EndDraw.
            unsafe {
                f.dc.GetTransform(&mut prev_xf);
                f.dc.SetTransform(&(local * prev_xf));
            }
        }

        let draw_res = (|| -> Result<()> {
            // Popover container
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(t.popover, fade));
                f.dc.FillRoundedRectangle(&rrect(left, top, right, bottom, RADIUS), &f.brush);
                f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1 * fade));
                f.dc.DrawRoundedRectangle(&rrect(left + 0.5, top + 0.5, right - 0.5, bottom - 0.5, RADIUS), &f.brush, 1.0, None);
            }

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
                Mode::Snooze { .. } => {
                    y += GROUP_PY;
                    draw_snooze_grid(f, y);
                }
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
            }
            Ok(())
        })();

        if animating {
            // SAFETY: restoring the exact transform saved above.
            unsafe {
                f.dc.SetTransform(&prev_xf);
            }
        }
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
                let action = self.focus.and_then(|i| items.get(i).copied()).and_then(|item| self.pick(item));
                Some(action)
            }
            _ => Some(None),
        }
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
    use super::clamp_menu;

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
