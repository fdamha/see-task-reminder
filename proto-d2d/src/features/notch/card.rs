//! The notch while a deadline reminder is unanswered: a tab with a red glow that grows into a card.

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::ID2D1PathGeometry;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows_numerics::Vector2;

use crate::data::Shared;
use crate::features::{Action, Face, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, rect_f, rgba, rrect};
use crate::ui;

pub const RED: u32 = 0xf87171;
const INK: u32 = 0xf5f1e8;
/// Buttons down the left edge: icon, name, centre below the body top.
const BUTTONS: [(Icon, &str, f32); 3] = [(Icon::Check, "Selesai", 26.0), (Icon::Snooze, "Nanti", 58.0), (Icon::Eye, "Sudah tahu", 90.0)];
pub const BTN_YS: [f32; 3] = [26.0, 58.0, 90.0];
const BTN_DONE: u8 = 0;
const BTN_LATER: u8 = 1;
const BTN_ACK: u8 = 2;
const HIT_SHOW: u8 = 3;
/// How far the contour swells beside a hovered button. With the glow it must fit left of the card.
const BULGE: f32 = 6.0;
const R: f32 = 18.0;

/// The left contour from the top fillet to the bottom one; the right side stays open.
fn contour(f: &Frame, left: f32, top: f32, bot: f32, bulge: Option<(f32, f32)>) -> Result<ID2D1PathGeometry> {
    const K: f32 = 0.5523;
    let p = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let (w, fil) = (ui::WIN_W, ui::NOTCH_FILLET);
    let fx = fil.min((w - left) * 0.5);
    let rx = R.min((w - left) * 0.5);
    // SAFETY: the factory belongs to f.dc; the sink is used only between Open and Close.
    unsafe {
        let geo = f.dc.GetFactory()?.CreatePathGeometry()?;
        let s = geo.Open()?;
        let curve = |a: Vector2, b: Vector2, c: Vector2| s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: a, point2: b, point3: c });
        s.BeginFigure(p(w, top - fil), D2D1_FIGURE_BEGIN_FILLED);
        curve(p(w, top - fil * (1.0 - K)), p(w - fx * (1.0 - K), top), p(w - fx, top));
        s.AddLine(p(left + rx, top));
        curve(p(left + rx * (1.0 - K), top), p(left, top + R * (1.0 - K)), p(left, top + R));
        if let Some((cy, b)) = bulge {
            let (a, z) = ((cy - 20.0).max(top + R), (cy + 20.0).min(bot - R));
            let mid = (a + z) * 0.5;
            let (h1, h2) = ((mid - a) * 0.55, (z - mid) * 0.55);
            s.AddLine(p(left, a));
            curve(p(left, a + h1), p(left - b, mid - h1), p(left - b, mid));
            curve(p(left - b, mid + h2), p(left, z - h2), p(left, z));
        }
        s.AddLine(p(left, bot - R));
        curve(p(left, bot - R * (1.0 - K)), p(left + rx * (1.0 - K), bot), p(left + rx, bot));
        s.AddLine(p(w - fx, bot));
        curve(p(w - fx * (1.0 - K), bot), p(w, bot + fil * (1.0 - K)), p(w, bot + fil));
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        s.Close()?;
        Ok(geo)
    }
}

/// Glow, body and contour line of the tab (`grow` 0) through the card (`grow` 1), in `color`;
/// `glow` is 0..1. `bulge` = the hovered button's centre below the body top.
pub fn shape(f: &mut Frame, data: &Shared, a: f32, color: u32, glow: f32, bulge: Option<f32>) -> Result<()> {
    let grow = data.card;
    let top = data.notch_y + ui::NOTCH_FILLET;
    let bot = top + ui::NOTCH_BODY_H;
    let left = ui::WIN_W - (ui::NOTCH_W + (ui::PANEL_W - ui::NOTCH_W) * grow);
    let bulge = bulge.map(|dy| (top + dy, BULGE * data.hover_t));
    let geo = contour(f, left, top, bot, bulge)?;
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw; geo belongs to dc's factory.
    unsafe {
        // the fill below covers the inner half of each stroke, so the glow only spreads outwards
        f.brush.SetColor(&rgba(color, 0.08 * a * glow));
        for width in [20.0, 15.0, 10.0, 6.0] {
            f.dc.DrawGeometry(&geo, &f.brush, width, None);
        }
        f.brush.SetColor(&rgba(ui::NOTCH_BG, a));
        f.dc.FillGeometry(&geo, &f.brush, None);
        f.brush.SetColor(&rgba(color, 0.75 * a * glow));
        f.dc.DrawGeometry(&geo, &f.brush, 1.2, None);
    }
    Ok(())
}

