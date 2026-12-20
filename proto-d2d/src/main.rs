#![windows_subsystem = "windows"]

mod anim;
mod behavior;
mod data;
mod editor;
mod features;
mod fonts;
mod gfx;
mod icons;
mod menu;
mod paint;
mod snooze;
mod sync;
mod system;
mod theme;
mod tray;
mod ui;
mod window;

use std::sync::mpsc::Sender;
use std::time::Instant;

use behavior::{Behavior, ManualFocus, OpenReason};
use data::{Shared, TaskChange};
use features::{Action, EditRequest, EditTarget, Feature, Hit};
use sync::Cmd;
use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_QUIT,
};

/// Topmost hit under the client pixel; only while the panel is fully open.
fn hit_at(hits: &[(Hit, [f32; 4])], (x, y): (i32, i32), value: f32, scale: f32) -> Option<(Hit, [f32; 4])> {
    if value < 1.0 {
        return None;
    }
    let (x, y) = (x as f32 / scale, y as f32 / scale);
    hits.iter().rev().find(|(_, r)| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]).copied()
}

struct SubtaskEditor {
    rect: RECT,
    color: u32,
    display: bool,
    size: f32,
}

struct Editing {
    editor: editor::Editor,
    target: EditTarget,
    old: String,
    next_subtask: Option<SubtaskEditor>,
}

const MAX_TITLE_CHARS: usize = 1024;
const MAX_NOTES_CHARS: usize = 8192;
/// Vertical step (DIPs) when reopening NewSubtask after Enter.
const SUBTASK_ROW_STEP: f32 = 20.0;

/// Split card editor text into trimmed (title, notes). Returns `None` if the title is empty.
fn split_card_text(raw: &str) -> Option<(String, String)> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let (first, rest) = normalized.split_once('\n').unwrap_or((&normalized, ""));
    let title: String = first.trim().chars().take(MAX_TITLE_CHARS).collect();
    if title.is_empty() {
        return None;
    }
    let notes: String = rest.trim().chars().take(MAX_NOTES_CHARS).collect();
    Some((title, notes))
}

/// A delete that can still be undone.
struct PendingDelete {
    project_id: String,
    task_id: String,
}

/// The undo window is over (or another delete came): write it.
fn commit_delete(pending: &mut Option<PendingDelete>, data: &mut Shared, hwnd: HWND, tx: &Sender<Cmd>) {
    let Some(p) = pending.take() else { return };
    window::undo_timer(hwnd, false);
    data.toast = None;
    let _ = tx.send(Cmd::Delete { project_id: p.project_id, task_id: p.task_id });
}

fn data_changed(data: &Shared, list: &mut [Box<dyn Feature>]) {
    for f in list {
        f.data_changed(data);
    }
}

/// Hand the draft text to quick-add; on submit it asks for a new task.
fn draft(text: &str, submit: bool, data: &Shared, list: &mut [Box<dyn Feature>], tx: &Sender<Cmd>) {
    for f in list {
        if let Some(Action::Add(task)) = f.draft(text, submit, data) {
            let _ = tx.send(Cmd::Create(task));
        }
    }
}

/// Apply a local edit to the shared data and let every feature update its view.
fn apply(data: &mut Shared, list: &mut [Box<dyn Feature>], change: TaskChange) {
    data.apply(&change);
    for f in list {
        f.task_changed(&change);
    }
}

