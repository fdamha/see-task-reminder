//! The message loop's state and the steps of one iteration.

use super::*;

/// Fields are declared in the order they must drop (editors, then list and data, then graphics).
pub(crate) struct App {
    pub tray: Option<tray::Tray>,
    pub panel: Panel,
    pub rx: Receiver<sync::Update>,
    pub tx: Sender<Cmd>,
    /// button held on the closed notch: (since, cursor y, now moving it)
    pub grab: Option<(Instant, i32, bool)>,
    pub cards_moved: bool,
    /// the first measured height after opening is taken as is
    pub fresh_open: bool,
    pub height: anim::HeightAnim,
    pub faded: Option<(usize, usize)>,
    pub hover_since: Instant,
    pub settle: bool,
    /// The reminder card over the closed notch.
    pub peek: peek::Peek,
    /// The window region is as wide as the card.
    pub peek_wide: bool,
    pub dirty: bool,
    /// last text of the capture editor, to reopen it after a click on the bar
    pub capture_text: String,
    /// window that had the keyboard before the capture bar
    pub capture_prev: HWND,
    pub pressed: Option<(Hit, [f32; 4])>,
    /// feature that owns the pressed-and-dragged pointer
    pub dragging: Option<usize>,
    /// sync updates waiting for the card editor to close
    pub held: Vec<sync::Update>,
    pub pending: Option<Pending>,
    pub closing: Option<editor::Editor>,
    /// open editor and the row it edits
    pub editing: Option<Editing>,
    pub pointer: Option<(i32, i32)>,
    pub hits: Vec<(Hit, [f32; 4])>,
    pub fonts: fonts::Fonts,
    /// window that had the keyboard before a menu or the settings page
    pub modal_prev: Option<HWND>,
    pub hover: Option<Hit>,
    pub list: Vec<Box<dyn Feature>>,
    pub data: Shared,
    pub value: f32,
    /// `None` only while the chain is being rebuilt
    pub gfx: Option<gfx::Gfx>,
    pub hwnd: HWND,
    pub place: window::Placement,
    pub notch_y: f64,
    pub settings: settings::Settings,
    pub reminder: reminder::Reminder,
    pub files: filemem::Memory,
    pub breathing: bool,
    /// Notes whose lighting has already rung.
    pub lit: sound::Lit,
    pub breath_from: Instant,
    /// The cache has arrived: before that, reminders would pass over an empty list.
    pub loaded: bool,
    /// Whether reminders may sound right now.
    pub gate: gate::Gate,
}

impl App {
    fn finish_edit(&mut self, commit: bool, enter: bool) -> bool {
        let mut undo = None;
        let redraw = finish_edit(&mut self.editing, &mut self.closing, &mut self.data, &mut self.list, &mut undo, commit, enter, self.hwnd, self.place.scale, &self.tx);
        if let Some(p) = undo {
            self.offer_undo(p, "Teks diubah".into(), window::UNDO_DELETE_MS);
        }
        redraw
    }

    /// Show the undo toast; whatever could still be undone before is now final.
    fn offer_undo(&mut self, pending: Pending, text: String, ms: u32) {
        self.commit_pending();
        self.data.toast = Some(text);
        self.pending = Some(pending);
        self.data.toast_ms = ms;
        self.data.toast_undo = true;
        window::undo_timer(self.hwnd, Some(ms));
        self.dirty = true;
    }

    fn commit_pending(&mut self) {
        commit_pending(&mut self.pending, &mut self.data, self.hwnd, &self.tx);
    }

    /// Something for the card: a deadline, or notes on the file in front.
    fn has_card(&self) -> bool {
        // notes that were answered stop taking the notch over: only the panel lists them
        !self.data.reminder.is_empty() || self.data.noted().is_some_and(|f| f.glow != Glow::Off)
    }

    /// The closed card changed under the pointer: a press on the old one is not a click on the new.
    fn drop_press(&mut self) {
        if !self.panel.is_open() {
            self.pressed = None;
        }
    }

    /// The last app window and its title, while somebody can be looking at it.
    fn front_window(&self) -> Option<(isize, String)> {
        (self.loaded && self.gate.here()).then(system::last_app_title).flatten()
    }

    /// Where the file in front lives. Reads the disk, so only the two second timer asks.
    fn find_folder(&mut self) {
        if let Some((win, title)) = self.front_window() {
            self.files.resolve(win, &title, recent::find);
        }
        self.watch_windows();
    }

    /// Every open window and the Recent list: what is still open, what was closed, what was just opened.
    fn watch_windows(&mut self) {
        // nothing linked to a file: nothing to look for
        if !self.loaded || !self.gate.here() || self.data.cache.task_files.is_empty() {
            self.data.open.clear();
            return;
        }
        let now = chrono::Local::now().naive_local();
        let opened = recent::opened(self.files.recent_mark());
        self.files.opened(&self.data.cache, &opened, now);
        let open = self.files.sweep(&self.data.cache, &system::open_windows(), now, self.data.settings.relight);
        if open != self.data.open {
            self.data.open = open;
            self.dirty = true;
        }
        // focus mode: it waits
        if !self.panel.behavior.focus_active(Instant::now()) {
            if let Some(text) = self.files.take_closed(&self.data.cache, now.date()) {
                self.ring(sound::Sound::Left);
                if let Some(tray) = &self.tray {
                    tray.silent_balloon(&text);
                }
            }
        }
    }

    /// Look at the file in front again and light the notch for it.
    fn poll_file(&mut self) {
        let now = chrono::Local::now().naive_local();
        let front = self.front_window();
        let relight = self.data.settings.relight;
        let here = self.loaded && self.gate.here();
        let front = front.as_ref().map(|(win, t)| (*win, t.as_str()));
        // a hand-picked file needs no window in front, only somebody to see it
        let view = here
            .then(|| self.files.current(&self.data.cache, front, now, relight).or_else(|| self.files.recent_view(&self.data.cache, now, relight)))
            .flatten();
        // a project lights once a day; a light dimmed by focus mode or covered by a deadline has not been seen
        let unseen = !self.data.reminder.is_empty() || self.panel.behavior.focus_active(Instant::now());
        if let Some(v) = view.as_ref().filter(|_| !unseen) {
            self.files.project_seen(&self.data.cache, v, now);
        }
        let app = (here && !self.data.cache.task_apps.is_empty())
            .then(system::last_app_key)
            .flatten()
            .and_then(|key| self.files.app_view(&self.data.cache, &key, now, relight));
        if view != self.data.file || app != self.data.app {
            let had = self.has_card();
            (self.data.file, self.data.app) = (view, app);
            self.drop_press();
            if had != self.has_card() && !self.panel.is_open() && !self.data.capture && self.value <= 0.0 {
                self.set_notch_region();
            }
            self.dirty = true;
        }
        self.glow_step();
    }

    /// Play a notification sound, unless switched off or this is not the moment.
    pub fn ring(&mut self, sound: sound::Sound) {
        let quiet = self.panel.behavior.focus_active(Instant::now()) || system::fullscreen_busy();
        if sound::audible(self.data.settings.sound, self.gate.here(), quiet) {
            sound::play(sound);
        }
    }

    fn work_on(&mut self, file: Option<String>) {
        for f in &mut self.list {
            f.manual_changed(file.is_some());
        }
        self.files.set_manual(file);
        self.hover = None;
        self.poll_file();
        self.dirty = true;
    }

    /// Set the glow's strength now, and keep the timer only while it has to move.
    fn glow_step(&mut self) {
        let dim = self.panel.behavior.focus_active(Instant::now());
        let glow = self.data.noted().map_or(Glow::Off, |f| f.glow);
        let breathing = glow == Glow::Breathe
            && !dim
            && self.data.animate
            && !self.panel.is_open()
            && !self.data.capture
            && system::idle_secs() < filemem::IDLE_PAUSE_SEC;
        let strength = match glow {
            Glow::Off => 0.0,
            _ if dim => 0.0,
            Glow::Breathe if breathing => filemem::breath(self.breath_from.elapsed().as_secs_f32()),
            Glow::Breathe => 0.7,
            Glow::Steady => 0.45,
        };
        if breathing != self.breathing {
            self.breathing = breathing;
            self.breath_from = Instant::now();
            window::breath_timer(self.hwnd, breathing);
        }
        if (strength - self.data.glow).abs() > 0.005 {
            self.data.glow = strength;
            self.dirty = true;
        }
        // the closed notch is breathing for these notes: ring when that starts
        if glow == Glow::Breathe && !dim && self.gate.here() {
            let notes = self.data.file.iter().flat_map(|f| f.notes.iter().map(|n| n.id.as_str()));
            if self.panel.is_open() || self.data.capture {
                // the panel hides the notch: closing it is not a new lighting
                self.lit.keep(notes, Instant::now());
            } else if self.lit.starts(notes, Instant::now()) {
                self.ring(sound::Sound::Note);
            }
        }
    }

