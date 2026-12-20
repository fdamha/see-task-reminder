#![windows_subsystem = "windows"]

mod anim;
mod editor;
mod gfx;
mod model;
mod ui;
mod window;

use std::time::Instant;
use windows::core::Result;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_QUIT,
};

/// DIPs scrolled per wheel notch.
const WHEEL_STEP: f32 = 56.0;

/// Client pixels -> panel-local DIPs; only while the panel is fully open.
fn panel_pos((x, y): (i32, i32), value: f32, scale: f32) -> Option<(f32, f32)> {
    let px = x as f32 / scale - ui::panel_left(value);
    (value >= 1.0 && px >= 0.0).then(|| (px, y as f32 / scale))
}

/// Close the editor, if open. Returns true when a redraw is needed.
fn finish_edit(editing: &mut Option<(editor::Editor, usize, usize)>, model: &mut model::Model, commit: bool) -> bool {
    let Some((editor, card, task)) = editing.take() else { return false };
    if commit {
        model.rename(card, task, &editor.text());
    }
    true
}

fn main() -> Result<()> {
    let place = window::placement();
    let hwnd = window::create(&place)?;
    let mut anim = anim::Anim::new();
    let mut gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let mut value = 0.0;
    let mut model = model::Model::new();
    let mut pointer: Option<(i32, i32)> = None;
    // open editor and the (card, task) it edits
    let mut editing: Option<(editor::Editor, usize, usize)> = None;
    let mut dirty = true;
    window::set_region(hwnd, &ui::region_rects(false, place.scale));
    window::show(hwnd);

    let mut msg = MSG::default();
    loop {
        for event in window::take_events() {
            // anything that moves or re-targets the panel ends the edit first
            if matches!(event, window::Event::Click { .. } | window::Event::Toggle | window::Event::Wheel { .. }) {
                dirty |= finish_edit(&mut editing, &mut model, true);
            }
            match event {
                window::Event::Quit => return Ok(()),
                window::Event::Click { x, y } if ui::hit_notch(x, y, value, place.scale) => {
                    anim.toggle(Instant::now());
                    window::set_region(hwnd, &ui::region_rects(true, place.scale));
                }
                window::Event::Click { x, y } => {
                    if let Some((px, py)) = panel_pos((x, y), value, place.scale) {
                        if let Some(model::Hit::Title { card, task }) = model.hit(px, py) {
                            let [l, t, r, b] = model::title_rect(card, task, model.scroll);
                            let left = ui::panel_left(1.0);
                            // keep the editor below the fixed header and inside the panel
                            let (t, b) = (t.max(model::GRID_TOP), b.min(ui::PANEL_H));
                            let to_px = |v: f32| (v * place.scale).round() as i32;
                            let rect = RECT {
                                left: place.x + to_px(left + l),
                                top: place.y + to_px(t),
                                right: place.x + to_px(left + r),
                                bottom: place.y + to_px(b),
                            };
                            let text = &model.cards[card].tasks[task].title;
                            editing = Some((editor::Editor::open(hwnd, rect, place.scale, text)?, card, task));
                        } else {
                            dirty |= model.click(px, py);
                        }
                    }
                }
                window::Event::Toggle => {
                    anim.toggle(Instant::now());
                    window::set_region(hwnd, &ui::region_rects(true, place.scale));
                }
                window::Event::Move { x, y } => {
                    pointer = Some((x, y));
                    dirty |= model.set_hover(panel_pos((x, y), value, place.scale));
                }
                window::Event::Leave => {
                    pointer = None;
                    dirty |= model.set_hover(None);
                }
                window::Event::Wheel { notches } => {
                    if model.scroll_by(-notches * WHEEL_STEP) {
                        dirty = true;
                        model.set_hover(pointer.and_then(|p| panel_pos(p, value, place.scale)));
                    }
                }
                window::Event::Paint => dirty = true,
                window::Event::EditDone { commit } => {
                    dirty |= finish_edit(&mut editing, &mut model, commit);
                }
            }
        }

        let animating = anim.is_running();
        if animating || dirty {
            gfx.wait_frame();
            let (v, finished) = anim.tick(Instant::now());
            value = v;
            if gfx.draw(|dc, dw| ui::draw(dc, dw, v, &model)).is_err() {
                // device lost: rebuild the whole chain and redraw
                drop(gfx);
                gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
                dirty = true;
                continue;
            }
            dirty = false;
            if finished && !anim.target_open() {
                window::set_region(hwnd, &ui::region_rects(false, place.scale));
                gfx.trim();
            }
        }

        // SAFETY: msg is a valid MSG owned by this thread.
        unsafe {
            if anim.is_running() {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            } else {
                if GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
