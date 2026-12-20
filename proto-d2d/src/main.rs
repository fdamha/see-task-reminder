#![windows_subsystem = "windows"]

mod anim;
mod gfx;
mod model;
mod ui;
mod window;

use std::time::Instant;
use windows::core::Result;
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

fn main() -> Result<()> {
    let place = window::placement();
    let hwnd = window::create(&place)?;
    let mut anim = anim::Anim::new();
    let mut gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let mut value = 0.0;
    let mut model = model::Model::new();
    let mut pointer: Option<(i32, i32)> = None;
    let mut dirty = true;
    window::set_region(hwnd, &ui::region_rects(false, place.scale));
    window::show(hwnd);

    let mut msg = MSG::default();
    loop {
        for event in window::take_events() {
            match event {
                window::Event::Quit => return Ok(()),
                window::Event::Click { x, y } if ui::hit_notch(x, y, value, place.scale) => {
                    anim.toggle(Instant::now());
                    window::set_region(hwnd, &ui::region_rects(true, place.scale));
                }
                window::Event::Click { x, y } => {
                    if let Some((px, py)) = panel_pos((x, y), value, place.scale) {
                        dirty |= model.click(px, py);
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