    fn answer_file(&mut self, answer: FileAnswer) {
        let Some(view) = self.data.noted().cloned() else { return };
        let now = chrono::Local::now().naive_local();
        match answer {
            FileAnswer::Ack => self.files.acknowledge(&view, now),
            FileAnswer::Later => self.files.later(&view, now),
            FileAnswer::Until(at) => self.files.until(&view, now, at),
        }
        self.hover = None;
        self.poll_file();
        self.dirty = true;
    }

    /// The notch is showing a reminder or a file's notes: hover and click grow the card instead of the panel.
    fn card_ready(&self) -> bool {
        self.has_card() && !self.panel.is_open() && !self.data.capture && self.value <= 0.0
    }

    /// Window pixels on the tab, or on the card as far as it has grown.
    fn over_card(&self, (x, y): (i32, i32)) -> bool {
        let s = self.place.scale;
        ui::on_card(x as f32 / s, y as f32 / s, self.data.notch_y, self.data.card)
    }

    /// The window region while the panel is closed.
    fn set_notch_region(&self) {
        let rects = if !self.has_card() {
            ui::region_rects(false, self.place.scale, self.data.notch_y, 0.0)
        } else {
            ui::card_region(self.place.scale, self.data.notch_y, self.peek.wide())
        };
        window::set_region(self.hwnd, &rects);
    }

    /// Over the bare glow the window lets clicks through; the watch timer notices the pointer leaving it.
    fn sync_through(&mut self) {
        let s = self.place.scale;
        let through = self.card_ready()
            && self.grab.is_none()
            && self.dragging.is_none()
            && self.pressed.is_none()
            && window::cursor_client(self.hwnd).is_some_and(|(x, y)| {
                ui::glow_only(x as f32 / s, y as f32 / s, self.data.notch_y, self.data.card, self.peek.wide())
            });
        if window::click_through(self.hwnd, through) {
            if through {
                window::watch(self.hwnd, true);
            } else if !self.card_ready() && !self.panel.is_open() {
                window::watch(self.hwnd, false);
            }
        }
    }

    fn rebuild_gfx(&mut self) -> Result<()> {
        // one composition target per window: drop the old chain first
        self.gfx = None;
        self.gfx = Some(gfx::Gfx::new(self.hwnd, self.place.w, self.place.h, self.place.scale)?);
        paint::clear_cache();
        icons::clear_cache();
        Ok(())
    }

