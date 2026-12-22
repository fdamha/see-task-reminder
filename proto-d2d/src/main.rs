#![windows_subsystem = "windows"]

mod anim;
mod autostart;
mod behavior;
mod data;
mod editor;
mod features;
mod fonts;
mod gfx;
mod icons;
mod menu;
mod paint;
mod parse;
mod settings;
mod snooze;
mod sync;
mod system;
mod theme;
mod tray;
mod ui;
mod window;

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use behavior::{Behavior, ManualFocus, OpenReason};
use data::{Shared, TaskChange};
use see_core::models::CardLayout;
use features::{Action, EditRequest, EditTarget, Feature, Hit, Pick};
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

/// The last action that can still be undone.
struct Pending {
    project_id: String,
    task_id: String,
    kind: Undoable,
}

#[derive(Clone, Copy, PartialEq)]
enum Undoable {
    /// Hidden here, not yet written.
    Delete,
    /// Already written; undo unchecks it.
    Done,
}

/// The undo window is over (or another action came): write what was held back.
fn commit_pending(pending: &mut Option<Pending>, data: &mut Shared, hwnd: HWND, tx: &Sender<Cmd>) {
    window::undo_timer(hwnd, None);
    let Some(p) = pending.take() else { return };
    data.toast = None;
    if p.kind == Undoable::Delete {
        let _ = tx.send(Cmd::Delete { project_id: p.project_id, task_id: p.task_id });
    }
}

/// Keep the card width when new notes or a due date would flip it.
fn lock_size(data: &mut Shared, task_id: &str, notes: Option<&str>, due: Option<Option<&str>>, tx: &Sender<Cmd>) {
    if let Some(layout) = data.layout_to_lock(task_id, notes, due) {
        let tab = data.active.clone();
        data.set_layout(&tab, task_id, Some(layout.clone()));
        let _ = tx.send(Cmd::SetLayout { tab, task_id: task_id.to_owned(), layout: Some(layout) });
    }
}

fn data_changed(data: &Shared, list: &mut [Box<dyn Feature>]) {
    for f in list {
        f.data_changed(data);
    }
}

