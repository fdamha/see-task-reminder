//! Category tabs, pinned completed tab, edge fades, fillets and feed backdrop.

use std::time::Instant;

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::Common::D2D1_GRADIENT_STOP;
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
    D2D1_COLOR_SPACE_SRGB, D2D1_EXTEND_MODE_CLAMP, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::anim::Smooth;
use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, mix_hex, rect_f, rgba, rrect, CARD_R, GAP};
use crate::theme::Theme;

const PANEL_PAD: f32 = 10.0;
const TAB_FILLET: f32 = 10.0;
const FEED_CORNER: f32 = 16.0;
const TAB_BAR_H: f32 = 38.0;
const TAB_INACTIVE_H: f32 = 32.0;
const TAB_COMPLETED_W: f32 = 32.0;
const ADD_W: f32 = 32.0;
const WHEEL_STEP: f32 = 100.0;
const REVEAL_MARGIN: f32 = 24.0;
const DOCK_AT: f32 = TAB_FILLET + FEED_CORNER;
const DOCK_HYSTERESIS: f32 = 4.0;
const DRAG_START: f32 = 4.0;

struct Drag {
    tab: usize,
    x: f32,
    scroll: f32,
    moved: bool,
}

#[derive(Default)]
pub struct Tabs {
    scroll: Smooth,
    reveal: bool,
    /// The first reveal jumps; later ones glide.
    settled: bool,
    animate: bool,
    /// The active tab sits at the left edge and is drawn as a pill.
    docked: bool,
    drag: Option<Drag>,
    max_scroll: f32,
    nav_top: f32,
    nav_bot: f32,
}

fn draw_fillet_right(dc: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, x: f32, y: f32, size: f32) {
    // mirror around the icon's centre, on top of whatever transform is active
    let c = 2.0 * x + size;
    let mut prev = Matrix3x2::default();
    // SAFETY: dc is valid; the previous transform is restored below.
    unsafe {
        dc.GetTransform(&mut prev);
        dc.SetTransform(&Matrix3x2 {
            M11: -prev.M11,
            M12: -prev.M12,
            M21: prev.M21,
            M22: prev.M22,
            M31: c * prev.M11 + prev.M31,
            M32: c * prev.M12 + prev.M32,
        });
    }
    icons::draw(dc, brush, Icon::FilletTop, x, y, size);
    // SAFETY: restores the caller's transform.
    unsafe { dc.SetTransform(&prev) };
}

fn draw_feed_backdrop(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    tab_hex: u32,
    t: &Theme,
    square: Option<f32>,
) -> Result<()> {
    let base = mix_hex(tab_hex, t.canvas, t.feed_base_alpha);
    let bg = rrect(x0, y0, x1, y1, FEED_CORNER);
    // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
    unsafe {
        brush.SetColor(&rgba(base, 1.0));
        dc.FillRoundedRectangle(&bg, brush);
    }

    let grad_h = 88.0_f32.min(y1 - y0);
    let stops = [(0.0, 1.0), (0.05, t.tab_tint_alpha), (0.18, 0.24), (0.54, 0.08), (1.0, 0.0)]
        .map(|(position, a)| D2D1_GRADIENT_STOP { position, color: rgba(tab_hex, a) });
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: Vector2 { X: x0, Y: y0 },
        endPoint: Vector2 { X: x0, Y: y0 + grad_h },
    };
    // SAFETY: dc is active and stops/props live for the calls.
    unsafe {
        let coll = dc.CreateGradientStopCollection(
            &stops,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_BUFFER_PRECISION_8BPC_UNORM,
            D2D1_EXTEND_MODE_CLAMP,
            D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
        )?;
        let grad = dc.CreateLinearGradientBrush(&props, None, &coll)?;
        dc.FillRoundedRectangle(&bg, &grad);
        if let Some(cx) = square {
            let corner = rect_f(cx, y0, cx + FEED_CORNER, y0 + FEED_CORNER);
            brush.SetColor(&rgba(base, 1.0));
            dc.FillRectangle(&corner, brush);
            dc.FillRectangle(&corner, &grad);
        }
    }
    Ok(())
}