/// Close the editor, if open. Returns true when a redraw is needed. The editor window moves to
/// `closing` and is destroyed after that redraw, so the old title never shows through.
fn finish_edit(
    editing: &mut Option<Editing>,
    closing: &mut Option<editor::Editor>,
    data: &mut Shared,
    list: &mut [Box<dyn Feature>],
    commit: bool,
    enter: bool,
    hwnd: HWND,
    scale: f32,
    tx: &Sender<Cmd>,
) -> bool {
    let Some(e) = editing.take() else { return false };
    let text = e.editor.text();
    let prev_fg = e.editor.prev_fg();
    *closing = Some(e.editor);
    match e.target {
        // the draft is kept whatever closed the editor; only Enter sends it
        EditTarget::Draft => draft(&text, enter, data, list, tx),
        EditTarget::Title { project_id, task_id } => {
            // pasted line breaks: a task title is one line
            let text = text.replace(['\r', '\n'], " ");
            let title = text.trim();
            if commit && !title.is_empty() && title != e.old {
                apply(data, list, TaskChange { task_id: task_id.clone(), done: None, title: Some(title.to_owned()) });
                let _ = tx.send(Cmd::Edit { project_id, task_id, title: Some(title.to_owned()), notes: None });
            }
        }
        EditTarget::Card { project_id, task_id } => {
            if commit {
                if let Some((title, notes)) = split_card_text(&text) {
                    let (old_title, old_notes) = split_card_text(&e.old).unwrap_or_default();
                    let title_patch = (title != old_title).then_some(title);
                    let notes_patch = (notes != old_notes).then_some(notes);
                    if title_patch.is_some() || notes_patch.is_some() {
                        data.set_card(&task_id, title_patch.as_deref(), notes_patch.as_deref());
                        data_changed(data, list);
                        let _ = tx.send(Cmd::Edit { project_id, task_id, title: title_patch, notes: notes_patch });
                    }
                }
            }
        }
        EditTarget::NewSubtask { project_id, parent_id } => {
            let text = text.replace(['\r', '\n'], " ");
            let title = text.trim();
            if commit && enter && !title.is_empty() {
                let _ = tx.send(Cmd::AddSubtask {
                    project_id: project_id.clone(),
                    parent_id: parent_id.clone(),
                    title: title.to_owned(),
                });
                if let Some(mut next) = e.next_subtask {
                    let step = (SUBTASK_ROW_STEP * scale).round() as i32;
                    next.rect.top += step;
                    next.rect.bottom += step;
                    if let Ok(mut editor) = editor::Editor::open(
                        hwnd,
                        next.rect,
                        scale,
                        "",
                        (next.color, theme::DARK.on_card),
                        next.display,
                        next.size,
                        editor::Mode::Single,
                    ) {
                        editor.set_prev_fg(prev_fg);
                        *editing = Some(Editing {
                            editor,
                            target: EditTarget::NewSubtask { project_id, parent_id },
                            old: String::new(),
                            next_subtask: Some(next),
                        });
                    }
                }
            }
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

    fn open(&mut self, reason: OpenReason, panel_h: f32, scale: f32) {
        if self.is_open() {
            return;
        }
        let now = Instant::now();
        self.anim.toggle(now);
        self.behavior.opened(reason, now);
        window::set_region(self.hwnd, &ui::region_rects(true, scale, panel_h));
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

    fn toggle(&mut self, panel_h: f32, scale: f32) {
        if self.is_open() {
            self.close(true);
        } else {
            self.open(OpenReason::Keyboard, panel_h, scale);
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
    let mut data = Shared::new(place.panel_h);
    let mut list = features::all();
    let mut hover: Option<Hit> = None;
    let mut theme_mode = String::from("system");
    data.dark = is_dark(&theme_mode);
    let fonts = fonts::Fonts::load(&gfx.dw_factory());
    let mut hits: Vec<(Hit, [f32; 4])> = Vec::new();
    let mut pointer: Option<(i32, i32)> = None;
    // open editor and the row it edits
    let mut editing: Option<Editing> = None;
    let mut closing: Option<editor::Editor> = None;
    let mut pending: Option<PendingDelete> = None;
    let raw = hwnd.0 as isize;
    let (tx, rx, worker) = sync::start(move || window::post_data(raw));
    let mut needs_login = false;
    let mut dirty = true;
    window::set_region(hwnd, &ui::region_rects(false, place.scale, data.panel_h));
    window::show(hwnd);
    let mut panel = Panel { hwnd, anim: anim::Anim::new(), behavior: Behavior::new(), prev_focus: None, tx: tx.clone() };
    panel.anim.set_enabled(system::animations_enabled());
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
            if matches!(
                event,
                window::Event::Click { .. }
                    | window::Event::RClick { .. }
                    | window::Event::Toggle
                    | window::Event::Wheel { .. }
                    | window::Event::Key(_)
            ) {
                dirty |= finish_edit(&mut editing, &mut closing, &mut data, &mut list, true, false, hwnd, place.scale, &tx);
            }
            // what a click or key asked for, carried out after the match
            let mut action: Option<Action> = None;
            match event {
                window::Event::Click { x, y } if !panel.is_open() => {
                    if value <= 0.0 && ui::hit_notch(x, y, place.scale, data.panel_h) {
                        panel.open(OpenReason::Click, data.panel_h, place.scale);
                    }
                }
                window::Event::Click { x, y } => {
                    if let Some((hit, r)) = hit_at(&hits, (x, y), value, place.scale) {
                        action = list[hit.owner].click(hit, r, &data);
                    }
                }
                window::Event::RClick { x, y } if panel.is_open() => {
                    if let Some((hit, _)) = hit_at(&hits, (x, y), value, place.scale) {
                        action = list[hit.owner].context(hit, &data);
                    }
                }
                window::Event::RClick { .. } => {}
                window::Event::Key(key) if panel.is_open() && value >= 1.0 => {
                    if let Some(a) = list.iter_mut().find_map(|f| f.key(key, &data)) {
                        action = a;
                        dirty = true;
                    }
                }
                window::Event::Key(_) => {}
                window::Event::Undo => action = Some(Action::Undo),
                window::Event::DeleteDue => {
                    commit_delete(&mut pending, &mut data, hwnd, &tx);
                    dirty = true;
                }
                window::Event::EditChanged => {
                    if let Some(e) = editing.as_ref().filter(|e| matches!(e.target, EditTarget::Draft)) {
                        draft(&e.editor.text(), false, &data, &mut list, &tx);
                        dirty = true;
                    }
                }
                window::Event::Toggle | window::Event::Hotkey => {
                    panel.toggle(data.panel_h, place.scale);
                    dirty = true;
                }
                window::Event::Open => {
                    panel.open(OpenReason::Keyboard, data.panel_h, place.scale);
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
                        finish_edit(&mut editing, &mut closing, &mut data, &mut list, true, false, hwnd, place.scale, &tx);
                        panel.close(inside || !down);
                        dirty = true;
                    }
                }
                window::Event::Tick => {
                    if panel.behavior.peek_due(Instant::now()) {
                        panel.open(OpenReason::Peek, data.panel_h, place.scale);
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
                            panel.open(OpenReason::Wake, data.panel_h, place.scale);
                            dirty = true;
                        }
                    }
                }
                window::Event::Display => {
                    panel.anim.set_enabled(system::animations_enabled());
                    finish_edit(&mut editing, &mut closing, &mut data, &mut list, true, false, hwnd, place.scale, &tx);
                    place = window::placement();
                    data.panel_h = place.panel_h;
                    window::place(hwnd, &place);
                    // one composition target per window: drop the old chain first
                    drop(gfx);
                    gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
                    let open = panel.is_open() || panel.anim.is_running();
                    window::set_region(hwnd, &ui::region_rects(open, place.scale, data.panel_h));
                    dirty = true;
                }
                window::Event::TaskbarCreated => {
                    if let Some(t) = &tray {
                        t.re_add();
                    }
                }
                window::Event::Tray(tray::TrayClick::Left) => {
                    panel.toggle(data.panel_h, place.scale);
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
                            panel.toggle(data.panel_h, place.scale);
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
                        Some(tray::TrayCmd::Quit) => {
                            if pending.is_some() {
                                // let the worker write the delete before the process ends
                                commit_delete(&mut pending, &mut data, hwnd, &tx);
                                drop(panel);
                                drop(tx);
                                let _ = worker.join();
                            }
                            return Ok(());
                        }
                        None => {}
                    }
                }
                window::Event::HWheel { notches } => {
                    dirty |= list.iter_mut().find_map(|f| f.wheel(0.0, notches, true)).unwrap_or(false);
                }
                window::Event::Move { x, y } => {
                    if !panel.is_open() && value <= 0.0 {
                        panel.behavior.hover_notch(Instant::now());
                        window::watch(hwnd, true);
                    }
                    pointer = Some((x, y));
                    let now = hit_at(&hits, (x, y), value, place.scale).map(|h| h.0);
                    dirty |= now != hover;
                    hover = now;
                }
                window::Event::Leave => {
                    if !panel.is_open() {
                        panel.behavior.leave_notch();
                        window::watch(hwnd, false);
                    }
                    pointer = None;
                    dirty |= hover.take().is_some();
                }
                window::Event::Wheel { notches, y } => {
                    let y = y as f32 / place.scale;
                    dirty |= list.iter_mut().find_map(|f| f.wheel(y, notches, false)).unwrap_or(false);
                }
                window::Event::Paint => {
                    panel.anim.set_enabled(system::animations_enabled());
                    data.dark = is_dark(&theme_mode);
                    dirty = true;
                }
                // handled below
                window::Event::Data => {}
                window::Event::EditDone { commit, enter } => {
                    dirty |= finish_edit(&mut editing, &mut closing, &mut data, &mut list, commit, enter, hwnd, place.scale, &tx);
                }
            }

            let mut snooze_choice: Option<(String, String, snooze::Choice)> = None;
            let mut restore_fg: Option<HWND> = None;
            let action = match action {
                Some(Action::Menu(req)) => {
                    let (pick, prev_fg) = menu::card(hwnd, req.done, req.add_subtask.is_some());
                    match pick {
                        Some(menu::Pick::ToggleDone) => Some(Action::SetDone {
                            project_id: req.project_id,
                            task_id: req.task_id,
                            done: !req.done,
                        }),
                        Some(menu::Pick::Edit) => {
                            restore_fg = Some(prev_fg);
                            Some(Action::Edit(req.edit))
                        }
                        Some(menu::Pick::AddSubtask) => {
                            restore_fg = req.add_subtask.as_ref().map(|_| prev_fg);
                            req.add_subtask.map(Action::Edit)
                        }
                        Some(menu::Pick::Snooze(choice)) => {
                            snooze_choice = Some((req.project_id, req.task_id, choice));
                            None
                        }
                        Some(menu::Pick::Copy) => {
                            menu::copy(hwnd, &req.copy);
                            None
                        }
                        Some(menu::Pick::Delete) => Some(Action::Delete {
                            project_id: req.project_id,
                            task_id: req.task_id,
                        }),
                        None => None,
                    }
                }
                other => other,
            };

            match action {
                None | Some(Action::Menu(_)) => {}
                Some(Action::Sync) => {
                    let _ = tx.send(if needs_login { Cmd::Login } else { Cmd::Sync });
                }
                Some(Action::TogglePin) => {
                    panel.behavior.toggle_pin();
                    dirty = true;
                }
                Some(Action::Close) => {
                    panel.close(true);
                    dirty = true;
                }
                Some(Action::SelectTab(id)) => {
                    if data.select_tab(&id) {
                        for f in &mut list {
                            f.tab_changed(&data);
                        }
                        hover = None;
                        dirty = true;
                    }
                }
                Some(Action::SetDone { project_id, task_id, done }) => {
                    apply(&mut data, &mut list, TaskChange { task_id: task_id.clone(), done: Some(done), title: None });
                    dirty = true;
                    let _ = tx.send(Cmd::SetDone { project_id, task_id, done });
                }
                Some(Action::Edit(EditRequest { target, text, rect, color, display, size })) => {
                    let to_px = |v: f32| (v * place.scale).round() as i32;
                    let rect = RECT {
                        left: place.x + to_px(rect[0]),
                        top: place.y + to_px(rect[1]),
                        right: place.x + to_px(rect[2]),
                        bottom: place.y + to_px(rect[3]),
                    };
                    let mode = match target {
                        EditTarget::Draft => editor::Mode::Draft,
                        EditTarget::Card { .. } => editor::Mode::Multi,
                        EditTarget::Title { .. } | EditTarget::NewSubtask { .. } => editor::Mode::Single,
                    };
                    let is_subtask = matches!(target, EditTarget::NewSubtask { .. });
                    let initial = if is_subtask { "" } else { &text };
                    let mut editor = editor::Editor::open(hwnd, rect, place.scale, initial, (color, theme::DARK.on_card), display, size, mode)?;
                    if let Some(fg) = restore_fg {
                        editor.set_prev_fg(fg);
                    }
                    let next_subtask = is_subtask.then_some(SubtaskEditor { rect, color, display, size });
                    editing = Some(Editing { editor, target, old: text, next_subtask });
                }
                Some(Action::Add(task)) => {
                    let _ = tx.send(Cmd::Create(task));
                }
                Some(Action::Delete { project_id, task_id }) => {
                    commit_delete(&mut pending, &mut data, hwnd, &tx);
                    let title = data.cache.tasks.iter().find(|t| t.id == task_id).map(|t| t.title.clone()).unwrap_or_default();
                    data.hide(&task_id);
                    data.toast = Some(format!("Dihapus: {title}"));
                    pending = Some(PendingDelete { project_id, task_id });
                    window::undo_timer(hwnd, true);
                    data_changed(&data, &mut list);
                    hover = None;
                    dirty = true;
                }
                Some(Action::Undo) => {
                    if let Some(p) = pending.take() {
                        window::undo_timer(hwnd, false);
                        data.toast = None;
                        data.unhide(&p.task_id);
                        data_changed(&data, &mut list);
                        hover = None;
                        dirty = true;
                    }
                }
                Some(Action::Snooze { project_id, task_id }) => {
                    if let Some(choice) = snooze::menu(hwnd) {
                        snooze_choice = Some((project_id, task_id, choice));
                    }
                }
            }

            if let Some((project_id, task_id, choice)) = snooze_choice {
                let due = snooze::due_date(choice, &today());
                data.set_due(&task_id, due.clone());
                data_changed(&data, &mut list);
                let _ = tx.send(Cmd::SetDue { project_id, task_id, due });
                hover = None;
                dirty = true;
            }
        }

        // Data updates wait while editing, except during NewSubtask so added subtasks appear live.
        if editing.as_ref().is_none_or(|e| matches!(e.target, EditTarget::NewSubtask { .. })) {
            for update in rx.try_iter() {
                if let Some(cache) = update.cache {
                    theme_mode = cache.theme_mode.clone();
                    data.dark = is_dark(&theme_mode);
                    data.set_data(&cache, &today());
                    for f in &mut list {
                        f.data_changed(&data);
                    }
                    hover = None;
                }
                if let Some(raw) = update.rejected {
                    for f in &mut list {
                        f.draft_rejected(&raw);
                    }
                }
                if let Some(id) = update.unhide {
                    data.unhide(&id);
                    data_changed(&data, &mut list);
                }
                data.status = update.status;
                needs_login = update.needs_login;
                dirty = true;
            }
        }

        // state the drawing depends on, whatever changed it
        let dim = panel.behavior.focus_active(Instant::now());
        let pinned = panel.behavior.pinned();
        dirty |= dim != data.dim || pinned != data.pinned;
        (data.dim, data.pinned) = (dim, pinned);

        let animating = panel.anim.is_running();
        if animating || dirty {
            gfx.wait_frame();
            let (v, finished) = panel.anim.tick(Instant::now());
            value = v;
            let drawn = gfx.draw(|dc, dw| {
                hits = ui::draw(dc, dw, &fonts, v, &data, hover, &mut list)?;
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
            closing = None;
            if finished {
                // what sits under a resting pointer may have changed
                let now = pointer.and_then(|p| hit_at(&hits, p, value, place.scale)).map(|h| h.0);
                dirty |= now != hover;
                hover = now;
            }
            if finished && !panel.is_open() {
                window::set_region(hwnd, &ui::region_rects(false, place.scale, data.panel_h));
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

#[cfg(test)]
mod tests {
    use super::{split_card_text, MAX_NOTES_CHARS, MAX_TITLE_CHARS};

    #[test]
    fn split_card_title_and_notes() {
        assert_eq!(split_card_text("  Judul  "), Some(("Judul".into(), String::new())));
        assert_eq!(
            split_card_text("Judul\r\n Baris 1 \rBaris 2  "),
            Some(("Judul".into(), "Baris 1 \nBaris 2".into()))
        );
        assert_eq!(split_card_text("   \nCatatan"), None);
        assert_eq!(split_card_text(""), None);

        let long_title = "a".repeat(MAX_TITLE_CHARS + 50);
        let long_notes = "b".repeat(MAX_NOTES_CHARS + 50);
        let (title, notes) = split_card_text(&format!("{long_title}\n{long_notes}")).unwrap();
        assert_eq!(title.chars().count(), MAX_TITLE_CHARS);
        assert_eq!(notes.chars().count(), MAX_NOTES_CHARS);
    }
}
