#![windows_subsystem = "windows"]

mod anim;
mod behavior;
mod editor;
mod fonts;
mod gfx;
mod icons;
mod model;
mod sync;
mod system;
mod theme;
mod tray;
mod ui;
mod window;

use std::sync::mpsc::Sender;
use std::time::Instant;

use behavior::{Behavior, ManualFocus, OpenReason};
use model::Hit;
use sync::Cmd;
use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_QUIT,
};

/// DIPs scrolled per wheel notch.
const WHEEL_STEP: f32 = 56.0;

/// Topmost hit under the client pixel; only while the panel is fully open.
fn hit_at(layout: &ui::Layout, (x, y): (i32, i32), value: f32, scale: f32) -> Option<(Hit, [f32; 4])> {
    if value < 1.0 {
        return None;
    }
    let (x, y) = (x as f32 / scale, y as f32 / scale);
    let inside = |r: &[f32; 4]| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3];
    layout.hits.iter().rev().find(|(hit, r)| {
        // cards scroll under the header and tabs: ignore them outside the feed
        inside(r) && (matches!(hit, Hit::Sync | Hit::Pin | Hit::Close | Hit::Tab(_) | Hit::FocusCheck(_)) || inside(&layout.feed))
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

/// Open/close state shared by every trigger (notch, hotkey, tray, wake, timers).
struct Panel {
    hwnd: HWND,
    anim: anim::Anim,
    behavior: Behavior,
    /// Foreground window to give the keyboard back to.
    prev_focus: Option<HWND>,
    tx: Sender<Cmd>,
}

impl Panel {
    fn is_open(&self) -> bool {
        self.anim.target_open()
    }

    fn open(&mut self, reason: OpenReason, model: &model::Model, scale: f32) {
        if self.is_open() {
            return;
        }
        let now = Instant::now();
        self.anim.toggle(now);
        self.behavior.opened(reason, now);
        window::set_region(self.hwnd, &ui::region_rects(true, scale, model.panel_h));
        window::watch(self.hwnd, true);
        // only the keyboard/tray paths take focus: peek, wake and clicks leave CAD alone
        if reason == OpenReason::Keyboard {
            self.prev_focus = Some(system::take_focus(self.hwnd));
        }
        let _ = self.tx.send(Cmd::Sync);
    }

    /// `restore` is false when the user already moved to another window.
    fn close(&mut self, restore: bool) {
        if !self.is_open() {
            return;
        }
        self.anim.toggle(Instant::now());
        self.behavior.closed();
        window::watch(self.hwnd, false);
        if let Some(prev) = self.prev_focus.take() {
            if restore {
                system::restore_focus(self.hwnd, prev);
            }
        }
    }

    fn toggle(&mut self, model: &model::Model, scale: f32) {
        if self.is_open() {
            self.close(true);
        } else {
            self.open(OpenReason::Keyboard, model, scale);
        }
    }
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
    // a second launch only opens the running one
    let Some(_instance) = system::single_instance() else {
        system::signal_existing(window::CLASS, window::WM_OPEN);
        return Ok(());
    };
    let mut place = window::placement();
    let hwnd = window::create(&place)?;
    let mut gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let mut value = 0.0;
    let mut model = model::Model::new();
    let mut theme_mode = String::from("system");
    model.dark = is_dark(&theme_mode);
    model.panel_h = place.panel_h;
    let fonts = fonts::Fonts::load(&gfx.dw_factory());
    let mut layout = ui::Layout { content_max_scroll: 0.0, hits: Vec::new(), feed: [0.0; 4], nav: [0.0; 4], tab_scroll: 0.0, max_tab_scroll: 0.0 };
    let mut pointer: Option<(i32, i32)> = None;
    // open editor and the row it edits
    let mut editing: Option<Editing> = None;
    let raw = hwnd.0 as isize;
    let (tx, rx) = sync::start(move || window::post_data(raw));
    let mut needs_login = false;
    let mut dirty = true;
    window::set_region(hwnd, &ui::region_rects(false, place.scale, model.panel_h));
    window::show(hwnd);
    let mut panel = Panel { hwnd, anim: anim::Anim::new(), behavior: Behavior::new(), prev_focus: None, tx: tx.clone() };
    // a taken hotkey is not fatal: notch and tray still work
    let _ = system::register_hotkey(hwnd);
    system::register_session(hwnd);
    system::watch_foreground();
    let tray = tray::Tray::new(hwnd);
    window::start_focus_poll(hwnd);

    let mut msg = MSG::default();
    loop {
        for event in window::take_events() {
            // anything that moves or re-targets the panel ends the edit first
            if matches!(event, window::Event::Click { .. } | window::Event::Toggle | window::Event::Wheel { .. }) {
                dirty |= finish_edit(&mut editing, &mut model, true, &tx);
            }
            match event {
                window::Event::Click { x, y } if !panel.is_open() => {
                    if value <= 0.0 && ui::hit_notch(x, y, place.scale, model.panel_h) {
                        panel.open(OpenReason::Click, &model, place.scale);
                    }
                }
                window::Event::Click { x, y } => {
                    let Some((hit, r)) = hit_at(&layout, (x, y), value, place.scale) else { continue };
                    match hit {
                        Hit::Sync => {
                            let _ = tx.send(if needs_login { Cmd::Login } else { Cmd::Sync });
                        }
                        Hit::Pin => {
                            panel.behavior.toggle_pin();
                            dirty = true;
                        }
                        Hit::Close => {
                            panel.close(true);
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
                window::Event::Toggle | window::Event::Hotkey => {
                    panel.toggle(&model, place.scale);
                    dirty = true;
                }
                window::Event::Open => {
                    panel.open(OpenReason::Keyboard, &model, place.scale);
                    dirty = true;
                }
                window::Event::Escape if panel.behavior.close_on_escape() => {
                    panel.close(true);
                    dirty = true;
                }
                window::Event::Escape => {}
                // a click on the tray icon is left to the tray handler, or it would reopen at once
                window::Event::Deactivate
                    if panel.behavior.close_on_blur(editing.is_some()) && !system::taskbar_under_cursor() =>
                {
                    panel.close(false);
                    dirty = true;
                }
                window::Event::Deactivate => {}
                window::Event::Tick if panel.is_open() => {
                    let (inside, down) = window::pointer_state(hwnd);
                    let down = down && !system::taskbar_under_cursor();
                    if panel.behavior.tick(Instant::now(), inside, down, editing.is_some()) {
                        finish_edit(&mut editing, &mut model, true, &tx);
                        panel.close(inside || !down);
                        dirty = true;
                    }
                }
                window::Event::Tick => {
                    if panel.behavior.peek_due(Instant::now()) {
                        panel.open(OpenReason::Peek, &model, place.scale);
                        dirty = true;
                    }
                }
                window::Event::FocusPoll => {
                    panel.behavior.set_fullscreen(system::fullscreen_busy());
                }
                window::Event::Power(system::Power::Pause) => {
                    panel.behavior.pause();
                    let _ = tx.send(Cmd::Pause);
                }
                window::Event::Power(system::Power::Resume) => {
                    if panel.behavior.resume(Instant::now()) {
                        let _ = tx.send(Cmd::Resume);
                        if !panel.behavior.focus_active(Instant::now()) {
                            panel.open(OpenReason::Wake, &model, place.scale);
                            dirty = true;
                        }
                    }
                }
                window::Event::Display => {
                    finish_edit(&mut editing, &mut model, true, &tx);
                    place = window::placement();
                    model.panel_h = place.panel_h;
                    window::place(hwnd, &place);
                    // one composition target per window: drop the old chain first
                    drop(gfx);
                    gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
                    let open = panel.is_open() || panel.anim.is_running();
                    window::set_region(hwnd, &ui::region_rects(open, place.scale, model.panel_h));
                    dirty = true;
                }
                window::Event::TaskbarCreated => {
                    if let Some(t) = &tray {
                        t.re_add();
                    }
                }
                window::Event::Tray(tray::TrayClick::Left) => {
                    panel.toggle(&model, place.scale);
                    dirty = true;
                }
                window::Event::Tray(tray::TrayClick::Menu) => {
                    let mode = panel.behavior.manual_focus(Instant::now());
                    let hour = matches!(mode, ManualFocus::Until(_));
                    let choice = tray::menu(hwnd, hour, mode == ManualFocus::Indefinite);
                    // the menu needed the foreground: hand it straight back
                    system::restore_focus(hwnd, system::last_app());
                    match choice {
                        Some(tray::TrayCmd::Toggle) => {
                            panel.toggle(&model, place.scale);
                            dirty = true;
                        }
                        Some(tray::TrayCmd::Focus1h) => panel.behavior.toggle_manual_focus(true, Instant::now()),
                        Some(tray::TrayCmd::FocusIndefinite) => panel.behavior.toggle_manual_focus(false, Instant::now()),
                        Some(tray::TrayCmd::Sync) => {
                            let _ = tx.send(Cmd::Sync);
                        }
                        Some(tray::TrayCmd::Login) => {
                            let _ = tx.send(Cmd::Login);
                        }
                        Some(tray::TrayCmd::Quit) => return Ok(()),
                        None => {}
                    }
                }
                window::Event::HWheel { notches } => {
                    let next = (model.tab_scroll + notches * WHEEL_STEP).clamp(0.0, layout.max_tab_scroll);
                    dirty |= next != model.tab_scroll;
                    model.tab_scroll = next;
                }
                window::Event::Move { x, y } => {
                    if !panel.is_open() && value <= 0.0 {
                        panel.behavior.hover_notch(Instant::now());
                        window::watch(hwnd, true);
                    }
                    pointer = Some((x, y));
                    let hover = hit_at(&layout, (x, y), value, place.scale).map(|h| h.0);
                    dirty |= hover != model.hover;
                    model.hover = hover;
                }
                window::Event::Leave => {
                    if !panel.is_open() {
                        panel.behavior.leave_notch();
                        window::watch(hwnd, false);
                    }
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

        // state the drawing depends on, whatever changed it
        let dim = panel.behavior.focus_active(Instant::now());
        let pinned = panel.behavior.pinned();
        dirty |= dim != model.dim || pinned != model.pinned;
        (model.dim, model.pinned) = (dim, pinned);

        let animating = panel.anim.is_running();
        if animating || dirty {
            gfx.wait_frame();
            let (v, finished) = panel.anim.tick(Instant::now());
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
            if finished && !panel.is_open() {
                window::set_region(hwnd, &ui::region_rects(false, place.scale, model.panel_h));
                gfx.trim();
            }
        }

        // SAFETY: msg is a valid MSG owned by this thread.
        unsafe {
            if panel.anim.is_running() || dirty {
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