/// One icon button down the left edge, centred on `at`.
pub fn button(f: &mut Frame, data: &Shared, icon: Icon, (cx, cy): (f32, f32), color: u32, on: bool, a: f32) {
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        if on {
            f.brush.SetColor(&rgba(INK, 0.12 * a * data.hover_t));
            f.dc.FillRoundedRectangle(&rrect(cx - 14.0, cy - 14.0, cx + 14.0, cy + 14.0, 14.0), &f.brush);
        }
        f.brush.SetColor(&rgba(color, if on { a } else { 0.8 * a }));
    }
    icons::draw(f.dc, &f.brush, icon, cx - 8.0, cy - 8.0, 16.0);
}

/// The card's words and buttons; they fade in over the second half of the growth.
pub fn content(f: &mut Frame, data: &Shared, a: f32) -> Result<()> {
    let Some(first) = data.reminder.first() else { return Ok(()) };
    let a = a * ((data.card - 0.5) * 2.0).clamp(0.0, 1.0);
    if a <= 0.0 {
        return Ok(());
    }
    let left = ui::WIN_W - ui::PANEL_W;
    let top = data.notch_y + ui::NOTCH_FILLET;
    let (x0, x1) = (left + 48.0, ui::WIN_W - 16.0);
    let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
    let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
    let head = f.format(Face::Display, DWRITE_FONT_WEIGHT_BOLD, 12.0, lead, mid, false, true)?;
    let side = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, DWRITE_TEXT_ALIGNMENT_TRAILING, mid, false, true)?;
    let title = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.5, lead, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true, true)?;
    let hov = f.hovered();

    // SAFETY: f.brush is valid.
    unsafe { f.brush.SetColor(&rgba(RED, a)) };
    icons::draw(f.dc, &f.brush, Icon::Clock, x0, top + 14.0, 13.0);
    draw_text(f.dc, &f.brush, &head, &first.label, rect_f(x0 + 20.0, top + 10.0, x0 + 150.0, top + 31.0), rgba(RED, a));
    // the hovered button names itself where the project name sits
    let tab = data.cache.tasks.iter().find(|t| t.id == first.task_id).and_then(|t| data.tabs.iter().find(|tab| tab.id == t.project_id));
    let named = hov.and_then(|(kind, ..)| BUTTONS.get(kind as usize));
    let right = named.map(|b| (b.1, INK)).or(tab.map(|t| (t.title.as_str(), t.color)));
    if let Some((text, color)) = right {
        draw_text(f.dc, &f.brush, &side, text, rect_f(x0 + 156.0, top + 10.0, x1, top + 31.0), rgba(color, a));
    }
    draw_text(f.dc, &f.brush, &title, &first.title, rect_f(x0, top + 40.0, x1, top + 82.0), rgba(INK, a));
    let more = data.reminder.len() - 1;
    // one set of buttons at a time: the file's notes wait in one line
    if let Some(view) = data.file.as_ref().filter(|v| !v.notes.is_empty()) {
        let end = if more > 0 { x1 - 84.0 } else { x1 };
        super::file::row(f, data, view, [x0, top + 90.0, end, top + 108.0], a)?;
    }
    if more > 0 {
        draw_text(f.dc, &f.brush, &side, &format!("+{more} lagi"), rect_f(x0, top + 90.0, x1, top + 108.0), rgba(RED, a));
    }

    for (i, (icon, _, dy)) in BUTTONS.iter().enumerate() {
        let on = hov.is_some_and(|h| h.0 == i as u8);
        let color = if i == BTN_DONE as usize { RED } else { INK };
        button(f, data, *icon, (left + 20.0, top + dy), color, on, a);
    }

    // clickable only once fully grown, so nothing is hit while it moves
    if data.card >= 1.0 {
        for (i, (.., dy)) in BUTTONS.iter().enumerate() {
            f.hit(i as u8, i, 0, [left, top + dy - 16.0, left + 40.0, top + dy + 16.0]);
        }
        f.hit(HIT_SHOW, 3, 0, [x0, top + 34.0, x1, top + 86.0]);
        if more > 0 {
            f.hit(HIT_SHOW, 4, 1, [x1 - 80.0, top + 90.0, x1, top + 108.0]);
        }
    }
    Ok(())
}

/// `b` = which reminder a "show" hit points at.
pub fn click(hit: Hit, data: &Shared) -> Option<Action> {
    let alert = data.reminder.get(hit.b)?;
    let task_id = alert.task_id.clone();
    match hit.kind {
        BTN_DONE => {
            let project_id = data.cache.tasks.iter().find(|t| t.id == task_id)?.project_id.clone();
            Some(Action::SetDone { project_id, task_id, done: true })
        }
        BTN_LATER => Some(Action::RemindLater),
        BTN_ACK => Some(Action::RemindAck(task_id)),
        _ => Some(Action::ShowTask(task_id)),
    }
}
