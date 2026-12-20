#![windows_subsystem = "windows"]

mod anim;
mod editor;
mod gfx;
mod model;
mod sync;
mod ui;
mod window;

use std::sync::mpsc::Sender;
use std::time::Instant;

use see_core::models::AppCache;
use sync::Cmd;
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

struct Editing {
    editor: editor::Editor,
    card: usize,
    task: usize,
}

/// Close the editor, if open. Returns true when a redraw is needed.
fn finish_edit(editing: &mut Option<Editing>, model: &mut model::Model, commit: bool, tx: &Sender<Cmd>) -> bool {
    let Some(e) = editing.take() else { return false };
    if commit {
        if let Some((project_id, task_id, title)) = model.rename(e.card, e.task, &e.editor.text()) {
            let _ = tx.send(Cmd::Rename { project_id, task_id, title });
        }
    }
    true
}

/// Same palette and fallback order as the Tauri app (PROJECT_COLOR_HEX).
const COLORS: [(&str, u32); 6] = [
    ("amber", 0xF4D18C),
    ("blue", 0xB7D4F6),
    ("coral", 0xF3B9AA),
    ("plum", 0xF4BDD3),
    ("sage", 0xD9E3AC),
    ("teal", 0xA7E3D6),
];

fn apply(model: &mut model::Model, cache: AppCache) {
    let projects: Vec<(String, String, u32)> = cache
        .projects
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let saved = cache.project_colors.get(&p.id);
            let accent = COLORS
                .iter()
                .find(|(name, _)| Some(*name) == saved.map(String::as_str))
                .unwrap_or(&COLORS[i % COLORS.len()])
                .1;
            (p.id, p.title, accent)
        })
        .collect();
    let tasks: Vec<model::InTask> = cache
        .tasks
        .into_iter()
        .map(|t| model::InTask { id: t.id, project_id: t.project_id, title: t.title, done: t.completed })
        .collect();
    model.set_data(&projects, &tasks);
}

fn main() -> Result<()> {
    let place = window::placement();
    let hwnd = window::create(&place)?;
    let mut anim = anim::Anim::new();
    let mut gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let mut value = 0.0;
    let mut model = model::Model::new();
    let mut pointer: Option<(i32, i32)> = None;
    // open editor and the row it edits
    let mut editing: Option<Editing> = None;
    let raw = hwnd.0 as isize;
    let (tx, rx) = sync::start(move || window::post_data(raw));
    let mut needs_login = false;
    let mut dirty = true;
    window::set_region(hwnd, &ui::region_rects(false, place.scale));
    window::show(hwnd);

    let mut msg = MSG::default();
    loop {
        for event in window::take_events() {
            // anything that moves or re-targets the panel ends the edit first
            if matches!(event, window::Event::Click { .. } | window::Event::Toggle | window::Event::Wheel { .. }) {
                dirty |= finish_edit(&mut editing, &mut model, true, &tx);
            }
            match event {
                window::Event::Quit => return Ok(()),
                window::Event::Click { x, y } if ui::hit_notch(x, y, value, place.scale) => {
                    anim.toggle(Instant::now());
                    window::set_region(hwnd, &ui::region_rects(true, place.scale));
                    if anim.target_open() {
                        let _ = tx.send(Cmd::Sync);
                    }
                }
                window::Event::Click { x, y } => {
                    if let Some((px, py)) = panel_pos((x, y), value, place.scale) {
                        if ui::hit_status(px, py) {
                            let _ = tx.send(if needs_login { Cmd::Login } else { Cmd::Sync });
                        } else if let Some(model::Hit::Title { card, task }) = model.hit(px, py) {
                            let [l, t, r, b] = model.title_rect(card, task);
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
                            let editor = editor::Editor::open(hwnd, rect, place.scale, text)?;
                            editing = Some(Editing { editor, card, task });
                        } else if let Some((project_id, task_id, done)) = model.click(px, py) {
                            dirty = true;
                            let _ = tx.send(Cmd::SetDone { project_id, task_id, done });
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
                // handled below
                window::Event::Data => {}
                window::Event::EditDone { commit } => {
                    dirty |= finish_edit(&mut editing, &mut model, commit, &tx);
                }
            }
        }

        // Card indices move when data changes, so updates wait while the editor is open.
        if editing.is_none() {
            for update in rx.try_iter() {
                if let Some(cache) = update.cache {
                    apply(&mut model, cache);
                    model.set_hover(pointer.and_then(|p| panel_pos(p, value, place.scale)));
                }
                model.status = update.status;
                needs_login = update.needs_login;
                dirty = true;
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