    /// One window event, start to finish. `Ok(true)` = quit was chosen.
    pub fn on_event(&mut self, event: window::Event) -> Result<bool> {
        // pointer positions reach the features relative to the panel's top
        let off = (self.data.panel_y * self.place.scale).round() as i32;
        let event = match event {
            window::Event::Press { x, y } if self.panel.is_open() => window::Event::Press { x, y: y - off },
            window::Event::Click { x, y } if self.panel.is_open() => window::Event::Click { x, y: y - off },
            window::Event::RClick { x, y } => window::Event::RClick { x, y: y - off },
            window::Event::Move { x, y } => window::Event::Move { x, y: y - off },
            window::Event::Wheel { notches, y } => window::Event::Wheel { notches, y: y - off },
            other => other,
        };
        let mut close_capture = false;
        // other ways of opening the panel replace the capture bar
        if self.data.capture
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
            self.finish_edit(false, false);
            self.data.capture = false;
            self.hover = None;
            self.set_notch_region();
            self.dirty = true;
        }
        // the bar has no open animation: it is fully there
        let shown = if self.data.capture { 1.0 } else { self.value };
        // a pick from the category list belongs to the box being typed in
        let picking = matches!(event, window::Event::Click { x, y }
            if self.data.drafting && hit_at(&self.hits, (x, y), shown, self.place.scale).is_some_and(|(h, _)| self.list[h.owner].keeps_editor(h)));
        let drafting = self.data.drafting;
        // anything that moves or re-targets the panel ends the edit first
        // the wheel only scrolls: it leaves the quick-add box alone
        let scrolling = drafting && matches!(event, window::Event::Wheel { .. });
        if !picking && !scrolling && matches!(
            event,
            window::Event::Click { .. }
                | window::Event::RClick { .. }
                | window::Event::Toggle
                | window::Event::Hotkey
                | window::Event::Tray(_)
                | window::Event::Wheel { .. }
                | window::Event::Key(_)
                | window::Event::Char(_)
                | window::Event::Capture
        ) {
            let typed = self.editing.as_ref().filter(|e| matches!(e.target, EditTarget::Capture)).map(|e| e.editor.text());
            if let Some(t) = typed {
                self.capture_text = t;
            }
            self.dirty |= self.finish_edit(true, false);
        }
        // closing the panel: the box must not hand the keyboard back to the panel itself
        if matches!(event, window::Event::Toggle | window::Event::Hotkey | window::Event::Tray(tray::TrayClick::Left)) && self.panel.is_open() {
            if let (Some(c), Some(prev)) = (self.closing.as_mut(), self.panel.prev_focus) {
                if c.prev_fg() == self.hwnd {
                    c.set_prev_fg(prev);
                }
            }
        }
        // hover alone leaves the keyboard alone; a click inside keeps it until the panel closes.
        // An open box already has it (a pick from its category list must not end it).
        if matches!(event, window::Event::Click { .. } | window::Event::RClick { .. })
            && self.panel.is_open()
            && !self.data.capture
            && self.editing.is_none()
        {
            self.panel.focus();
        }
        // what a click or key asked for, carried out after the match
        let mut action: Option<Action> = None;
        match event {
            window::Event::Update(window::UpdateNote::Quit) => {
                // same way out as tray Keluar: queued writes are finished first
                self.commit_pending();
                return Ok(true);
            }
            window::Event::Update(window::UpdateNote::Available) => {
                if let Some(tray) = &self.tray {
                    tray.balloon("Versi baru tersedia. Klik kanan ikon tray, lalu Cek Update.");
                }
            }
            window::Event::Press { x, y } => self.on_press(x, y, shown),
            window::Event::Click { x, y } => {
                action = self.on_click(x, y, shown);
                // a chip or button of quick add closed its own box: open it again
                // (only quick add answers `focus_input`)
                let mut reopened = false;
                if drafting && self.editing.is_none() {
                    if action.is_none() {
                        if let Some((hit, _)) = hit_at(&self.hits, (x, y), shown, self.place.scale) {
                            action = self.list[hit.owner].focus_input(&self.data);
                        }
                    }
                    if matches!(&action, Some(Action::Edit(r)) if matches!(r.target, EditTarget::Draft)) {
                        // opened here so the caret can be put back after the text
                        self.perform(action.take(), (0.0, 0.0), None)?;
                        reopened = true;
                    }
                }
                if let Some(e) = self.editing.as_ref().filter(|_| picking || reopened) {
                    e.editor.caret_end();
                }
            }
            window::Event::SuggestKey(key) => {
                for f in &mut self.list {
                    f.suggest_key(key, &self.data);
                }
                if let Some(e) = self.editing.as_ref().filter(|_| key == features::Key::Enter) {
                    e.editor.caret_end();
                }
                self.dirty = true;
            }
            window::Event::Capture => {
                if self.data.capture {
                    close_capture = true;
                } else {
                    self.panel.close(false);
                    self.panel.anim.snap_closed();
                    window::watch(self.hwnd, false);
                    self.data.capture = true;
                    self.hover = None;
                    // the editor opens before the next update(): drop the open panel's size now
                    (self.data.panel_h, self.data.panel_y) = (self.data.win_h, 0.0);
                    window::set_region(self.hwnd, &ui::capture_region(self.place.scale, self.data.notch_y, self.data.win_h));
                    self.list.iter_mut().filter(|f| f.capture()).for_each(|f| f.dismiss());
                    let prefill = menu::paste(self.hwnd);
                    self.capture_prev = system::take_focus(self.hwnd);
                    action = self.list.iter_mut().filter(|f| f.capture()).find_map(|f| f.open_capture(&prefill, &self.data));
                    close_capture = action.is_none();
                    self.dirty = true;
                }
            }
            window::Event::RClick { x, y } if self.panel.is_open() => {
                if let Some((hit, _)) = hit_at(&self.hits, (x, y), self.value, self.place.scale) {
                    action = self.list[hit.owner].context(hit, &self.data);
                }
            }
            window::Event::RClick { .. } => {}
            window::Event::Key(key) if self.panel.is_open() && self.value >= 1.0 => {
                if let Some(a) = self.list.iter_mut().rev().find_map(|f| f.key(key, &self.data)) {
                    action = a;
                    self.dirty = true;
                }
                // a menu asked for by keyboard opens at its card, not wherever the mouse was left
                if let (features::Key::Menu, Some(Action::Menu(req))) = (key, &action) {
                    let [x, y, ..] = req.edit.rect;
                    self.pointer = Some(((x * self.place.scale) as _, (y * self.place.scale) as _));
                }
            }
            window::Event::Key(_) => {}
            window::Event::Char(c) if self.panel.is_open() && self.value >= 1.0 => {
                self.dirty = true;
                if let Some(a) = self.list.iter_mut().rev().find_map(|f| f.char_input(c, &self.data)) {
                    action = a;
                } else if !self.list.iter().any(|f| f.modal()) {
                    match c {
                        // Ctrl+K arrives as a control character
                        '\u{b}' => action = Some(Action::OpenPalette),
                        '1'..='9' => action = self.data.tabs.get(c as usize - '1' as usize).map(|t| Action::SelectTab(t.id.clone())),
                        'n' | 'N' => action = self.list.iter_mut().find_map(|f| f.focus_input(&self.data)),
                        _ => {}
                    }
                }
            }
            window::Event::Char(_) => {}
            window::Event::Undo => action = Some(Action::Undo),
            window::Event::TipDue => {
                window::tip_timer(self.hwnd, false);
                self.data.tooltip = self.hover.is_some();
                self.dirty = true;
            }
            window::Event::Expired => self.dirty = true,
            window::Event::DeleteDue => {
                window::undo_timer(self.hwnd, None);
                self.commit_pending();
                self.data.toast = None;
                self.dirty = true;
            }
            window::Event::EditChanged => {
                if let Some(e) = self.editing.as_ref().filter(|e| matches!(e.target, EditTarget::Draft)) {
                    draft(&e.editor.text(), false, &mut self.data, &mut self.list, &self.tx);
                    self.data.draft_extra = e.editor.grown() as f32 / self.place.scale;
                    self.dirty = true;
                }
                if let Some(e) = self.editing.as_ref().filter(|e| matches!(e.target, EditTarget::Capture)) {
                    let text = e.editor.text();
                    for f in self.list.iter_mut().filter(|f| f.capture()) {
                        let _ = f.draft(&text, false, &self.data);
                    }
                    self.dirty = true;
                }
            }
            window::Event::Toggle | window::Event::Hotkey => {
                self.panel.toggle(self.data.win_h, self.place.scale);
                self.dirty = true;
            }
            window::Event::Open => {
                self.panel.open(OpenReason::Keyboard, self.data.win_h, self.place.scale);
                self.dirty = true;
            }
            window::Event::Escape if self.data.capture => close_capture = true,
            window::Event::Escape if self.panel.is_open() => {
                if let Some(a) = self.list.iter_mut().rev().find_map(|f| f.key(features::Key::Escape, &self.data)) {
                    action = a;
                    self.dirty = true;
                } else if self.panel.behavior.close_on_escape() {
                    self.panel.close(true);
                    self.dirty = true;
                }
            }
            window::Event::Escape => {}
            // a click on the tray icon is left to the tray handler, or it would reopen at once
            window::Event::Deactivate if self.data.capture => close_capture = self.editing.is_none(),
            window::Event::Deactivate if system::blur_is_ours() => {}
            // a menu or the settings page does not survive the window losing focus
            window::Event::Deactivate if self.list.iter().any(|f| f.modal()) => {
                self.list.iter_mut().for_each(|f| f.dismiss());
                self.modal_prev = None;
                // asked after dismiss: only what outlives the overlay (arrange mode) still holds
                if self.panel.behavior.close_on_blur(self.editing.is_some() || self.list.iter().any(|f| f.holds_open())) && !system::taskbar_under_cursor() {
                    self.panel.close(false);
                }
                self.dirty = true;
            }
            window::Event::Deactivate
                if self.panel.behavior.close_on_blur(self.editing.is_some() || self.list.iter().any(|f| f.holds_open())) && !system::taskbar_under_cursor() =>
            {
                self.panel.close(false);
                self.dirty = true;
            }
            window::Event::Deactivate => {}
            window::Event::Tick if self.panel.is_open() => {
                let (inside, down) = window::pointer_state(self.hwnd, panel_span(&self.data, self.place.scale));
                let down = down && !system::taskbar_under_cursor();
                let held = self.editing.is_some() || self.dragging.is_some() || self.list.iter().any(|f| f.holds_open());
                if self.panel.behavior.tick(Instant::now(), inside, down, held) {
                    self.finish_edit(true, false);
                    self.panel.close(inside || !down);
                    self.dirty = true;
                }
            }
            // not while the notch is held: that is the start of moving it
            window::Event::Tick if self.card_ready() && self.grab.is_none() => {
                let over = window::cursor_client(self.hwnd).is_some_and(|p| self.over_card(p));
                // a drag from the card may leave it
                let over = over || self.dragging.is_some();
                let now = Instant::now();
                let quiet = self.panel.behavior.focus_active(now);
                self.peek.tick(now, over, !quiet);
                // the closed window never has the keyboard: Esc and a click elsewhere are polled
                if self.peek.open && window::escape_down() {
                    self.peek.dismiss(now);
                }
                if !over && self.peek.idle() && !window::is_click_through(self.hwnd) {
                    window::watch(self.hwnd, false);
                }
            }
            // a tap shorter than the watch timer is still seen
            window::Event::AnyPress { x, y } => {
                if self.dragging.is_none() {
                    let over = self.over_card((x, y));
                    self.peek.press(over);
                    self.dirty |= !self.peek.open;
                }
            }
            window::Event::Tick => {
                if self.panel.behavior.peek_due(Instant::now()) {
                    self.panel.open(OpenReason::Peek, self.data.win_h, self.place.scale);
                    self.dirty = true;
                }
            }
            window::Event::FocusPoll => {
                self.panel.behavior.set_fullscreen(system::fullscreen_busy());
                self.poll_reminders();
                self.find_folder();
                self.poll_file();
            }
            window::Event::Breath => self.glow_step(),
            window::Event::Power(power @ (system::Power::Pause | system::Power::Lock)) => {
                match power {
                    system::Power::Lock => self.gate.lock(),
                    _ => self.gate.sleep(),
                }
                self.panel.behavior.pause();
                let _ = self.tx.send(Cmd::Pause);
            }
            window::Event::Power(power @ (system::Power::Resume | system::Power::Unlock)) => {
                // waking may stop at the lock screen: each of the two clears only its own
                match power {
                    system::Power::Unlock => self.gate.unlock(),
                    _ => self.gate.resume(),
                }
                if self.panel.behavior.resume(Instant::now()) {
                    let _ = self.tx.send(Cmd::Resume);
                    if !self.panel.behavior.focus_active(Instant::now()) {
                        self.panel.open(OpenReason::Wake, self.data.win_h, self.place.scale);
                        self.dirty = true;
                        // said once the list has been synced again
                        self.gate.woke(Instant::now());
                    }
                }
            }
            window::Event::Display => self.on_display()?,
            window::Event::TaskbarCreated => {
                if let Some(t) = &mut self.tray {
                    t.re_add();
                }
            }
            window::Event::Tray(tray::TrayClick::Left) => {
                self.panel.toggle(self.data.win_h, self.place.scale);
                self.dirty = true;
            }
            window::Event::Tray(tray::TrayClick::Notice) => {
                self.panel.open(OpenReason::Click, self.data.win_h, self.place.scale);
                self.dirty = true;
            }
            window::Event::Tray(tray::TrayClick::Menu) => {
                if self.tray_menu() {
                    return Ok(true);
                }
            }
            window::Event::HWheel { notches } => {
                self.dirty |= self.list.iter_mut().rev().find_map(|f| f.wheel(0.0, notches, true)).unwrap_or(false);
            }
            window::Event::Move { x, y } => self.on_move(x, y),
            window::Event::Leave => {
                if !self.panel.is_open() {
                    self.panel.behavior.leave_notch();
                    self.peek.left();
                    // going click-through also "leaves": the timer must stay to see the pointer go
                    if self.peek.idle() && !window::is_click_through(self.hwnd) {
                        window::watch(self.hwnd, false);
                    }
                }
                self.pointer = None;
                self.data.tooltip = false;
                window::tip_timer(self.hwnd, false);
                self.dirty |= self.hover.take().is_some();
            }
            window::Event::Wheel { notches, y } => {
                let y = y as f32 / self.place.scale;
                self.dirty |= self.list.iter_mut().rev().find_map(|f| f.wheel(y, notches, false)).unwrap_or(false);
            }
            window::Event::Paint => {
                self.data.animate = system::animations_enabled() && self.data.settings.effects;
                self.panel.anim.set_enabled(self.data.animate);
                self.data.dark = is_dark(&self.data.theme_mode);
                self.dirty = true;
            }
            // handled below
            window::Event::Data => {}
            window::Event::EditDone { commit, enter } => {
                // Esc: the keyboard stays in the panel, the next Esc closes it and returns to the app
                if !commit && self.panel.is_open() && !self.data.capture {
                    if let Some(e) = self.editing.as_mut() {
                        if e.editor.prev_fg() != self.hwnd {
                            self.panel.prev_focus = Some(e.editor.prev_fg());
                        }
                        e.editor.set_prev_fg(self.hwnd);
                    }
                }
                self.dirty |= self.finish_edit(commit, enter);
                // Enter and Esc end the capture; a blur only when the pointer left the bar
                close_capture = self.data.capture && (enter || !commit || !window::pointer_state(self.hwnd, panel_span(&self.data, self.place.scale)).0);
            }
        }
        self.after_event(action, close_capture)?;
        Ok(false)
    }

    /// What every event is followed by: menu choices, the action, then focus and capture cleanup.
    fn after_event(&mut self, action: Option<Action>, close_capture: bool) -> Result<()> {
        // where a menu opens: the last pointer position, in DIPs
        let at = self.pointer.map_or((0.0, 0.0), |(x, y)| (x as f32 / self.place.scale, y as f32 / self.place.scale));
        let (action, snooze_choice, restore_fg) = self.on_pick(action, at);
        self.perform(action, at, restore_fg)?;
        if let Some((project_id, task_id, choice)) = snooze_choice {
            let due = snooze::due_date(choice, &today());
            set_due(&mut self.data, &mut self.list, project_id, task_id, due, &self.tx);
            self.hover = None;
            self.dirty = true;
        }

        let modal = self.list.iter().any(|f| f.modal());
        if modal && self.modal_prev.is_none() {
            // a panel that already had the keyboard keeps it after the overlay
            let had = system::in_front(self.hwnd) || self.closing.as_ref().is_some_and(|c| c.prev_fg() == self.hwnd);
            let prev = system::take_focus(self.hwnd);
            self.modal_prev = Some(if had { self.hwnd } else { prev });
        } else if !modal {
            if let Some(prev) = self.modal_prev.take() {
                system::restore_focus(self.hwnd, prev);
            }
        }

        if close_capture && self.data.capture {
            self.finish_edit(false, false);
            self.data.capture = false;
            self.capture_text.clear();
            self.hover = None;
            self.set_notch_region();
            system::restore_focus(self.hwnd, self.capture_prev);
            self.dirty = true;
        }
        // the box must know before the next key whether the list takes it
        if let Some(e) = self.editing.as_ref().filter(|e| matches!(e.target, EditTarget::Draft)) {
            e.editor.set_suggesting(self.list.iter().any(|f| f.suggesting(&self.data)));
        }
        Ok(())
    }

    fn wake_notice(&self) {
        let open = self.data.open_count;
        let Some(tray) = self.tray.as_ref().filter(|_| open > 0) else { return };
        // the date may have changed while asleep, so not `data.today`
        let today = today();
        let late = self.data.cache.tasks.iter().filter(|t| !t.completed && t.parent_id.is_none() && t.due_date.as_ref().is_some_and(|d| *d < today)).count();
        tray.balloon(&format!("{open} tugas terbuka, {late} terlewat"));
    }

    /// Reminders, held back until the sync after start or wake has ended and someone is there.
    fn poll_reminders(&mut self) {
        let now = Instant::now();
        if !self.gate.ready(now, self.list.iter().any(|f| f.modal())) {
            return;
        }
        self.gate.synced();
        let said = self.check_reminders();
        // missed reminders say more than the plain count
        if self.gate.take_wake(said, self.panel.behavior.focus_active(now)) {
            self.wake_notice();
        }
        // a new day changes "Besok" to "Hari ini" and retires old ones
        self.show_reminders();
    }

    /// Sound the moments that have come. Waits while locked or in focus mode. `true` = notified.
    fn check_reminders(&mut self) -> bool {
        if !self.loaded || self.panel.behavior.focus_active(Instant::now()) {
            return false;
        }
        let now = chrono::Local::now().naive_local();
        let Some(text) = self.reminder.tick(&self.data.cache, now, self.data.settings.times) else { return false };
        if let Some(tray) = &self.tray {
            tray.silent_balloon(&text);
        }
        self.ring(sound::Sound::Deadline);
        self.show_reminders();
        true
    }

    /// Bring the notch and the banner in line with what is still unanswered.
    fn show_reminders(&mut self) {
        let alerts = self.reminder.alerts(&self.data.cache);
        if alerts != self.data.reminder {
            self.data.reminder = alerts;
            self.drop_press();
            self.hover = None;
            if !self.panel.is_open() && !self.data.capture && !self.panel.anim.is_running() {
                self.set_notch_region();
            }
            self.dirty = true;
        }
    }

    fn on_press(&mut self, x: i32, y: i32, shown: f32) {
        let shown = if self.peek.open { 1.0 } else { shown };
        if !self.panel.is_open() && !self.data.capture && self.value <= 0.0 && ui::hit_notch(x, y, self.place.scale, self.data.notch_y) {
            self.grab = window::cursor_ratio().map(|(cy, _)| (Instant::now(), cy, false));
            self.panel.behavior.leave_notch();
        }
        self.pressed = None;
        if self.panel.is_open() || self.data.capture || self.peek.open {
            if let Some((hit, r)) = hit_at(&self.hits, (x, y), shown, self.place.scale) {
                self.pressed = Some((hit, r));
                let (px, py) = (x as f32 / self.place.scale, y as f32 / self.place.scale);
                if self.list[hit.owner].press(hit, px, py, &self.data) {
                    self.dragging = Some(hit.owner);
                    self.dirty = true;
                }
            }
        }
    }

    fn on_click(&mut self, x: i32, y: i32, shown: f32) -> Option<Action> {
        let mut action = None;
        // a press on one thing released on another is not a click
        let taken = self.pressed.take();
        let pressed = taken.map(|p| p.0);
        if self.data.capture {
            if let Some((hit, r)) = hit_at(&self.hits, (x, y), shown, self.place.scale).filter(|h| pressed == Some(h.0)) {
                action = self.list[hit.owner].click(hit, r, &self.data);
            }
            if action.is_none() {
                action = self.list.iter_mut().filter(|f| f.capture()).find_map(|f| f.open_capture(&self.capture_text, &self.data));
            }
            self.dirty = true;
        } else if self.dragging.is_some() {
            if let Some(owner) = self.dragging.take() {
                let click = self.list[owner].clicks_through().then_some(taken).flatten();
                action = self.list[owner].release(x as f32 / self.place.scale, y as f32 / self.place.scale, &self.data);
                if let Some((hit, r)) = click {
                    action = self.list[owner].click(hit, r, &self.data);
                }
                if !matches!(action, Some(Action::DropCard { .. })) {
                    self.data.drop_hover = None;
                }
                self.dirty = true;
            }
        } else if self.grab.is_some_and(|g| g.2) {
            self.grab = None;
            let _ = self.tx.send(Cmd::SetNotchY(self.notch_y));
        } else if self.card_ready() {
            self.grab = None;
            if let Some((hit, r)) = hit_at(&self.hits, (x, y), 1.0, self.place.scale).filter(|h| self.peek.open && pressed == Some(h.0)) {
                action = self.list[hit.owner].click(hit, r, &self.data);
                // answered: the card goes, so a second click cannot land on the next task
                if matches!(action, Some(Action::SetDone { .. } | Action::RemindAck(_) | Action::RemindLater | Action::File(FileAnswer::Ack | FileAnswer::Later))) {
                    self.peek.dismiss(Instant::now());
                }
                self.dirty = true;
            } else if self.over_card((x, y)) {
                self.peek.pin(Instant::now());
                window::watch(self.hwnd, true);
            }
        } else if !self.panel.is_open() {
            self.grab = None;
            if self.value <= 0.0 && ui::hit_notch(x, y, self.place.scale, self.data.notch_y) {
                self.panel.open(OpenReason::Click, self.data.win_h, self.place.scale);
            }
        } else {
            // a click may change a feature's own state without asking for anything
            self.dirty = true;
            self.data.tooltip = false;
            window::tip_timer(self.hwnd, false);
            if let Some((hit, r)) = hit_at(&self.hits, (x, y), self.value, self.place.scale).filter(|h| pressed == Some(h.0)) {
                action = self.list[hit.owner].click(hit, r, &self.data);
            }
        }
        action
    }

    fn on_move(&mut self, x: i32, y: i32) {
        if self.grab.is_some() && !window::left_down() {
            if self.grab.take().is_some_and(|g| g.2) {
                let _ = self.tx.send(Cmd::SetNotchY(self.notch_y));
            }
        }
        if let Some(owner) = self.dragging {
            self.dirty |= self.list[owner].drag(x as f32 / self.place.scale, y as f32 / self.place.scale);
            if self.list[owner].carrying() {
                let under = hit_at(&self.hits, (x, y), self.value, self.place.scale).and_then(|(h, _)| self.list[h.owner].tab_of(h, &self.data));
                self.dirty |= under != self.data.drop_hover;
                self.data.drop_hover = under;
            }
        }
        // held for 400 ms, then dragged: the notch follows the cursor
        if let Some((since, from, moving)) = self.grab {
            if let Some((cy, ratio)) = window::cursor_ratio() {
                if moving || (since.elapsed() >= Duration::from_millis(400) && (cy - from).abs() > 3) {
                    self.grab = Some((since, from, true));
                    self.peek.reset();
                    self.data.card = 0.0;
                    self.notch_y = ratio;
                    self.place = window::placement(self.settings.zoom as f32 / 100.0, self.notch_y);
                    self.data.notch_y = self.place.notch_y;
                    window::place(self.hwnd, &self.place);
                    // near the ends the window stops and the notch moves inside it
                    self.set_notch_region();
                    self.dirty = true;
                }
            }
        }
        if self.grab.is_none() && self.card_ready() {
            window::watch(self.hwnd, true);
        } else if self.grab.is_none() && self.data.settings.hover_open && !self.data.capture && !self.panel.is_open() && self.value <= 0.0 {
            self.panel.behavior.hover_notch(Instant::now());
            window::watch(self.hwnd, true);
        }
        self.pointer = Some((x, y));
        let now = hit_at(&self.hits, (x, y), if self.data.capture || self.peek.open { 1.0 } else { self.value }, self.place.scale).map(|h| h.0);
        if now != self.hover {
            self.dirty = true;
            self.data.tooltip = false;
            window::tip_timer(self.hwnd, now.is_some());
        }
        self.hover = now;
    }

    fn on_display(&mut self) -> Result<()> {
        self.data.animate = system::animations_enabled() && self.data.settings.effects;
        self.panel.anim.set_enabled(self.data.animate);
        self.finish_edit(true, false);
        self.place = window::placement(self.settings.zoom as f32 / 100.0, self.notch_y);
        self.data.notch_y = self.place.notch_y;
        (self.data.panel_h, self.data.win_h, self.data.panel_y) = (self.place.panel_h, self.place.panel_h, 0.0);
        self.height.reset(self.place.panel_h);
        window::place(self.hwnd, &self.place);
        self.rebuild_gfx()?;
        let open = self.panel.is_open() || self.panel.anim.is_running();
        if open {
            window::set_region(self.hwnd, &ui::region_rects(true, self.place.scale, 0.0, self.data.panel_h));
        } else {
            // a card or its glow needs more room than the bare notch
            self.set_notch_region();
        }
        self.dirty = true;
        Ok(())
    }

    /// `true` = Quit; the caller shuts the worker down.
    fn tray_menu(&mut self) -> bool {
        let mode = self.panel.behavior.manual_focus(Instant::now());
        let hour = matches!(mode, ManualFocus::Until(_));
        let choice = tray::menu(self.hwnd, hour, mode == ManualFocus::Indefinite);
        // the menu needed the foreground: hand it straight back
        system::restore_focus(self.hwnd, system::last_app());
        match choice {
            Some(tray::TrayCmd::Toggle) => {
                self.panel.toggle(self.data.win_h, self.place.scale);
                self.dirty = true;
            }
            Some(tray::TrayCmd::Focus1h) => self.panel.behavior.toggle_manual_focus(true, Instant::now()),
            Some(tray::TrayCmd::FocusIndefinite) => self.panel.behavior.toggle_manual_focus(false, Instant::now()),
            Some(tray::TrayCmd::Sync) => {
                let _ = self.tx.send(Cmd::Sync);
            }
            Some(tray::TrayCmd::Autostart) => autostart::toggle(self.hwnd),
            Some(tray::TrayCmd::CheckUpdate) => update::check_now(self.hwnd.0 as isize),
            Some(tray::TrayCmd::ResetNotch) => {
                self.notch_y = 0.5;
                let _ = self.tx.send(Cmd::SetNotchY(self.notch_y));
                // same path as a DPI change: the window is placed from `notch_y`
                window::push_event(self.hwnd, window::Event::Display);
            }
            Some(tray::TrayCmd::Login) => {
                let _ = self.tx.send(Cmd::Login);
            }
            Some(tray::TrayCmd::Quit) => {
                // let the worker finish what is queued before the process ends
                self.commit_pending();
                return true;
            }
            None => {}
        }
        false
    }

    /// Turn a card menu choice into what it asks for: (action, snooze, keyboard owner for an editor).
    fn on_pick(&mut self, action: Option<Action>, at: (f32, f32)) -> (Option<Action>, Option<(String, String, snooze::Choice)>, Option<HWND>) {
        let mut snooze_choice: Option<(String, String, snooze::Choice)> = None;
        let mut restore_fg: Option<HWND> = None;
        let action = match action {
            Some(Action::Menu(req)) => {
                let mut req = Some(req);
                // the cards know only of file and app links
                if let Some(r) = &mut req {
                    r.linked |= self.data.cache.task_folders.contains_key(&r.task_id);
                }
                for f in &mut self.list {
                    // only the menu overlay implements this
                    if let Some(r) = req.take_if(|_| f.modal_host()) {
                        f.open_menu(r, at.0, at.1);
                    }
                }
                self.dirty = true;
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
                        restore_fg = self.modal_prev.take();
                        Some(Action::Edit(req.edit))
                    }
                    Pick::AddSubtask => {
                        if req.add_subtask.is_some() {
                            restore_fg = self.modal_prev.take();
                        }
                        req.add_subtask.map(Action::Edit)
                    }
                    Pick::Snooze(choice) => {
                        snooze_choice = Some((req.project_id, req.task_id, choice));
                        None
                    }
                    Pick::Copy => {
                        menu::copy(self.hwnd, &req.copy);
                        if self.pending.is_none() {
                            notice(&mut self.data, self.hwnd, "Tersalin");
                        }
                        None
                    }
                    Pick::Delete => Some(Action::Delete { project_id: req.project_id, task_id: req.task_id }),
                    Pick::Link(link) => Some(Action::Link { req: Box::new(req), link }),
                    Pick::PickFile => Some(Action::PickFile(Box::new(req))),
                    Pick::PickProject => Some(Action::PickProject(Box::new(req))),
                    Pick::Size(size) => Some(Action::SetLayout {
                        tab: self.data.active.clone(),
                        task_id: req.task_id,
                        layout: size.map(|(col_span, row_span)| CardLayout { col_span, row_span }),
                    }),
                    Pick::Arrange => {
                        for f in &mut self.list {
                            f.start_arrange();
                        }
                        self.dirty = true;
                        None
                    }
                }
            }
            other => other,
        };
        (action, snooze_choice, restore_fg)
    }

    fn perform(&mut self, action: Option<Action>, at: (f32, f32), restore_fg: Option<HWND>) -> Result<()> {
        match action {
            None | Some(Action::Menu(_) | Action::Picked(..)) => {}
            Some(Action::Link { req, link }) => self.set_link(&req, link),
            Some(Action::PickFile(req)) => self.pick_file(&req, false)?,
            Some(Action::PickProject(req)) => self.pick_file(&req, true)?,
            Some(Action::SetStarred(ids)) => {
                let old = self.data.cache.starred_task_ids.clone();
                let text = if ids.iter().any(|id| !old.contains(id)) { "Disematkan ke Fokus" } else { "Dilepas dari Fokus" };
                self.offer_undo(Pending { project_id: String::new(), task_id: String::new(), kind: Undoable::Star(old) }, text.into(), window::UNDO_DELETE_MS);
                self.data.set_starred(&ids);
                data_changed(&self.data, &mut self.list);
                let _ = self.tx.send(Cmd::SetStarred(ids));
                self.dirty = true;
            }
            Some(Action::ClearCompleted) => {
                let _ = self.tx.send(Cmd::ClearCompleted);
            }
            Some(Action::RetryFailed) => {
                let _ = self.tx.send(Cmd::RetryFailed);
            }
            Some(Action::DiscardFailed) => {
                let _ = self.tx.send(Cmd::DiscardFailed);
            }
            Some(Action::Login) => {
                let _ = self.tx.send(Cmd::Login);
            }
            Some(Action::ShowTask(id)) => {
                // finished tasks only show under "Selesai"
                let project = self.data.cache.tasks.iter().find(|t| t.id == id).map(|t| if t.completed { "completed".into() } else { t.project_id.clone() });
                if let Some(project) = project {
                    if !self.panel.is_open() {
                        self.panel.open(OpenReason::Click, self.data.win_h, self.place.scale);
                        self.dirty = true;
                    }
                    if (self.data.active != "all" || project == "completed") && self.data.select_tab(&project) {
                        for f in &mut self.list {
                            f.tab_changed(&self.data);
                        }
                    }
                    for f in &mut self.list {
                        f.show_task(&id, &self.data);
                    }
                    self.dirty = true;
                }
            }
            Some(Action::OpenUrl(url)) => sync::open_url(&url),
            Some(Action::DropCard { project_id, task_id }) => {
                let to = self.data.drop_hover.take().filter(|to| *to != project_id && self.data.cache.projects.iter().any(|p| &p.id == to));
                if let Some(to) = to {
                    let _ = self.tx.send(Cmd::Move { project_id, task_id, to_project: to });
                    self.hover = None;
                }
                self.dirty = true;
            }
            Some(Action::CreateProject(title)) => {
                let _ = self.tx.send(Cmd::CreateProject(title));
            }
            Some(Action::RenameProject { project_id, title }) => {
                let _ = self.tx.send(Cmd::RenameProject { project_id, title });
            }
            Some(Action::DeleteProject(id)) => {
                let _ = self.tx.send(Cmd::DeleteProject(id));
            }
            Some(Action::SetProjectColor { project_id, color }) => {
                self.data.set_color(&project_id, &color);
                data_changed(&self.data, &mut self.list);
                let _ = self.tx.send(Cmd::SetProjectColor { project_id, color });
                self.dirty = true;
            }
            Some(Action::SetDue { project_id, task_id, due }) => {
                set_due(&mut self.data, &mut self.list, project_id, task_id, due, &self.tx);
                self.hover = None;
                self.dirty = true;
            }
            Some(Action::PickDate { project_id, task_id, current }) => {
                for f in &mut self.list {
                    f.open_date(project_id.clone(), task_id.clone(), current.clone(), at.0, at.1);
                }
                self.dirty = true;
            }
            Some(Action::ArrangeLayout) => {
                for f in &mut self.list {
                    f.start_arrange();
                }
                self.dirty = true;
            }
            Some(Action::Focus(pick)) => {
                self.panel.behavior.set_focus(pick, Instant::now());
                self.dirty = true;
            }
            Some(Action::OpenDataDir) => {
                if let Ok(dir) = see_core::storage::app_data_dir() {
                    sync::open_folder(&dir);
                }
            }
            Some(Action::CheckUpdate) => update::check_now(self.hwnd.0 as isize),
            Some(Action::OpenPalette) => {
                for f in &mut self.list {
                    f.open_palette();
                }
                self.dirty = true;
            }
            Some(Action::CategoryMenu(project)) => {
                for f in &mut self.list {
                    f.open_category(project.clone(), at.0, at.1);
                }
                self.dirty = true;
            }
            Some(Action::OpenSettings) => {
                for f in &mut self.list {
                    f.open_settings();
                }
                self.dirty = true;
            }
            Some(Action::SetTheme(mode)) => {
                self.data.theme_mode = mode.clone();
                self.data.dark = is_dark(&mode);
                self.dirty = true;
                let _ = self.tx.send(Cmd::SetTheme(mode));
            }
            Some(Action::SetSettings(new)) => {
                self.data.settings = new;
                settings::save(new);
                if new.zoom != self.settings.zoom {
                    // same path as a DPI change: new geometry and graphics chain
                    window::push_event(self.hwnd, window::Event::Display);
                }
                self.settings = new;
                self.data.animate = system::animations_enabled() && new.effects;
                self.panel.anim.set_enabled(self.data.animate);
                self.dirty = true;
            }
            Some(Action::Sync) => {
                let _ = self.tx.send(if self.panel.needs_login { Cmd::Login } else { Cmd::Sync });
            }
            Some(Action::TogglePin) => {
                self.panel.behavior.toggle_pin();
                self.dirty = true;
            }
            Some(Action::Close) => {
                // the closing box must not hand the keyboard back to the panel itself
                if let (Some(c), Some(prev)) = (self.closing.as_mut(), self.panel.prev_focus) {
                    if c.prev_fg() == self.hwnd {
                        c.set_prev_fg(prev);
                    }
                }
                self.panel.close(true);
                self.dirty = true;
            }
            Some(Action::SelectTab(id)) => {
                if self.data.select_tab(&id) {
                    for f in &mut self.list {
                        f.tab_changed(&self.data);
                    }
                    self.hover = None;
                    self.dirty = true;
                }
            }
            Some(Action::SetDone { project_id, task_id, done }) => self.set_done(project_id, task_id, done),
            Some(Action::SetLayout { tab, task_id, layout }) => {
                self.data.set_layout(&tab, &task_id, layout.clone());
                data_changed(&self.data, &mut self.list);
                let _ = self.tx.send(Cmd::SetLayout { tab, task_id, layout });
                self.dirty = true;
            }
            Some(Action::SetOrder(order)) => {
                let order = self.data.set_order(&order);
                data_changed(&self.data, &mut self.list);
                let _ = self.tx.send(Cmd::SetOrder(order));
                self.dirty = true;
            }
            Some(Action::Edit(request)) => self.open_editor(request, restore_fg)?,
            Some(Action::Add(task)) => {
                self.data.add_pending(&task);
                data_changed(&self.data, &mut self.list);
                self.dirty = true;
                let _ = self.tx.send(Cmd::Create(task));
            }
            Some(Action::Delete { project_id, task_id }) => self.delete(project_id, task_id),
            Some(Action::Undo) => self.undo(),
            Some(Action::SetTime { task_id, time }) => {
                // a time on a task without a date means today
                let dateless = self.data.cache.tasks.iter().find(|t| t.id == task_id && t.due_date.is_none());
                if let Some(project_id) = dateless.filter(|_| time.is_some()).map(|t| t.project_id.clone()) {
                    set_due(&mut self.data, &mut self.list, project_id, task_id.clone(), Some(today()), &self.tx);
                }
                self.data.set_time(&task_id, time.clone());
                data_changed(&self.data, &mut self.list);
                let _ = self.tx.send(Cmd::SetTime { task_id, time });
                self.dirty = true;
            }
            Some(Action::File(answer)) => self.answer_file(answer),
            Some(Action::PickFolder(path)) => {
                if let Some(view) = &self.data.file {
                    self.files.choose(view, &path);
                }
                self.hover = None;
                self.poll_file();
                self.dirty = true;
            }
            Some(Action::Work(file)) => self.work_on(file),
            Some(Action::PickWork) => {
                if let Some(file) = self.ask_file(false)? {
                    self.work_on(Some(file));
                }
            }
            Some(Action::RemindLater) => {
                self.reminder.later();
                self.hover = None;
                self.dirty = true;
            }
            Some(Action::RemindAck(task_id)) => {
                self.reminder.acknowledge(&self.data.cache, &task_id);
                self.hover = None;
                self.dirty = true;
            }
        }
        Ok(())
    }

    fn set_done(&mut self, project_id: String, task_id: String, done: bool) {
        apply(&mut self.data, &mut self.list, TaskChange { task_id: task_id.clone(), done: Some(done), title: None });
        self.dirty = true;
        let _ = self.tx.send(Cmd::SetDone { project_id: project_id.clone(), task_id: task_id.clone(), done });
        self.commit_pending();
        if done {
            let title = self.data.cache.tasks.iter().find(|t| t.id == task_id).map(|t| t.title.clone()).unwrap_or_default();
            self.offer_undo(Pending { project_id, task_id, kind: Undoable::Done }, format!("Selesai: {title}"), window::UNDO_DONE_MS);
        }
    }

    fn open_editor(&mut self, request: EditRequest, mut restore_fg: Option<HWND>) -> Result<()> {
        let EditRequest { target, text, rect, color, display, size } = request;
        let to_px = |v: f32| (v * self.place.scale).round() as i32;
        let rect = RECT {
            left: self.place.x + to_px(rect[0]),
            top: self.place.y + to_px(rect[1] + self.data.panel_y),
            right: self.place.x + to_px(rect[2]),
            bottom: self.place.y + to_px(rect[3] + self.data.panel_y),
        };
        let mode = match target {
            // Draft mode reports every change, so the bar's pills follow the typing
            EditTarget::Draft | EditTarget::Capture => editor::Mode::Draft,
            EditTarget::Card { .. } => editor::Mode::Multi,
            EditTarget::Title { .. } | EditTarget::NewSubtask { .. } => editor::Mode::Single,
        };
        let is_subtask = matches!(target, EditTarget::NewSubtask { .. });
        let initial = if is_subtask { "" } else { &text };
        let mut editor = editor::Editor::open(self.hwnd, rect, self.place.scale, initial, (color, theme::DARK.on_card), display, size, mode)?;
        if self.data.capture {
            restore_fg = Some(self.capture_prev);
        }
        if restore_fg.is_none() {
            restore_fg = self.closing.as_ref().filter(|c| c.popup() == editor.prev_fg()).map(|c| c.prev_fg());
        }
        if let Some(fg) = restore_fg {
            editor.set_prev_fg(fg);
        }
        // boxes that reopen after Enter keep their place
        let next_box = (is_subtask || matches!(target, EditTarget::Draft)).then_some(SubtaskEditor { rect, color, display, size, floor: self.place.y + to_px(self.data.panel_y + self.data.panel_h) });
        self.data.drafting = matches!(target, EditTarget::Draft);
        self.data.draft_extra = if self.data.drafting { editor.grown() as f32 / self.place.scale } else { 0.0 };
        self.editing = Some(Editing { editor, target, old: text, next_box });
        Ok(())
    }

    fn delete(&mut self, project_id: String, task_id: String) {
        self.commit_pending();
        let title = self.data.cache.tasks.iter().find(|t| t.id == task_id).map(|t| t.title.clone()).unwrap_or_default();
        self.data.hide(&task_id);
        self.offer_undo(Pending { project_id, task_id, kind: Undoable::Delete }, format!("Dihapus: {title}"), window::UNDO_DELETE_MS);
        data_changed(&self.data, &mut self.list);
        self.hover = None;
        self.dirty = true;
    }

    fn undo(&mut self) {
        if let Some(p) = self.pending.take() {
            window::undo_timer(self.hwnd, None);
            self.data.toast = None;
            match p.kind {
                Undoable::Delete => {
                    self.data.unhide(&p.task_id);
                    data_changed(&self.data, &mut self.list);
                }
                Undoable::Done => {
                    apply(&mut self.data, &mut self.list, TaskChange { task_id: p.task_id.clone(), done: Some(false), title: None });
                    let _ = self.tx.send(Cmd::SetDone { project_id: current_project(&self.data, &p.task_id, p.project_id), task_id: p.task_id, done: false });
                }
                Undoable::Edit { title, notes } => {
                    self.data.set_card(&p.task_id, title.as_deref(), notes.as_deref());
                    data_changed(&self.data, &mut self.list);
                    let _ = self.tx.send(Cmd::Edit { project_id: current_project(&self.data, &p.task_id, p.project_id), task_id: p.task_id, title, notes });
                }
                Undoable::Star(ids) => {
                    self.data.set_starred(&ids);
                    data_changed(&self.data, &mut self.list);
                    let _ = self.tx.send(Cmd::SetStarred(ids));
                }
            }
            self.hover = None;
            self.dirty = true;
        }
    }

    fn set_link(&mut self, req: &features::MenuRequest, link: features::Link) {
        // the worker may have replaced a temporary id while the menu or the dialog was open
        self.update();
        let Some(task_id) = self.data.live_task_id(&req.task_id, &req.project_id, &req.title) else {
            notice(&mut self.data, self.hwnd, "Gagal menautkan");
            self.dirty = true;
            return;
        };
        self.data.set_link(&task_id, &link);
        data_changed(&self.data, &mut self.list);
        let text = match &link {
            features::Link::File(path) => format!("Ditautkan ke {}", path.rsplit(['\\', '/']).next().unwrap_or(path)),
            features::Link::Folder(dir) => format!("Ditautkan ke folder {}", features::folder_label(dir)),
            features::Link::App(app) => format!("Ditautkan ke {}", app.name),
            features::Link::Clear => "Tautan dilepas".into(),
        };
        let _ = self.tx.send(Cmd::SetLink { task_id, link });
        if self.pending.is_none() {
            notice(&mut self.data, self.hwnd, &text);
        }
        self.hover = None;
        self.dirty = true;
    }

    /// `project`: a folder is picked instead of a file.
    fn pick_file(&mut self, req: &features::MenuRequest, project: bool) -> Result<()> {
        if let Some(path) = self.ask_file(project)? {
            self.set_link(req, if project { features::Link::Folder(path) } else { features::Link::File(path) });
        }
        Ok(())
    }

    /// The Windows Open dialog over the panel.
    fn ask_file(&mut self, project: bool) -> Result<Option<String>> {
        // the menu has to leave the screen: nothing is drawn while the dialog is open
        self.hover = None;
        self.dirty = true;
        self.frame(false)?;
        let file = if project { features::pick_folder(self.hwnd) } else { system::pick_file(self.hwnd) };
        // we never activate by ourselves, and `restore_focus` only acts from the front
        let prev = system::take_focus(self.hwnd);
        // what piled up behind the dialog would close the panel and read the disk over and over
        for event in window::take_events() {
            if !matches!(event, window::Event::Deactivate | window::Event::Tick | window::Event::FocusPoll | window::Event::Breath) {
                window::push_event(self.hwnd, event);
            }
        }
        // a panel that had the keyboard before the menu keeps it
        system::restore_focus(self.hwnd, self.modal_prev.unwrap_or(prev));
        // a double-click accepts with the button still down, which would read as a click outside
        while window::left_down() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Ok(file)
    }

    /// Everything the next frame depends on. Returns true while a hover highlight is fading.
    pub fn update(&mut self) -> bool {
        // status shows at once, or the sync icon spins for as long as a card is being edited
        while let Ok(update) = self.rx.try_recv() {
            if !update.settled {
                self.data.status = update.status.clone();
                self.data.needs_login = update.needs_login;
                self.panel.needs_login = update.needs_login;
            }
            self.dirty = true;
            self.held.push(update);
        }
        // Data updates wait while editing a card; the boxes that add things show them live.
        if self.editing.as_ref().is_none_or(|e| matches!(e.target, EditTarget::NewSubtask { .. } | EditTarget::Draft)) {
            for update in std::mem::take(&mut self.held) {
                if let Some(cache) = update.cache {
                    self.data.theme_mode = cache.theme_mode.clone();
                    self.data.dark = is_dark(&self.data.theme_mode);
                    let status = update.status.to_lowercase();
                    if status.contains("gagal") || update.status == sync::OLD_APP_STATUS {
                        self.data.forget_pending();
                    }
                    self.data.set_data(&cache, &today());
                    self.loaded = true;
                    for f in &mut self.list {
                        f.data_changed(&self.data);
                    }
                    self.hover = None;
                }
                if let Some(raw) = update.rejected {
                    // the open box would overwrite the returned text
                    self.finish_edit(false, false);
                    self.data.drop_pending();
                    data_changed(&self.data, &mut self.list);
                    for f in &mut self.list {
                        f.draft_rejected(&raw);
                    }
                }
                if let Some(id) = update.unhide {
                    self.data.unhide(&id);
                    data_changed(&self.data, &mut self.list);
                }
                if update.settled {
                    self.gate.synced();
                    self.poll_reminders();
                }
            }
        }

        if !self.panel.is_open() && self.list.iter().any(|f| f.modal()) {
            self.list.iter_mut().for_each(|f| f.dismiss());
            self.modal_prev = None;
            self.dirty = true;
        }

        // state the drawing depends on, whatever changed it
        if self.dirty {
            self.show_reminders();
            self.poll_file();
        }
        if !self.card_ready() {
            self.peek.reset();
            (self.peek_wide, self.data.card) = (false, 0.0);
        } else if self.peek.wide() != self.peek_wide {
            self.peek_wide = self.peek.wide();
            self.set_notch_region();
            self.dirty = true;
        }
        self.sync_through();
        window::press_watch(self.hwnd, self.peek.pinned());
        let edited = self.editing.as_ref().and_then(|e| match &e.target {
            EditTarget::Title { task_id, .. } | EditTarget::Card { task_id, .. } => Some(task_id.clone()),
            EditTarget::NewSubtask { parent_id, .. } => Some(parent_id.clone()),
            _ => None,
        });
        if edited != self.data.editing_task {
            self.data.editing_task = edited;
            self.dirty = true;
        }
        let dim = self.panel.behavior.focus_active(Instant::now());
        let pinned = self.panel.behavior.pinned();
        self.dirty |= dim != self.data.dim || pinned != self.data.pinned;
        (self.data.dim, self.data.pinned) = (dim, pinned);

        // hover highlights fade in over 100 ms
        // per owner and item, so moving between the parts of one card does not restart it
        let item = self.hover.map(|h| (h.owner, h.a));
        if item != self.faded {
            self.faded = item;
            self.hover_since = Instant::now();
        }
        let hover_t = if self.data.animate && self.hover.is_some() { (self.hover_since.elapsed().as_secs_f32() / 0.1).min(1.0) } else { 1.0 };
        let fading = hover_t < 1.0 || self.data.hover_t < 1.0;
        self.data.hover_t = hover_t;

        // closed (or the capture bar): the panel is the whole window again
        if self.data.capture || (!self.panel.is_open() && !self.panel.anim.is_running()) {
            if !self.fresh_open {
                self.fresh_open = true;
                self.height.reset(self.data.win_h);
                (self.data.panel_h, self.data.panel_y) = (self.data.win_h, 0.0);
                if !self.data.capture {
                    self.set_notch_region();
                }
                self.dirty = true;
            }
        } else if self.fresh_open && self.panel.is_open() {
            self.list.iter_mut().for_each(|f| f.panel_opened());
        }
        // glide the height; the centred panel grows both ways
        if self.height.running() {
            self.data.panel_h = self.height.tick(Instant::now());
            self.data.panel_y = panel_top(&self.data, self.data.panel_h, self.place.scale);
            if !self.height.running() {
                window::set_region(self.hwnd, &ui::region_rects(true, self.place.scale, self.data.panel_y, self.data.panel_h));
            }
            self.dirty = true;
        }
        fading
    }

    /// Draw if anything moves or changed. `Ok(false)` = device lost, start the loop over.
    pub fn frame(&mut self, fading: bool) -> Result<bool> {
        // one more frame after a card animation ends, so it lands on the final spot
        let cards_moving = self.panel.is_open() && self.list.iter().any(|f| f.animating());
        let animating = self.panel.anim.is_running() || cards_moving || self.settle || fading || self.height.running() || self.peek.moving();
        self.settle = cards_moving;
        if animating || self.dirty {
            let gfx = self.gfx.as_mut().expect("graphics chain");
            gfx.wait_frame();
            let (v, finished) = self.panel.anim.tick(Instant::now());
            self.value = v;
            self.data.card = self.peek.step(Instant::now(), self.data.animate);
            let drawn = gfx.draw(|dc, dw| {
                self.hits = ui::draw(dc, dw, &self.fonts, v, self.place.scale, &self.data, self.hover, &mut self.list)?;
                Ok(())
            });
            if drawn.is_err() {
                // device lost: rebuild the whole chain and redraw
                self.rebuild_gfx()?;
                self.dirty = true;
                return Ok(false);
            }
            self.dirty = false;
            self.closing = None;
            if let Some(at) = self.list.iter().filter_map(|f| f.expires()).min().filter(|_| self.panel.is_open()) {
                // a little late, so the draw it causes finds the time up
                window::expire_timer(self.hwnd, at.saturating_duration_since(Instant::now()).as_millis() as u32 + 20);
            }
            // the height the content wants; frozen while a text box or a drag is pinned to it
            if self.panel.is_open() && !self.data.capture && self.editing.is_none() && self.dragging.is_none() {
                if let Some(want) = self.list.iter().rev().find_map(|f| f.desired_height()) {
                    // room left above and below for the curves that join the edge
                    let tallest = self.data.win_h - 2.0 * ui::NOTCH_FILLET;
                    let min = self.list.iter().map(|f| f.min_height()).fold(ui::MIN_H, f32::max).min(tallest);
                    let want = want.ceil().clamp(min, tallest);
                    if (want - self.height.target()).abs() >= 4.0 {
                        let now = Instant::now();
                        let instant = self.fresh_open || !self.data.animate;
                        self.height.set(want, now, instant);
                        if instant {
                            self.data.panel_h = want;
                            self.data.panel_y = panel_top(&self.data, want, self.place.scale);
                            window::set_region(self.hwnd, &ui::region_rects(true, self.place.scale, self.data.panel_y, want));
                        } else {
                            // clip to the taller of both ends until the glide is done
                            let tall = want.max(self.data.panel_h);
                            window::set_region(self.hwnd, &ui::region_rects(true, self.place.scale, panel_top(&self.data, tall, self.place.scale), tall));
                        }
                        self.dirty = true;
                    }
                    self.fresh_open = false;
                }
            }
            // content that was scrolling has stopped: something else may be under the pointer
            let stopped = self.cards_moved && !cards_moving;
            self.cards_moved = cards_moving;
            if finished || stopped {
                // what sits under a resting pointer may have changed
                let now = self.pointer.and_then(|p| hit_at(&self.hits, p, self.value, self.place.scale)).map(|h| h.0);
                self.dirty |= now != self.hover;
                self.hover = now;
            }
            if finished && !self.panel.is_open() {
                self.set_notch_region();
            }
            if !self.panel.is_open() && !self.panel.anim.is_running() && !self.data.capture && !self.peek.wide() {
                paint::clear_cache();
                icons::clear_cache();
                self.gfx.as_mut().expect("graphics chain").trim();
            }
        }
        Ok(true)
    }
}

/// A sync may have moved the task while the toast was up; the old list would answer 404.
fn current_project(data: &Shared, task_id: &str, fallback: String) -> String {
    data.cache.tasks.iter().find(|t| t.id == task_id).map_or(fallback, |t| t.project_id.clone())
}
