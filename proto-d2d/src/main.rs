#![windows_subsystem = "windows"]

mod anim;
mod editor;
mod fonts;
mod gfx;
mod icons;
mod model;
mod sync;
mod theme;
mod ui;
mod window;

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use model::Hit;
use sync::Cmd;
use windows::core::{w, Result};
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_QUIT,
};

/// DIPs scrolled per wheel notch.
const WHEEL_STEP: f32 = 56.0;
/// Same delay as the Tauri app (MOUSE_LEAVE_CLOSE_DELAY_MS).
const LEAVE_CLOSE: Duration = Duration::from_millis(1500);

/// Topmost hit under the client pixel; only while the panel is fully open.
fn hit_at(layout: &ui::Layout, (x, y): (i32, i32), value: f32, scale: f32) -> Option<(Hit, [f32; 4])> {
    if value < 1.0 {
        return None;
    }
    let (x, y) = (x as f32 / scale, y as f32 / scale);
    let inside = |r: &[f32; 4]| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3];
    layout.hits.iter().rev().find(|(hit, r)| {
        // cards scroll under the header and tabs: ignore them outside the feed
        inside(r) && (matches!(hit, Hit::Sync | Hit::Close | Hit::Tab(_) | Hit::FocusCheck(_)) || inside(&layout.feed))
    }).copied()
}

struct Editing {
    editor: editor::Editor,
    hit: Hit,
}

/// Close the editor, if open. Returns true when a redraw is needed.
fn finish_edit(editing: &mut Option<Editing>, model: &mut model::Model, commit: bool, tx: &Sender<Cmd>) -> bool {
    let Some(e) = editing.take() else { return false };
    if commit {
        if let Some((project_id, task_id, title)) = model.rename(e.hit, &e.editor.text()) {
            let _ = tx.send(Cmd::Rename { project_id, task_id, title });
        }
    }
    true
}

fn today() -> String {
    // SAFETY: GetLocalTime has no preconditions.
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// "dark"/"light" from the cache; "system" follows the Windows app theme.
fn is_dark(mode: &str) -> bool {
    match mode {
        "dark" => true,
        "light" => false,
        _ => {
            let mut value = 0u32;
            let mut size = 4u32;
            // SAFETY: value and size describe a valid 4-byte buffer for a DWORD.
            let res = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                    w!("AppsUseLightTheme"),
                    RRF_RT_REG_DWORD,
                    None,
                    Some((&mut value as *mut u32).cast()),
                    Some(&mut size),
                )
            };
            res.is_err() || value == 0
        }
    }
}