/// Horizontal fade, opaque `color` at `from` to clear at `to`.
fn fade(dc: &ID2D1DeviceContext, color: u32, from: f32, to: f32, top: f32, bottom: f32) -> Result<()> {
    let stops = [(0.0, 1.0), (1.0, 0.0)].map(|(position, a)| D2D1_GRADIENT_STOP { position, color: rgba(color, a) });
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: Vector2 { X: from, Y: top },
        endPoint: Vector2 { X: to, Y: top },
    };
    // SAFETY: dc is active and stops/props live for the calls.
    unsafe {
        let coll = dc.CreateGradientStopCollection(
            &stops,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_COLOR_SPACE_SRGB,
            D2D1_BUFFER_PRECISION_8BPC_UNORM,
            D2D1_EXTEND_MODE_CLAMP,
            D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
        )?;
        let grad = dc.CreateLinearGradientBrush(&props, None, &coll)?;
        dc.FillRectangle(&rect_f(from.min(to), top, from.max(to), bottom), &grad);
    }
    Ok(())
}

impl Feature for Tabs {
    fn tab_changed(&mut self, _data: &Shared) {
        self.reveal = true;
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let t = f.theme;
        let (x0, x1) = (f.x0, f.x1);
        let inner_w = x1 - x0;
        let nav_top = f.top;
        let nav_bot = nav_top + TAB_BAR_H;
        let tab_fmt = f.format(
            Face::Display,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            10.5,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;

        let completed_idx = data.tabs.iter().position(|tab| tab.id == "completed");
        let scroll_area_w = inner_w - if completed_idx.is_some() { TAB_COMPLETED_W + GAP } else { 0.0 };
        let add_x = x0 + scroll_area_w - ADD_W;
        let scroll_area_w = scroll_area_w - ADD_W - GAP;

        let mut scroll_tabs: Vec<(usize, f32)> = Vec::new();
        for (i, tab) in data.tabs.iter().enumerate() {
            if Some(i) == completed_idx {
                continue;
            }
            let (_, tw, _) = measure_text(f.dw, &tab_fmt, &tab.title, 200.0)?;
            scroll_tabs.push((i, (tw + 24.0).max(46.0)));
        }

        let raw_sum: f32 = scroll_tabs.iter().map(|(_, w)| *w).sum::<f32>()
            + GAP * scroll_tabs.len().saturating_sub(1) as f32;
        let extra = (scroll_area_w - raw_sum).max(0.0);
        let per_tab_extra = if !scroll_tabs.is_empty() && extra > 0.0 {
            extra / scroll_tabs.len() as f32
        } else {
            0.0
        };

        let mut tab_rects: Vec<(usize, f32, f32)> = Vec::with_capacity(scroll_tabs.len());
        let mut cur_x = 0.0;
        let mut active_span = None;
        for (idx, w) in scroll_tabs {
            let tw = w + per_tab_extra;
            if data.tabs[idx].id == data.active {
                active_span = Some((cur_x, cur_x + tw));
            }
            tab_rects.push((idx, cur_x, cur_x + tw));
            cur_x += tw + GAP;
        }
        let total_tabs_w = (cur_x - GAP).max(0.0);
        let max_scroll = (total_tabs_w - scroll_area_w).max(0.0);
        self.animate = data.animate;
        // content or width shrank
        if self.scroll.pos > max_scroll || self.scroll.target() > max_scroll {
            self.scroll.snap(self.scroll.target().min(max_scroll));
        }
        if let Some((left, right)) = active_span {
            if self.reveal || !self.settled {
                // bring the newly picked tab into view, with a margin
                let to = self
                    .scroll
                    .target()
                    .min(left - REVEAL_MARGIN)
                    .max(right + REVEAL_MARGIN - scroll_area_w)
                    .clamp(0.0, max_scroll);
                if self.settled && data.animate {
                    self.scroll.to(to);
                } else {
                    self.scroll.snap(to);
                }
                self.settled = true;
            }
        }
        self.reveal = false;
        if !data.animate {
            self.scroll.snap(self.scroll.target());
        }
        let tab_shift = (self.scroll.step(Instant::now()) * f.scale).round() / f.scale;
        self.docked = match active_span {
            Some((left, _)) if data.active != "all" => {
                let limit = if self.docked { DOCK_AT + DOCK_HYSTERESIS } else { DOCK_AT };
                left - tab_shift < limit
            }
            _ => false,
        };
        self.max_scroll = max_scroll;
        self.nav_top = nav_top;
        self.nav_bot = nav_bot;

        let active_tab_color = data
            .tabs
            .iter()
            .find(|tab| tab.id == data.active)
            .map_or(0xd9e3ac_u32, |tab| tab.color);

        // Feed backdrop (starts at nav_bot - 1.0 to close subpixel seam).
        let feed_top = nav_bot - 1.0;
        let feed_bot = data.panel_h - PANEL_PAD;
        let square = match data.active.as_str() {
            "all" => Some(x0),
            "completed" => Some(x1 - FEED_CORNER),
            _ => None,
        };
        draw_feed_backdrop(f.dc, &f.brush, x0, feed_top, x1, feed_bot, active_tab_color, t, square)?;

        let hov = f.hovered();
        let nav_clip = rect_f(x0, nav_top - 2.0, x0 + scroll_area_w, nav_bot + 1.0);
        // SAFETY: balanced by PopAxisAlignedClip below.
        unsafe { f.dc.PushAxisAlignedClip(&nav_clip, D2D1_ANTIALIAS_MODE_ALIASED) };
        for (idx, lx, rx) in tab_rects {
            let tx0 = x0 + lx - tab_shift;
            let tx1 = x0 + rx - tab_shift;
            if tx1 <= x0 || tx0 >= x0 + scroll_area_w {
                continue;
            }
            let tab = &data.tabs[idx];
            let is_active = tab.id == data.active;
            let is_hov = hov == Some((0, idx, 0));
            let is_drop = data.drop_hover.as_ref() == Some(&tab.id);
            let alpha = if is_active || is_drop {
                1.0
            } else if is_hov {
                0.70 + 0.25 * f.hover_t
            } else {
                0.70
            };
            let fill = rgba(tab.color, alpha);
            // a drop target is always the pill, so the ring has a closed shape to follow
            if is_active && !self.docked && !is_drop {
                let rr = rrect(tx0, nav_top, tx1, nav_bot + TAB_FILLET, TAB_FILLET);
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&fill);
                    f.dc.FillRoundedRectangle(&rr, &f.brush);
                }
                if tab.id != "all" && tx0 > x0 + 2.0 {
                    icons::draw(f.dc, &f.brush, Icon::FilletTop, tx0 - TAB_FILLET + 1.0, nav_bot - TAB_FILLET, TAB_FILLET);
                }
                if tx1 < x0 + scroll_area_w - 2.0 {
                    draw_fillet_right(f.dc, &f.brush, tx1 - 1.0, nav_bot - TAB_FILLET, TAB_FILLET);
                }
                draw_text(
                    f.dc,
                    &f.brush,
                    &tab_fmt,
                    &tab.title,
                    rect_f(tx0 + 6.0, nav_top, tx1 - 6.0, nav_bot - 6.0),
                    rgba(t.on_card, 1.0),
                );
                f.hit(0, idx, 0, [tx0.max(x0), nav_top, tx1.min(x0 + scroll_area_w), nav_bot]);
            } else {
                let ty0 = nav_bot - 6.0 - TAB_INACTIVE_H;
                let ty1 = nav_bot - 6.0;
                let rr = rrect(tx0, ty0, tx1, ty1, CARD_R);
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&fill);
                    f.dc.FillRoundedRectangle(&rr, &f.brush);
                }
                draw_text(
                    f.dc,
                    &f.brush,
                    &tab_fmt,
                    &tab.title,
                    rect_f(tx0 + 6.0, ty0, tx1 - 6.0, ty1),
                    rgba(t.on_card, 1.0),
                );
                if is_drop {
                    let ring = rrect(tx0 + 1.0, ty0 + 1.0, tx1 - 1.0, ty1 - 1.0, CARD_R - 1.0);
                    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                    unsafe {
                        f.brush.SetColor(&rgba(t.on_card, 1.0));
                        f.dc.DrawRoundedRectangle(&ring, &f.brush, 2.0, None);
                    }
                }
                f.hit(0, idx, 0, [tx0.max(x0), ty0, tx1.min(x0 + scroll_area_w), ty1]);
            }
            if tab.id != "all" {
                f.tip("Klik kanan untuk warna dan hapus");
            }
        }
        let fade_res = (|| -> Result<()> {
            for (show, from, to) in [
                (tab_shift > 0.5, x0, x0 + 12.0),
                (tab_shift < max_scroll - 0.5, x0 + scroll_area_w, x0 + scroll_area_w - 20.0),
            ] {
                if show {
                    fade(f.dc, t.canvas, from, to, nav_top - 2.0, nav_bot - 1.0)?;
                }
            }
            Ok(())
        })();
        // SAFETY: balances PushAxisAlignedClip above even on error.
        unsafe { f.dc.PopAxisAlignedClip() };
        fade_res?;

        // "+" (new category), between the scrolling tabs and the pinned tab.
        let add_y = nav_bot - 6.0 - TAB_INACTIVE_H;
        let add_hov = hov == Some((1, 0, 0));
        let add = rrect(add_x, add_y, add_x + ADD_W, add_y + TAB_INACTIVE_H, CARD_R);
        let (bg, ink) = if add_hov {
            (mix_hex(t.surface_hover, t.popover, f.hover_t), t.ink)
        } else {
            (t.popover, t.body)
        };
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(bg, 1.0));
            f.dc.FillRoundedRectangle(&add, &f.brush);
            f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1));
            f.dc.DrawRoundedRectangle(&add, &f.brush, 1.0, None);
            f.brush.SetColor(&rgba(ink, 1.0));
        }
        icons::draw(f.dc, &f.brush, Icon::Plus, add_x + (ADD_W - 14.0) * 0.5, add_y + (TAB_INACTIVE_H - 14.0) * 0.5, 14.0);
        f.hit(1, 0, 0, [add_x, add_y, add_x + ADD_W, add_y + TAB_INACTIVE_H]);
        f.tip("Buat kategori baru");

        // Completed tab pinned on the right (width 32).
        // SAFETY: balanced by PopAxisAlignedClip below.
        unsafe { f.dc.PushAxisAlignedClip(&rect_f(x0, nav_top - 2.0, x1, nav_bot), D2D1_ANTIALIAS_MODE_ALIASED) };
        if let Some(ci) = completed_idx {
            let tab = &data.tabs[ci];
            let cx0 = x1 - TAB_COMPLETED_W;
            let is_active = tab.id == data.active;
            let is_hov = hov == Some((0, ci, 0));
            let alpha = if is_active {
                1.0
            } else if is_hov {
                0.70 + 0.25 * f.hover_t
            } else {
                0.70
            };
            let fill = rgba(tab.color, alpha);
            if is_active {
                let rr = rrect(cx0, nav_top, x1, nav_bot + TAB_FILLET, TAB_FILLET);
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&fill);
                    f.dc.FillRoundedRectangle(&rr, &f.brush);
                }
                icons::draw(f.dc, &f.brush, Icon::FilletTop, cx0 - TAB_FILLET + 1.0, nav_bot - TAB_FILLET, TAB_FILLET);
                // SAFETY: f.brush is valid inside BeginDraw/EndDraw.
                unsafe { f.brush.SetColor(&rgba(t.on_card, 1.0)) };
                icons::draw(
                    f.dc,
                    &f.brush,
                    Icon::Check,
                    cx0 + (TAB_COMPLETED_W - 14.0) * 0.5,
                    nav_top + (TAB_BAR_H - 6.0 - 14.0) * 0.5,
                    14.0,
                );
                f.hit(0, ci, 0, [cx0, nav_top, x1, nav_bot]);
                f.tip("Selesai");
            } else {
                let ty0 = nav_bot - 6.0 - TAB_INACTIVE_H;
                let ty1 = nav_bot - 6.0;
                let rr = rrect(cx0, ty0, x1, ty1, CARD_R);
                // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    f.brush.SetColor(&fill);
                    f.dc.FillRoundedRectangle(&rr, &f.brush);
                    f.brush.SetColor(&rgba(t.on_card, 1.0));
                }
                icons::draw(
                    f.dc,
                    &f.brush,
                    Icon::Check,
                    cx0 + (TAB_COMPLETED_W - 14.0) * 0.5,
                    ty0 + (TAB_INACTIVE_H - 14.0) * 0.5,
                    14.0,
                );
                f.hit(0, ci, 0, [cx0, ty0, x1, ty1]);
                f.tip("Selesai");
            }
        }
        // SAFETY: balances the completed-tab clip above.
        unsafe { f.dc.PopAxisAlignedClip() };

        f.top = feed_top;
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        if hit.kind == 1 {
            return Some(Action::CategoryMenu(None));
        }
        data.tabs.get(hit.a).map(|t| Action::SelectTab(t.id.clone()))
    }

    fn context(&mut self, hit: Hit, data: &Shared) -> Option<Action> {
        self.tab_of(hit, data).map(|id| Action::CategoryMenu(Some(id)))
    }

    fn tab_of(&self, hit: Hit, data: &Shared) -> Option<String> {
        let tab = data.tabs.get(hit.a).filter(|_| hit.kind == 0)?;
        (tab.id != "all" && tab.id != "completed").then(|| tab.id.clone())
    }

    fn animating(&self) -> bool {
        self.scroll.moving()
    }

    fn press(&mut self, hit: Hit, x: f32, _y: f32, data: &Shared) -> bool {
        // nothing to drag without overflow or on the pinned tab: leave it to `click`
        if hit.kind != 0 || self.max_scroll <= 0.0 || data.tabs.get(hit.a).map_or(true, |t| t.id == "completed") {
            return false;
        }
        self.scroll.snap(self.scroll.pos);
        self.drag = Some(Drag { tab: hit.a, x, scroll: self.scroll.pos, moved: false });
        true
    }

    fn drag(&mut self, x: f32, _y: f32) -> bool {
        let Some(d) = self.drag.as_mut() else { return false };
        d.moved |= (x - d.x).abs() >= DRAG_START;
        if !d.moved {
            return false;
        }
        let next = (d.scroll - (x - d.x)).clamp(0.0, self.max_scroll);
        let changed = next != self.scroll.pos;
        self.scroll.snap(next);
        changed
    }

    fn release(&mut self, _x: f32, _y: f32, data: &Shared) -> Option<Action> {
        let d = self.drag.take().filter(|d| !d.moved)?;
        data.tabs.get(d.tab).map(|t| Action::SelectTab(t.id.clone()))
    }

    fn wheel(&mut self, y: f32, notches: f32, horizontal: bool) -> Option<bool> {
        // horizontal wheels arrive without a pointer position
        if self.max_scroll <= 0.0 || (!horizontal && (y < self.nav_top || y > self.nav_bot)) {
            return None;
        }
        let delta = if horizontal { notches } else { -notches } * WHEEL_STEP;
        let before = self.scroll.target();
        if notches.abs() < 1.0 || !self.animate {
            self.scroll.snap((before + delta).clamp(0.0, self.max_scroll));
        } else {
            self.scroll.add(delta, self.max_scroll);
        }
        Some(self.scroll.target() != before)
    }
}