/// Hand the draft text to quick-add; on submit it asks for a new task.
fn draft(text: &str, submit: bool, data: &Shared, list: &mut [Box<dyn Feature>], tx: &Sender<Cmd>) {
    for f in list.iter_mut().filter(|f| !f.capture()) {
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
        EditTarget::Capture => {
            for f in list.iter_mut().filter(|f| f.capture()) {
                if let Some(Action::Add(task)) = f.draft(&text, commit && enter, data) {
                    let _ = tx.send(Cmd::Create(task));
                }
            }
        }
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
                        lock_size(data, &task_id, notes_patch.as_deref(), None, tx);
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
        // reopened mid-close: the region still fits the panel, leave it
        if !self.anim.is_running() {
            window::set_region(self.hwnd, &ui::region_rects(true, scale, 0.0, panel_h));
        }
        self.anim.toggle(now);
        self.behavior.opened(reason, now);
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

/// Centred on the notch, pushed back inside the work area.
fn panel_top(data: &Shared, h: f32, scale: f32) -> f32 {
    let y = ((data.win_h - h) * 0.5).clamp(data.room.0, (data.room.1 - h).max(data.room.0));
    (y * scale).round() / scale
}

/// Top and bottom of the panel inside the window, in pixels.
/// Short toast with nothing to undo.
fn notice(data: &mut Shared, hwnd: HWND, text: &str) {
    (data.toast, data.toast_ms, data.toast_undo) = (Some(text.into()), 1400, false);
    window::undo_timer(hwnd, Some(1400));
}

fn panel_span(data: &Shared, scale: f32) -> (i32, i32) {
    ((data.panel_y * scale) as i32, ((data.panel_y + data.panel_h) * scale).ceil() as i32)
}

fn set_due(data: &mut Shared, list: &mut [Box<dyn Feature>], project_id: String, task_id: String, due: Option<String>, tx: &Sender<Cmd>) {
    lock_size(data, &task_id, None, Some(due.as_deref()), tx);
    data.set_due(&task_id, due.clone());
    data_changed(data, list);
    let _ = tx.send(Cmd::SetDue { project_id, task_id, due });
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
    let mut settings = settings::load();
    let mut notch_y = see_core::storage::load_notch_y_ratio();
    let mut place = window::placement(settings.zoom as f32 / 100.0, notch_y);
    let hwnd = window::create(&place)?;
    let mut gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let mut value = 0.0;
    let mut data = Shared::new(place.panel_h);
    let mut list = features::all();
    let mut hover: Option<Hit> = None;
    data.settings = settings;
    data.room = place.room;
    data.dark = is_dark(&data.theme_mode);
    // window that had the keyboard before a menu or the settings page
    let mut modal_prev: Option<HWND> = None;
    let fonts = fonts::Fonts::load(&gfx.dw_factory());
    let mut hits: Vec<(Hit, [f32; 4])> = Vec::new();
    let mut pointer: Option<(i32, i32)> = None;
    // open editor and the row it edits
    let mut editing: Option<Editing> = None;
    let mut closing: Option<editor::Editor> = None;
    let mut pending: Option<Pending> = None;
    // feature that owns the pressed-and-dragged pointer
    let mut dragging: Option<usize> = None;
    let mut pressed: Option<(Hit, [f32; 4])> = None;
    // window that had the keyboard before the capture bar
    let mut capture_prev = HWND::default();
    data.animate = system::animations_enabled() && data.settings.effects;
    // last text of the capture editor, to reopen it after a click on the bar
    let mut capture_text = String::new();
    let raw = hwnd.0 as isize;
    let (tx, rx, worker) = sync::start(move || window::post_data(raw));
    let mut needs_login = false;
    let mut dirty = true;
    let mut settle = false;
    let mut hover_since = Instant::now();
    let mut faded: Option<(usize, usize)> = None;
    let mut height = anim::HeightAnim::default();
    height.reset(data.panel_h);
    // the first measured height after opening is taken as is
    let mut fresh_open = true;
    let mut cards_moved = false;
    // button held on the closed notch: (since, cursor y, now moving it)
    let mut grab: Option<(Instant, i32, bool)> = None;
    window::set_region(hwnd, &ui::region_rects(false, place.scale, 0.0, data.win_h));
    window::show(hwnd);
    let mut panel = Panel { hwnd, anim: anim::Anim::new(), behavior: Behavior::new(), prev_focus: None, tx: tx.clone() };
    panel.anim.set_enabled(data.animate);
    // a taken hotkey is not fatal: notch and tray still work
    let _ = system::register_hotkey(hwnd);
    let _ = system::register_capture_hotkey(hwnd);
    system::register_session(hwnd);
    system::watch_foreground();
    let tray = tray::Tray::new(hwnd);
    window::start_focus_poll(hwnd);

    let mut msg = MSG::default();
    loop {
        for event in window::take_events() {
            // pointer positions reach the features relative to the panel's top
            let off = (data.panel_y * place.scale).round() as i32;
            let event = match event {
                window::Event::Press { x, y } => window::Event::Press { x, y: y - off },
                window::Event::Click { x, y } if panel.is_open() => window::Event::Click { x, y: y - off },
                window::Event::RClick { x, y } => window::Event::RClick { x, y: y - off },
                window::Event::Move { x, y } => window::Event::Move { x, y: y - off },
                window::Event::Wheel { notches, y } => window::Event::Wheel { notches, y: y - off },
                other => other,
            };
            let mut close_capture = false;
            // other ways of opening the panel replace the capture bar
            if data.capture
                && matches!(
                    event,
                    window::Event::Toggle
                        | window::Event::Hotkey
                        | window::Event::Open
                        | window::Event::Tray(_)
                        | window::Event::Power(_)
                        | window::Event::Display
                )
            {
                finish_edit(&mut editing, &mut closing, &mut data, &mut list, false, false, hwnd, place.scale, &tx);
                data.capture = false;
                hover = None;
                window::set_region(hwnd, &ui::region_rects(false, place.scale, 0.0, data.win_h));
                dirty = true;
            }
            // the bar has no open animation: it is fully there
            let shown = if data.capture { 1.0 } else { value };
            // anything that moves or re-targets the panel ends the edit first
            if matches!(
                event,
                window::Event::Click { .. }
                    | window::Event::RClick { .. }
                    | window::Event::Toggle
                    | window::Event::Wheel { .. }
                    | window::Event::Key(_)
                    | window::Event::Char(_)
                    | window::Event::Capture
            ) {
                let typed = editing.as_ref().filter(|e| matches!(e.target, EditTarget::Capture)).map(|e| e.editor.text());
                if let Some(t) = typed {
                    capture_text = t;
                }
                dirty |= finish_edit(&mut editing, &mut closing, &mut data, &mut list, true, false, hwnd, place.scale, &tx);
            }
            // what a click or key asked for, carried out after the match
            let mut action: Option<Action> = None;
            match event {
                window::Event::Press { x, y } => {
                    if !panel.is_open() && value <= 0.0 && ui::hit_notch(x, y, place.scale, data.win_h) {
                        grab = window::cursor_ratio().map(|(cy, _)| (Instant::now(), cy, false));
                        panel.behavior.leave_notch();
                    }
                    if panel.is_open() {
                        if let Some((hit, r)) = hit_at(&hits, (x, y), shown, place.scale) {
                            pressed = Some((hit, r));
                            let (px, py) = (x as f32 / place.scale, y as f32 / place.scale);
                            if list[hit.owner].press(hit, px, py, &data) {
                                dragging = Some(hit.owner);
                                dirty = true;
                            }
                        }
                    }
                }
                window::Event::Click { x, y } if data.capture => {
                    if let Some((hit, r)) = hit_at(&hits, (x, y), shown, place.scale) {
                        action = list[hit.owner].click(hit, r, &data);
                    }
                    if action.is_none() {
                        action = list.iter_mut().filter(|f| f.capture()).find_map(|f| f.open_capture(&capture_text, &data));
                    }
                    dirty = true;
                }
                window::Event::Click { x, y } if dragging.is_some() => {
                    if let Some(owner) = dragging.take() {
                        let click = list[owner].clicks_through().then_some(pressed).flatten();
                        action = list[owner].release(x as f32 / place.scale, y as f32 / place.scale, &data);
                        if let Some((hit, r)) = click {
                            action = list[owner].click(hit, r, &data);
                        }
                        if !matches!(action, Some(Action::DropCard { .. })) {
                            data.drop_hover = None;
                        }
                        dirty = true;
                    }
                }
                window::Event::Click { .. } if grab.is_some_and(|g| g.2) => {
                    grab = None;
                    let _ = tx.send(Cmd::SetNotchY(notch_y));
                }
                window::Event::Click { x, y } if !panel.is_open() => {
                    grab = None;
                    if value <= 0.0 && ui::hit_notch(x, y, place.scale, data.win_h) {
                        panel.open(OpenReason::Click, data.win_h, place.scale);
                    }
                }
                window::Event::Click { x, y } => {
                    // a click may change a feature's own state without asking for anything
                    dirty = true;
                    data.tooltip = false;
                    window::tip_timer(hwnd, false);
                    if let Some((hit, r)) = hit_at(&hits, (x, y), value, place.scale) {
                        action = list[hit.owner].click(hit, r, &data);
                    }
                }
                window::Event::Capture => {
                    if data.capture {
                        close_capture = true;
                    } else {
                        panel.close(false);
                        panel.anim.snap_closed();
                        window::watch(hwnd, false);
                        data.capture = true;
                        hover = None;
                        window::set_region(hwnd, &ui::capture_region(place.scale, data.win_h));
                        let prefill = menu::paste(hwnd);
                        capture_prev = system::take_focus(hwnd);
                        action = list.iter_mut().filter(|f| f.capture()).find_map(|f| f.open_capture(&prefill, &data));
                        close_capture = action.is_none();
                        dirty = true;
                    }
                }
                window::Event::RClick { x, y } if panel.is_open() => {
                    if let Some((hit, _)) = hit_at(&hits, (x, y), value, place.scale) {
                        action = list[hit.owner].context(hit, &data);
                    }
                }
                window::Event::RClick { .. } => {}
                window::Event::Key(key) if panel.is_open() && value >= 1.0 => {
                    if let Some(a) = list.iter_mut().rev().find_map(|f| f.key(key, &data)) {
                        action = a;
                        dirty = true;
                    }
                }
                window::Event::Key(_) => {}
                window::Event::Char(c) if panel.is_open() && value >= 1.0 => {
                    dirty = true;
                    if let Some(a) = list.iter_mut().rev().find_map(|f| f.char_input(c, &data)) {
                        action = a;
                    } else if !list.iter().any(|f| f.modal()) {
                        match c {
                            // Ctrl+K arrives as a control character
                            '\u{b}' => action = Some(Action::OpenPalette),
                            '1'..='9' => action = data.tabs.get(c as usize - '1' as usize).map(|t| Action::SelectTab(t.id.clone())),
                            'n' | 'N' => action = list.iter_mut().find_map(|f| f.focus_input(&data)),
                            _ => {}
                        }
                    }
                }
                window::Event::Char(_) => {}
                window::Event::Undo => action = Some(Action::Undo),
                window::Event::TipDue => {
                    window::tip_timer(hwnd, false);
                    data.tooltip = hover.is_some();
                    dirty = true;
                }
                window::Event::DeleteDue => {
                    commit_pending(&mut pending, &mut data, hwnd, &tx);
                    data.toast = None;
                    dirty = true;
                }
                window::Event::EditChanged => {
                    if let Some(e) = editing.as_ref().filter(|e| matches!(e.target, EditTarget::Draft)) {
                        draft(&e.editor.text(), false, &data, &mut list, &tx);
                        dirty = true;
                    }
                    if let Some(e) = editing.as_ref().filter(|e| matches!(e.target, EditTarget::Capture)) {
                        let text = e.editor.text();
                        for f in list.iter_mut().filter(|f| f.capture()) {
                            let _ = f.draft(&text, false, &data);
                        }
                        dirty = true;
                    }
                }
                window::Event::Toggle | window::Event::Hotkey => {
                    panel.toggle(data.win_h, place.scale);
                    dirty = true;
                }
                window::Event::Open => {
                    panel.open(OpenReason::Keyboard, data.win_h, place.scale);
                    dirty = true;
                }
                window::Event::Escape if data.capture => close_capture = true,
                window::Event::Escape if panel.is_open() => {
                    if let Some(a) = list.iter_mut().rev().find_map(|f| f.key(features::Key::Escape, &data)) {
                        action = a;
                        dirty = true;
                    } else if panel.behavior.close_on_escape() {
                        panel.close(true);
                        dirty = true;
                    }
                }
                window::Event::Escape => {}
                // a click on the tray icon is left to the tray handler, or it would reopen at once
                window::Event::Deactivate if data.capture => close_capture = editing.is_none(),
                // a menu or the settings page does not survive the window losing focus
                window::Event::Deactivate if list.iter().any(|f| f.modal()) => {
                    list.iter_mut().for_each(|f| f.dismiss());
                    modal_prev = None;
                    if panel.behavior.close_on_blur(editing.is_some()) && !system::taskbar_under_cursor() {
                        panel.close(false);
                    }
                    dirty = true;
                }
                window::Event::Deactivate
                    if panel.behavior.close_on_blur(editing.is_some() || list.iter().any(|f| f.holds_open())) && !system::taskbar_under_cursor() =>
                {
                    panel.close(false);
                    dirty = true;
                }
                window::Event::Deactivate => {}
                window::Event::Tick if panel.is_open() => {
                    let (inside, down) = window::pointer_state(hwnd, panel_span(&data, place.scale));
                    let down = down && !system::taskbar_under_cursor();
                    let held = editing.is_some() || list.iter().any(|f| f.holds_open());
                    if panel.behavior.tick(Instant::now(), inside, down, held) {
                        finish_edit(&mut editing, &mut closing, &mut data, &mut list, true, false, hwnd, place.scale, &tx);
                        panel.close(inside || !down);
                        dirty = true;
                    }
                }
                window::Event::Tick => {
                    if panel.behavior.peek_due(Instant::now()) {
                        panel.open(OpenReason::Peek, data.win_h, place.scale);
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
                            panel.open(OpenReason::Wake, data.win_h, place.scale);
                            dirty = true;
                        }
                    }
                }
                window::Event::Display => {
                    data.animate = system::animations_enabled() && data.settings.effects;
                    panel.anim.set_enabled(data.animate);
                    finish_edit(&mut editing, &mut closing, &mut data, &mut list, true, false, hwnd, place.scale, &tx);
                    place = window::placement(settings.zoom as f32 / 100.0, notch_y);
                    data.room = place.room;
                    (data.panel_h, data.win_h, data.panel_y) = (place.panel_h, place.panel_h, 0.0);
                    height.reset(place.panel_h);
                    window::place(hwnd, &place);
                    // one composition target per window: drop the old chain first
                    drop(gfx);
                    gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
                    paint::clear_cache();
                    icons::clear_cache();
                    let open = panel.is_open() || panel.anim.is_running();
                    window::set_region(hwnd, &ui::region_rects(open, place.scale, 0.0, data.panel_h));
                    dirty = true;
                }
                window::Event::TaskbarCreated => {
                    if let Some(t) = &tray {
                        t.re_add();
                    }
                }
                window::Event::Tray(tray::TrayClick::Left) => {
                    panel.toggle(data.win_h, place.scale);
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
                            panel.toggle(data.win_h, place.scale);
                            dirty = true;
                        }
                        Some(tray::TrayCmd::Focus1h) => panel.behavior.toggle_manual_focus(true, Instant::now()),
                        Some(tray::TrayCmd::FocusIndefinite) => panel.behavior.toggle_manual_focus(false, Instant::now()),
                        Some(tray::TrayCmd::Sync) => {
                            let _ = tx.send(Cmd::Sync);
                        }
                        Some(tray::TrayCmd::Autostart) => autostart::toggle(hwnd),
                        Some(tray::TrayCmd::Login) => {
                            let _ = tx.send(Cmd::Login);
                        }
                        Some(tray::TrayCmd::Quit) => {
                            // let the worker finish what is queued before the process ends
                            commit_pending(&mut pending, &mut data, hwnd, &tx);
                            drop(panel);
                            drop(tx);
                            let _ = worker.join();
                            return Ok(());
                        }
                        None => {}
                    }
                }
                window::Event::HWheel { notches } => {
                    dirty |= list.iter_mut().rev().find_map(|f| f.wheel(0.0, notches, true)).unwrap_or(false);
                }
                window::Event::Move { x, y } => {
                    if grab.is_some() && !window::left_down() {
                        if grab.take().is_some_and(|g| g.2) {
                            let _ = tx.send(Cmd::SetNotchY(notch_y));
                        }
                    }
                    if let Some(owner) = dragging {
                        dirty |= list[owner].drag(x as f32 / place.scale, y as f32 / place.scale);
                        if list[owner].carrying() {
                            let under = hit_at(&hits, (x, y), value, place.scale).and_then(|(h, _)| list[h.owner].tab_of(h, &data));
                            dirty |= under != data.drop_hover;
                            data.drop_hover = under;
                        }
                    }
                    // held for 400 ms, then dragged: the notch follows the cursor
                    if let Some((since, from, moving)) = grab {
                        if let Some((cy, ratio)) = window::cursor_ratio() {
                            if moving || (since.elapsed() >= Duration::from_millis(400) && (cy - from).abs() > 3) {
                                grab = Some((since, from, true));
                                notch_y = ratio;
                                place = window::placement(settings.zoom as f32 / 100.0, notch_y);
                                data.room = place.room;
                                window::place(hwnd, &place);
                            }
                        }
                    }
                    if grab.is_none() && data.settings.hover_open && !data.capture && !panel.is_open() && value <= 0.0 {
                        panel.behavior.hover_notch(Instant::now());
                        window::watch(hwnd, true);
                    }
                    pointer = Some((x, y));
                    let now = hit_at(&hits, (x, y), if data.capture { 1.0 } else { value }, place.scale).map(|h| h.0);
                    if now != hover {
                        dirty = true;
                        data.tooltip = false;
                        window::tip_timer(hwnd, now.is_some());
                    }
                    hover = now;
                }
                window::Event::Leave => {
                    if !panel.is_open() {
                        panel.behavior.leave_notch();
                        window::watch(hwnd, false);
                    }
                    pointer = None;
                    data.tooltip = false;
                    window::tip_timer(hwnd, false);
                    dirty |= hover.take().is_some();
                }
                window::Event::Wheel { notches, y } => {
                    let y = y as f32 / place.scale;
                    dirty |= list.iter_mut().rev().find_map(|f| f.wheel(y, notches, false)).unwrap_or(false);
                }
                window::Event::Paint => {
                    data.animate = system::animations_enabled() && data.settings.effects;
                    panel.anim.set_enabled(data.animate);
                    data.dark = is_dark(&data.theme_mode);
                    dirty = true;
                }
                // handled below
                window::Event::Data => {}
                window::Event::EditDone { commit, enter } => {
                    dirty |= finish_edit(&mut editing, &mut closing, &mut data, &mut list, commit, enter, hwnd, place.scale, &tx);
                    // Enter and Esc end the capture; a blur only when the pointer left the bar
                    close_capture = data.capture && (enter || !commit || !window::pointer_state(hwnd, panel_span(&data, place.scale)).0);
                }
            }

            let mut snooze_choice: Option<(String, String, snooze::Choice)> = None;
            let mut restore_fg: Option<HWND> = None;
            // where a menu opens: the last pointer position, in DIPs
            let at = pointer.map_or((0.0, 0.0), |(x, y)| (x as f32 / place.scale, y as f32 / place.scale));
            let action = match action {
                Some(Action::Menu(req)) => {
                    let mut req = Some(req);
                    for f in &mut list {
                        // only the menu overlay implements this
                        if let Some(r) = req.take_if(|_| f.modal_host()) {
                            f.open_menu(r, at.0, at.1);
                        }
                    }
                    dirty = true;
                    None
                }
                Some(Action::Snoozed { project_id, task_id, choice }) => {
                    snooze_choice = Some((project_id, task_id, choice));
                    None
                }
                Some(Action::Picked(req, pick)) => {
                    let req = *req;
                    match pick {
                        Pick::ToggleDone => Some(Action::SetDone {
                            project_id: req.project_id,
                            task_id: req.task_id,
                            done: !req.done,
                        }),
                        // the editor gives the keyboard back to whoever had it before the menu
                        Pick::Edit => {
                            restore_fg = modal_prev.take();
                            Some(Action::Edit(req.edit))
                        }
                        Pick::AddSubtask => {
                            if req.add_subtask.is_some() {
                                restore_fg = modal_prev.take();
                            }
                            req.add_subtask.map(Action::Edit)
                        }
                        Pick::Snooze(choice) => {
                            snooze_choice = Some((req.project_id, req.task_id, choice));
                            None
                        }
                        Pick::Copy => {
                            menu::copy(hwnd, &req.copy);
                            if pending.is_none() {
                                notice(&mut data, hwnd, "Tersalin");
                            }
                            None
                        }
                        Pick::Delete => Some(Action::Delete { project_id: req.project_id, task_id: req.task_id }),
                        Pick::Size(size) => Some(Action::SetLayout {
                            tab: data.active.clone(),
                            task_id: req.task_id,
                            layout: size.map(|(col_span, row_span)| CardLayout { col_span, row_span }),
                        }),
                        Pick::Arrange => {
                            for f in &mut list {
                                f.start_arrange();
                            }
                            dirty = true;
                            None
                        }
                    }
                }
                other => other,
            };

            match action {
                None
                | Some(Action::Menu(_) | Action::Picked(..) | Action::Snoozed { .. }) => {}
                Some(Action::SetStarred(ids)) => {
                    data.set_starred(&ids);
                    data_changed(&data, &mut list);
                    let _ = tx.send(Cmd::SetStarred(ids));
                    dirty = true;
                }
                Some(Action::ClearCompleted) => {
                    let _ = tx.send(Cmd::ClearCompleted);
                }
                Some(Action::RetryFailed) => {
                    let _ = tx.send(Cmd::RetryFailed);
                }
                Some(Action::DiscardFailed) => {
                    let _ = tx.send(Cmd::DiscardFailed);
                }
                Some(Action::Login) => {
                    let _ = tx.send(Cmd::Login);
                }
                Some(Action::ShowTask(id)) => {
                    // finished tasks only show under "Selesai"
                    let project = data.cache.tasks.iter().find(|t| t.id == id).map(|t| if t.completed { "completed".into() } else { t.project_id.clone() });
                    if let Some(project) = project {
                        if (data.active != "all" || project == "completed") && data.select_tab(&project) {
                            for f in &mut list {
                                f.tab_changed(&data);
                            }
                        }
                        for f in &mut list {
                            f.show_task(&id, &data);
                        }
                        dirty = true;
                    }
                }
                Some(Action::OpenUrl(url)) => sync::open_url(&url),
                Some(Action::DropCard { project_id, task_id }) => {
                    let to = data.drop_hover.take().filter(|to| *to != project_id && data.cache.projects.iter().any(|p| &p.id == to));
                    if let Some(to) = to {
                        let _ = tx.send(Cmd::Move { project_id, task_id, to_project: to });
                        hover = None;
                    }
                    dirty = true;
                }
                Some(Action::CreateProject(title)) => {
                    let _ = tx.send(Cmd::CreateProject(title));
                }
                Some(Action::DeleteProject(id)) => {
                    let _ = tx.send(Cmd::DeleteProject(id));
                }
                Some(Action::SetProjectColor { project_id, color }) => {
                    data.set_color(&project_id, &color);
                    data_changed(&data, &mut list);
                    let _ = tx.send(Cmd::SetProjectColor { project_id, color });
                    dirty = true;
                }
                Some(Action::SetDue { project_id, task_id, due }) => {
                    set_due(&mut data, &mut list, project_id, task_id, due, &tx);
                    hover = None;
                    dirty = true;
                }
                Some(Action::PickDate { project_id, task_id, current }) => {
                    for f in &mut list {
                        f.open_date(project_id.clone(), task_id.clone(), current.clone(), at.0, at.1);
                    }
                    dirty = true;
                }
                Some(Action::ArrangeLayout) => {
                    for f in &mut list {
                        f.start_arrange();
                    }
                    dirty = true;
                }
                Some(Action::Focus(pick)) => {
                    panel.behavior.set_focus(pick, Instant::now());
                    dirty = true;
                }
                Some(Action::OpenDataDir) => {
                    if let Ok(dir) = see_core::storage::app_data_dir() {
                        sync::open_folder(&dir);
                    }
                }
                // the native app has no updater of its own: the download page is the honest answer
                Some(Action::CheckUpdate) => sync::open_url("https://github.com/fdamha/see-task-reminder/releases/latest"),
                Some(Action::OpenPalette) => {
                    for f in &mut list {
                        f.open_palette();
                    }
                    dirty = true;
                }
                Some(Action::CategoryMenu(project)) => {
                    for f in &mut list {
                        f.open_category(project.clone(), at.0, at.1);
                    }
                    dirty = true;
                }
                Some(Action::OpenSettings) => {
                    for f in &mut list {
                        f.open_settings();
                    }
                    dirty = true;
                }
                Some(Action::SetTheme(mode)) => {
                    data.theme_mode = mode.clone();
                    data.dark = is_dark(&mode);
                    dirty = true;
                    let _ = tx.send(Cmd::SetTheme(mode));
                }
                Some(Action::SetSettings(new)) => {
                    data.settings = new;
                    settings::save(new);
                    if new.zoom != settings.zoom {
                        // same path as a DPI change: new geometry and graphics chain
                        window::push_event(hwnd, window::Event::Display);
                    }
                    settings = new;
                    data.animate = system::animations_enabled() && new.effects;
                    panel.anim.set_enabled(data.animate);
                    dirty = true;
                }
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
                    let _ = tx.send(Cmd::SetDone { project_id: project_id.clone(), task_id: task_id.clone(), done });
                    commit_pending(&mut pending, &mut data, hwnd, &tx);
                    if done {
                        let title = data.cache.tasks.iter().find(|t| t.id == task_id).map(|t| t.title.clone()).unwrap_or_default();
                        data.toast = Some(format!("Selesai: {title}"));
                        pending = Some(Pending { project_id, task_id, kind: Undoable::Done });
                        data.toast_ms = window::UNDO_DONE_MS;
                        data.toast_undo = true;
                        window::undo_timer(hwnd, Some(window::UNDO_DONE_MS));
                    }
                }
                Some(Action::SetLayout { tab, task_id, layout }) => {
                    data.set_layout(&tab, &task_id, layout.clone());
                    data_changed(&data, &mut list);
                    let _ = tx.send(Cmd::SetLayout { tab, task_id, layout });
                    dirty = true;
                }
                Some(Action::SetOrder(order)) => {
                    let order = data.set_order(&order);
                    data_changed(&data, &mut list);
                    let _ = tx.send(Cmd::SetOrder(order));
                    dirty = true;
                }
                Some(Action::Edit(EditRequest { target, text, rect, color, display, size })) => {
                    let to_px = |v: f32| (v * place.scale).round() as i32;
                    let rect = RECT {
                        left: place.x + to_px(rect[0]),
                        top: place.y + to_px(rect[1] + data.panel_y),
                        right: place.x + to_px(rect[2]),
                        bottom: place.y + to_px(rect[3] + data.panel_y),
                    };
                    let mode = match target {
                        // Draft mode reports every change, so the bar's pills follow the typing
                        EditTarget::Draft | EditTarget::Capture => editor::Mode::Draft,
                        EditTarget::Card { .. } => editor::Mode::Multi,
                        EditTarget::Title { .. } | EditTarget::NewSubtask { .. } => editor::Mode::Single,
                    };
                    let is_subtask = matches!(target, EditTarget::NewSubtask { .. });
                    let initial = if is_subtask { "" } else { &text };
                    let mut editor = editor::Editor::open(hwnd, rect, place.scale, initial, (color, theme::DARK.on_card), display, size, mode)?;
                    if data.capture {
                        restore_fg = Some(capture_prev);
                    }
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
                    commit_pending(&mut pending, &mut data, hwnd, &tx);
                    let title = data.cache.tasks.iter().find(|t| t.id == task_id).map(|t| t.title.clone()).unwrap_or_default();
                    data.hide(&task_id);
                    data.toast = Some(format!("Dihapus: {title}"));
                    pending = Some(Pending { project_id, task_id, kind: Undoable::Delete });
                    data.toast_ms = window::UNDO_DELETE_MS;
                    data.toast_undo = true;
                    window::undo_timer(hwnd, Some(window::UNDO_DELETE_MS));
                    data_changed(&data, &mut list);
                    hover = None;
                    dirty = true;
                }
                Some(Action::Undo) => {
                    if let Some(p) = pending.take() {
                        window::undo_timer(hwnd, None);
                        data.toast = None;
                        match p.kind {
                            Undoable::Delete => {
                                data.unhide(&p.task_id);
                                data_changed(&data, &mut list);
                            }
                            Undoable::Done => {
                                apply(&mut data, &mut list, TaskChange { task_id: p.task_id.clone(), done: Some(false), title: None });
                                let _ = tx.send(Cmd::SetDone { project_id: p.project_id, task_id: p.task_id, done: false });
                            }
                        }
                        hover = None;
                        dirty = true;
                    }
                }
            }

            if let Some((project_id, task_id, choice)) = snooze_choice {
                let due = snooze::due_date(choice, &today());
                set_due(&mut data, &mut list, project_id, task_id, due, &tx);
                hover = None;
                dirty = true;
            }

            let modal = list.iter().any(|f| f.modal());
            if modal && modal_prev.is_none() {
                modal_prev = Some(system::take_focus(hwnd));
            } else if !modal {
                if let Some(prev) = modal_prev.take() {
                    system::restore_focus(hwnd, prev);
                }
            }

            if close_capture && data.capture {
                finish_edit(&mut editing, &mut closing, &mut data, &mut list, false, false, hwnd, place.scale, &tx);
                data.capture = false;
                capture_text.clear();
                hover = None;
                window::set_region(hwnd, &ui::region_rects(false, place.scale, 0.0, data.win_h));
                system::restore_focus(hwnd, capture_prev);
                dirty = true;
            }
        }

        // Data updates wait while editing, except during NewSubtask so added subtasks appear live.
        if editing.as_ref().is_none_or(|e| matches!(e.target, EditTarget::NewSubtask { .. })) {
            for update in rx.try_iter() {
                if let Some(cache) = update.cache {
                    data.theme_mode = cache.theme_mode.clone();
                    data.dark = is_dark(&data.theme_mode);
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
                data.needs_login = update.needs_login;
                needs_login = update.needs_login;
                dirty = true;
            }
        }

        if !panel.is_open() && list.iter().any(|f| f.modal()) {
            list.iter_mut().for_each(|f| f.dismiss());
            modal_prev = None;
            dirty = true;
        }

        // state the drawing depends on, whatever changed it
        let edited = editing.as_ref().and_then(|e| match &e.target {
            EditTarget::Title { task_id, .. } | EditTarget::Card { task_id, .. } => Some(task_id.clone()),
            EditTarget::NewSubtask { parent_id, .. } => Some(parent_id.clone()),
            _ => None,
        });
        if edited != data.editing_task {
            data.editing_task = edited;
            dirty = true;
        }
        let dim = panel.behavior.focus_active(Instant::now());
        let pinned = panel.behavior.pinned();
        dirty |= dim != data.dim || pinned != data.pinned;
        (data.dim, data.pinned) = (dim, pinned);

        // hover highlights fade in over 100 ms
        // per owner and item, so moving between the parts of one card does not restart it
        let item = hover.map(|h| (h.owner, h.a));
        if item != faded {
            faded = item;
            hover_since = Instant::now();
        }
        let hover_t = if data.animate && hover.is_some() { (hover_since.elapsed().as_secs_f32() / 0.1).min(1.0) } else { 1.0 };
        let fading = hover_t < 1.0 || data.hover_t < 1.0;
        data.hover_t = hover_t;

        // closed (or the capture bar): the panel is the whole window again
        if data.capture || (!panel.is_open() && !panel.anim.is_running()) {
            if !fresh_open {
                fresh_open = true;
                height.reset(data.win_h);
                (data.panel_h, data.panel_y) = (data.win_h, 0.0);
                if !data.capture {
                    window::set_region(hwnd, &ui::region_rects(false, place.scale, 0.0, data.win_h));
                }
                dirty = true;
            }
        } else if fresh_open && panel.is_open() {
            list.iter_mut().for_each(|f| f.panel_opened());
        }
        // glide the height; the centred panel grows both ways
        if height.running() {
            data.panel_h = height.tick(Instant::now());
            data.panel_y = panel_top(&data, data.panel_h, place.scale);
            if !height.running() {
                window::set_region(hwnd, &ui::region_rects(true, place.scale, data.panel_y, data.panel_h));
            }
            dirty = true;
        }

        // one more frame after a card animation ends, so it lands on the final spot
        let cards_moving = panel.is_open() && list.iter().any(|f| f.animating());
        let animating = panel.anim.is_running() || cards_moving || settle || fading || height.running();
        settle = cards_moving;
        if animating || dirty {
            gfx.wait_frame();
            let (v, finished) = panel.anim.tick(Instant::now());
            value = v;
            let drawn = gfx.draw(|dc, dw| {
                hits = ui::draw(dc, dw, &fonts, v, place.scale, &data, hover, &mut list)?;
                Ok(())
            });
            if drawn.is_err() {
                // device lost: rebuild the whole chain and redraw
                drop(gfx);
                gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
                paint::clear_cache();
                icons::clear_cache();
                dirty = true;
                continue;
            }
            dirty = false;
            closing = None;
            // the height the content wants; frozen while a text box or a drag is pinned to it
            if panel.is_open() && !data.capture && editing.is_none() && dragging.is_none() {
                if let Some(want) = list.iter().rev().find_map(|f| f.desired_height()) {
                    // room left above and below for the curves that join the edge
                    let tallest = data.win_h - 2.0 * ui::NOTCH_FILLET;
                    let min = list.iter().map(|f| f.min_height()).fold(ui::MIN_H, f32::max).min(tallest);
                    let want = want.ceil().clamp(min, tallest);
                    if (want - height.target()).abs() >= 4.0 {
                        let now = Instant::now();
                        let instant = fresh_open || !data.animate;
                        height.set(want, now, instant);
                        if instant {
                            data.panel_h = want;
                            data.panel_y = panel_top(&data, want, place.scale);
                            window::set_region(hwnd, &ui::region_rects(true, place.scale, data.panel_y, want));
                        } else {
                            // clip to the taller of both ends until the glide is done
                            let tall = want.max(data.panel_h);
                            window::set_region(hwnd, &ui::region_rects(true, place.scale, panel_top(&data, tall, place.scale), tall));
                        }
                        dirty = true;
                    }
                    fresh_open = false;
                }
            }
            // content that was scrolling has stopped: something else may be under the pointer
            let stopped = cards_moved && !cards_moving;
            cards_moved = cards_moving;
            if finished || stopped {
                // what sits under a resting pointer may have changed
                let now = pointer.and_then(|p| hit_at(&hits, p, value, place.scale)).map(|h| h.0);
                dirty |= now != hover;
                hover = now;
            }
            if finished && !panel.is_open() {
                window::set_region(hwnd, &ui::region_rects(false, place.scale, 0.0, data.win_h));
            }
            if !panel.is_open() && !panel.anim.is_running() && !data.capture {
                paint::clear_cache();
                icons::clear_cache();
                gfx.trim();
            }
        }

        // SAFETY: msg is a valid MSG owned by this thread.
        unsafe {
            if panel.anim.is_running() || height.running() || dirty || settle || data.hover_t < 1.0 {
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