fn main() -> Result<()> {
    let place = window::placement();
    let hwnd = window::create(&place)?;
    let mut anim = anim::Anim::new();
    let mut gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let mut value = 0.0;
    let mut model = model::Model::new();
    let mut theme_mode = String::from("system");
    model.dark = is_dark(&theme_mode);
    let fonts = fonts::Fonts::load(&gfx.dw_factory());
    let mut layout = ui::Layout { content_max_scroll: 0.0, hits: Vec::new(), feed: [0.0; 4], nav: [0.0; 4], tab_scroll: 0.0, max_tab_scroll: 0.0 };
    // auto-hide: was the pointer over the panel since it opened, and since when is it gone
    let mut visited = false;
    let mut away: Option<Instant> = None;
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
                window::Event::Click { x, y } if !anim.target_open() => {
                    if value <= 0.0 && ui::hit_notch(x, y, place.scale) {
                        anim.toggle(Instant::now());
                        window::set_region(hwnd, &ui::region_rects(true, place.scale));
                        (visited, away) = (false, None);
                        window::watch(hwnd, true);
                        let _ = tx.send(Cmd::Sync);
                    }
                }
                window::Event::Click { x, y } => {
                    let Some((hit, r)) = hit_at(&layout, (x, y), value, place.scale) else { continue };
                    match hit {
                        Hit::Sync => {
                            let _ = tx.send(if needs_login { Cmd::Login } else { Cmd::Sync });
                        }
                        Hit::Close => {
                            anim.toggle(Instant::now());
                            window::watch(hwnd, false);
                            dirty = true;
                        }
                        Hit::Tab(i) => dirty |= model.set_tab(i),
                        Hit::Check(_) | Hit::SubCheck(..) | Hit::FocusCheck(_) => {
                            if let Some((project_id, task_id, done)) = model.toggle(hit) {
                                dirty = true;
                                let _ = tx.send(Cmd::SetDone { project_id, task_id, done });
                            }
                        }
                        Hit::Title(i) | Hit::SubTitle(i, _) => {
                            let Some(text) = model.text_of(hit).map(str::to_owned) else { continue };
                            // keep the editor inside the feed
                            let (t, b) = (r[1].max(layout.feed[1]), r[3].min(layout.feed[3]));
                            let to_px = |v: f32| (v * place.scale).round() as i32;
                            let rect = RECT {
                                left: place.x + to_px(r[0]),
                                top: place.y + to_px(t),
                                right: place.x + to_px(r[2]),
                                bottom: place.y + to_px(b),
                            };
                            let colors = (model.cards[i].color, theme::DARK.on_card);
                            let editor = editor::Editor::open(hwnd, rect, place.scale, &text, colors)?;
                            editing = Some(Editing { editor, hit });
                        }
                        Hit::Card(_) => {}
                    }
                }
                window::Event::Toggle => {
                    anim.toggle(Instant::now());
                    window::set_region(hwnd, &ui::region_rects(true, place.scale));
                    (visited, away) = (false, None);
                    window::watch(hwnd, anim.target_open());
                }
                window::Event::Tick if anim.target_open() => {
                    let (inside, down) = window::pointer_state(hwnd);
                    let now = Instant::now();
                    if inside {
                        (visited, away) = (true, None);
                    } else if visited && editing.is_none() {
                        away.get_or_insert(now);
                    }
                    if (!inside && down) || away.is_some_and(|t| now - t >= LEAVE_CLOSE) {
                        dirty |= finish_edit(&mut editing, &mut model, true, &tx);
                        anim.toggle(now);
                        window::watch(hwnd, false);
                        dirty = true;
                    }
                }
                window::Event::Tick => {}
                window::Event::HWheel { notches } => {
                    let next = (model.tab_scroll + notches * WHEEL_STEP).clamp(0.0, layout.max_tab_scroll);
                    dirty |= next != model.tab_scroll;
                    model.tab_scroll = next;
                }
                window::Event::Move { x, y } => {
                    pointer = Some((x, y));
                    let hover = hit_at(&layout, (x, y), value, place.scale).map(|h| h.0);
                    dirty |= hover != model.hover;
                    model.hover = hover;
                }
                window::Event::Leave => {
                    pointer = None;
                    dirty |= model.hover.take().is_some();
                }
                window::Event::Wheel { notches, y } if {
                    let y = y as f32 / place.scale;
                    y >= layout.nav[1] && y <= layout.nav[3]
                } => {
                    let next = (model.tab_scroll - notches * WHEEL_STEP).clamp(0.0, layout.max_tab_scroll);
                    dirty |= next != model.tab_scroll;
                    model.tab_scroll = next;
                }
                window::Event::Wheel { notches, .. } => {
                    let next = (model.scroll - notches * WHEEL_STEP).clamp(0.0, layout.content_max_scroll);
                    dirty |= next != model.scroll;
                    model.scroll = next;
                }
                window::Event::Paint => {
                    model.dark = is_dark(&theme_mode);
                    dirty = true;
                }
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
                    theme_mode = cache.theme_mode.clone();
                    model.dark = is_dark(&theme_mode);
                    model.set_data(&cache, &today());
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
            let drawn = gfx.draw(|dc, dw| {
                layout = ui::draw(dc, dw, &fonts, v, &model)?;
                Ok(())
            });
            if drawn.is_err() {
                // device lost: rebuild the whole chain and redraw
                drop(gfx);
                gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
                dirty = true;
                continue;
            }
            dirty = false;
            model.tab_scroll = layout.tab_scroll;
            model.tab_reveal = false;
            if model.scroll > layout.content_max_scroll {
                model.scroll = layout.content_max_scroll;
                dirty = true;
            }
            if finished {
                // what sits under a resting pointer may have changed
                let hover = pointer.and_then(|p| hit_at(&layout, p, value, place.scale)).map(|h| h.0);
                dirty |= hover != model.hover;
                model.hover = hover;
            }
            if finished && !anim.target_open() {
                window::set_region(hwnd, &ui::region_rects(false, place.scale));
                gfx.trim();
            }
        }

        // SAFETY: msg is a valid MSG owned by this thread.
        unsafe {
            if anim.is_running() || dirty {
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
