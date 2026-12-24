#![windows_subsystem = "windows"]

mod anim;
mod app;
mod autostart;
mod behavior;
mod data;
mod editor;
mod features;
mod filemem;
mod fonts;
mod gate;
mod gfx;
mod icons;
mod menu;
mod paint;
mod parse;
mod peek;
mod recent;
mod reminder;
mod settings;
mod sketchup;
mod sound;
mod snooze;
mod sync;
mod system;
mod theme;
mod tray;
mod ui;
mod update;
mod window;

use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use app::App;
use features::FileAnswer;
use filemem::Glow;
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
    /// lowest screen y the box may reach: the panel's bottom
    floor: i32,
}

struct Editing {
    editor: editor::Editor,
    target: EditTarget,
    old: String,
    next_box: Option<SubtaskEditor>,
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

#[derive(PartialEq)]
enum Undoable {
    /// Hidden here, not yet written.
    Delete,
    /// Already written; undo unchecks it.
    Done,
    /// The text before the edit; `None` = that field did not change.
    Edit { title: Option<String>, notes: Option<String> },
    /// The starred list before the change.
    Star(Vec<String>),
}

/// The undo window is over (or another action came): write what was held back.
fn commit_pending(pending: &mut Option<Pending>, data: &mut Shared, hwnd: HWND, tx: &Sender<Cmd>) {
    // no pending action: the running timer belongs to a notice, leave it
    let Some(p) = pending.take() else { return };
    window::undo_timer(hwnd, None);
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
fn draft(text: &str, submit: bool, data: &mut Shared, list: &mut [Box<dyn Feature>], tx: &Sender<Cmd>) -> bool {
    let mut sent = false;
    for i in 0..list.len() {
        if list[i].capture() {
            continue;
        }
        if let Some(Action::Add(task)) = list[i].draft(text, submit, data) {
            data.add_pending(&task);
            data_changed(data, list);
            let _ = tx.send(Cmd::Create(task));
            sent = true;
        }
    }
    sent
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
    undo: &mut Option<Pending>,
    commit: bool,
    enter: bool,
    hwnd: HWND,
    scale: f32,
    tx: &Sender<Cmd>,
) -> bool {
    let Some(e) = editing.take() else { return false };
    let text = e.editor.text();
    let prev_fg = e.editor.prev_fg();
    e.editor.retire();
    *closing = Some(e.editor);
    data.drafting = false;
    data.draft_extra = 0.0;
    match e.target {
        // the draft is kept whatever closed the editor; only Enter sends it
        EditTarget::Draft => {
            // a sent task leaves an empty box open for the next one; closing it would hand
            // focus back to the other app, which closes the panel
            if draft(&text, enter, data, list, tx) {
                if let Some(next) = e.next_box {
                    if let Ok(mut editor) = editor::Editor::open(hwnd, next.rect, scale, "", (next.color, theme::DARK.on_card), next.display, next.size, editor::Mode::Draft) {
                        editor.set_prev_fg(prev_fg);
                        *editing = Some(Editing { editor, target: EditTarget::Draft, old: String::new(), next_box: Some(next) });
                        data.drafting = true;
                    }
                }
            }
        }
        EditTarget::Capture => {
            let sent = list.iter_mut().filter(|f| f.capture()).find_map(|f| match f.draft(&text, commit && enter, data) {
                Some(Action::Add(task)) => Some(task),
                _ => None,
            });
            if let Some(task) = sent {
                data.add_pending(&task);
                data_changed(data, list);
                let _ = tx.send(Cmd::Create(task));
            }
        }
        EditTarget::Title { project_id, task_id } => {
            // pasted line breaks: a task title is one line
            let text = text.replace(['\r', '\n'], " ");
            let title = text.trim();
            if commit && !title.is_empty() && title != e.old {
                apply(data, list, TaskChange { task_id: task_id.clone(), done: None, title: Some(title.to_owned()) });
                *undo = Some(Pending { project_id: project_id.clone(), task_id: task_id.clone(), kind: Undoable::Edit { title: Some(e.old), notes: None } });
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
                        let kind = Undoable::Edit { title: title_patch.as_ref().map(|_| old_title), notes: notes_patch.as_ref().map(|_| old_notes) };
                        *undo = Some(Pending { project_id: project_id.clone(), task_id: task_id.clone(), kind });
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
            // saved however the box closed (Esc aside); only Enter opens the next one
            if commit && !title.is_empty() {
                let _ = tx.send(Cmd::AddSubtask {
                    project_id: project_id.clone(),
                    parent_id: parent_id.clone(),
                    title: title.to_owned(),
                });
                if let Some(mut next) = e.next_box.filter(|_| enter) {
                    let step = ((SUBTASK_ROW_STEP * scale).round() as i32).min((next.floor - next.rect.bottom).max(0));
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
                            next_box: Some(next),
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
    needs_login: bool,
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

    /// Take the keyboard for an open panel, remembering whom to give it back to.
    fn focus(&mut self) {
        if !system::in_front(self.hwnd) {
            self.prev_focus = Some(system::take_focus(self.hwnd));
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
    // the curves that join the screen edge need a fillet above and below
    let lo = ui::NOTCH_FILLET;
    let y = (data.notch_y + (ui::NOTCH_H - h) * 0.5).min(data.win_h - lo - h).max(lo);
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
    // a time means nothing without a date
    if due.is_none() && data.cache.task_times.contains_key(&task_id) {
        // only on screen for now: the worker drops the stored time once the date is saved
        data.set_time(&task_id, None);
    }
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
    // called by the installer and uninstaller: registry work only, no window
    match std::env::args().nth(1).as_deref() {
        Some("--migrate-autostart") => {
            autostart::migrate();
            return Ok(());
        }
        Some("--remove-autostart") => {
            autostart::remove();
            return Ok(());
        }
        _ => {}
    }
    // a second launch only opens the running one
    let Some(_instance) = system::single_instance() else {
        system::signal_existing(window::CLASS, window::WM_OPEN);
        return Ok(());
    };
    let settings = settings::load();
    let notch_y = see_core::storage::load_notch_y_ratio();
    let place = window::placement(settings.zoom as f32 / 100.0, notch_y);
    let hwnd = window::create(&place)?;
    let gfx = gfx::Gfx::new(hwnd, place.w, place.h, place.scale)?;
    let value = 0.0;
    let mut data = Shared::new(place.panel_h);
    let list = features::all();
    data.settings = settings;
    data.notch_y = place.notch_y;
    data.dark = is_dark(&data.theme_mode);
    let fonts = fonts::Fonts::load(&gfx.dw_factory());
    data.animate = system::animations_enabled() && data.settings.effects;
    let raw = hwnd.0 as isize;
    let (tx, rx, worker) = sync::start(move || window::post_data(raw));
    let mut height = anim::HeightAnim::default();
    height.reset(data.panel_h);
    window::set_region(hwnd, &ui::region_rects(false, place.scale, data.notch_y, 0.0));
    window::show(hwnd);
    let mut panel = Panel { hwnd, anim: anim::Anim::new(), behavior: Behavior::new(), prev_focus: None, tx: tx.clone(), needs_login: false };
    panel.anim.set_enabled(data.animate);
    // a taken hotkey is not fatal: notch and tray still work
    let _ = system::register_hotkey(hwnd);
    let _ = system::register_capture_hotkey(hwnd);
    system::register_session(hwnd);
    system::watch_foreground();
    let tray = tray::Tray::new(hwnd);
    window::start_focus_poll(hwnd);
    update::watch(raw);

    let mut app = App {
        tray,
        panel,
        rx,
        tx,
        grab: None,
        cards_moved: false,
        fresh_open: true,
        height,
        faded: None,
        hover_since: Instant::now(),
        settle: false,
        peek: Default::default(),
        peek_wide: false,
        dirty: true,
        capture_text: String::new(),
        capture_prev: HWND::default(),
        pressed: None,
        dragging: None,
        held: Vec::new(),
        pending: None,
        closing: None,
        editing: None,
        pointer: None,
        hits: Vec::new(),
        fonts,
        modal_prev: None,
        hover: None,
        list,
        data,
        value,
        gfx: Some(gfx),
        hwnd,
        place,
        notch_y,
        settings,
        reminder: reminder::Reminder::load(),
        files: filemem::Memory::load(),
        breathing: false,
        lit: Default::default(),
        breath_from: std::time::Instant::now(),
        loaded: false,
        gate: gate::Gate::starting(std::time::Instant::now()),
    };

    let mut msg = MSG::default();
    loop {
        for event in window::take_events() {
            if app.on_event(event)? {
                let App { panel, tx, .. } = app;
                drop(panel);
                drop(tx);
                let _ = worker.join();
                return Ok(());
            }
        }

        let fading = app.update();
        if !app.frame(fading)? {
            continue;
        }

        // SAFETY: msg is a valid MSG owned by this thread.
        unsafe {
            if app.panel.anim.is_running() || app.height.running() || app.dirty || app.settle || app.peek.moving() || app.data.hover_t < 1.0 {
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
    fn clearing_a_date_leaves_the_time_to_the_worker() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut data = crate::data::Shared::new(700.0);
        data.cache.task_times.insert("t1".into(), "09:00".into());
        super::set_due(&mut data, &mut [], "p".into(), "t1".into(), None, &tx);
        assert!(!data.cache.task_times.contains_key("t1"));
        assert!(rx.try_iter().all(|c| !matches!(c, crate::sync::Cmd::SetTime { .. })));
    }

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
