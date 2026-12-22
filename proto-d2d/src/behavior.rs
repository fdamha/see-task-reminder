use std::time::{Duration, Instant};

pub const LEAVE_CLOSE: Duration = Duration::from_millis(1500);
pub const HOVER_PEEK: Duration = Duration::from_millis(300);
pub const WAKE_SHOW: Duration = Duration::from_secs(15);
pub const WAKE_DEDUP: Duration = Duration::from_secs(2);
pub const FOCUS_HOUR: Duration = Duration::from_secs(3600);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenReason {
    Click,
    Peek,
    Keyboard,
    Wake,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ManualFocus {
    Off,
    Until(Instant),
    Indefinite,
}

pub struct Behavior {
    pinned: bool,
    reason: Option<OpenReason>,
    visited: bool,
    away_since: Option<Instant>,
    wake_elapsed: Duration,
    wake_last: Option<Instant>,
    peek_since: Option<Instant>,
    manual_focus: ManualFocus,
    fullscreen: bool,
    last_resume: Option<Instant>,
}

impl Default for Behavior {
    fn default() -> Self {
        Self::new()
    }
}

impl Behavior {
    pub fn new() -> Self {
        Self {
            pinned: false,
            reason: None,
            visited: false,
            away_since: None,
            wake_elapsed: Duration::ZERO,
            wake_last: None,
            peek_since: None,
            manual_focus: ManualFocus::Off,
            fullscreen: false,
            last_resume: None,
        }
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn toggle_pin(&mut self) {
        self.pinned = !self.pinned;
    }

    pub fn opened(&mut self, reason: OpenReason, now: Instant) {
        self.reason = Some(reason);
        self.visited = false;
        self.away_since = None;
        self.wake_elapsed = Duration::ZERO;
        self.wake_last = (reason == OpenReason::Wake).then_some(now);
        self.peek_since = None;
    }

    pub fn closed(&mut self) {
        self.pinned = false;
        self.reason = None;
        self.visited = false;
        self.away_since = None;
        self.wake_elapsed = Duration::ZERO;
        self.wake_last = None;
    }

    pub fn tick(&mut self, now: Instant, inside: bool, button_down: bool, editing: bool) -> bool {
        if self.pinned {
            self.away_since = None;
            self.wake_last = None;
            return false;
        }
        if editing {
            self.away_since = None;
            self.wake_last = None;
            return false;
        }
        if button_down && !inside {
            return true;
        }
        if inside {
            self.visited = true;
            self.away_since = None;
            self.wake_last = None;
            return false;
        }

        if self.visited {
            let since = *self.away_since.get_or_insert(now);
            return now.saturating_duration_since(since) >= LEAVE_CLOSE;
        }

        if self.reason == Some(OpenReason::Wake) {
            if let Some(last) = self.wake_last {
                self.wake_elapsed += now.saturating_duration_since(last);
            }
            self.wake_last = Some(now);
            return self.wake_elapsed >= WAKE_SHOW;
        }

        false
    }

    pub fn close_on_blur(&self, editing: bool) -> bool {
        !self.pinned && !editing
    }

    pub fn close_on_escape(&self) -> bool {
        !self.pinned
    }

    pub fn hover_notch(&mut self, now: Instant) {
        if self.peek_since.is_none() {
            self.peek_since = Some(now);
        }
    }

    pub fn leave_notch(&mut self) {
        self.peek_since = None;
    }

    pub fn peek_due(&mut self, now: Instant) -> bool {
        if self.focus_active(now) {
            self.peek_since = None;
            return false;
        }
        let Some(since) = self.peek_since else {
            return false;
        };
        if now.saturating_duration_since(since) >= HOVER_PEEK {
            self.peek_since = None;
            return true;
        }
        false
    }

    pub fn toggle_manual_focus(&mut self, mode_is_hour: bool, now: Instant) {
        let cur = self.manual_focus(now);
        self.manual_focus = match (mode_is_hour, cur) {
            (true, ManualFocus::Until(_)) | (false, ManualFocus::Indefinite) => ManualFocus::Off,
            (true, _) => ManualFocus::Until(now + FOCUS_HOUR),
            (false, _) => ManualFocus::Indefinite,
        };
    }

    /// Set outright (the tray items toggle instead).
    pub fn set_focus(&mut self, pick: crate::features::FocusPick, now: Instant) {
        use crate::features::FocusPick;
        self.manual_focus = match pick {
            FocusPick::Hour => ManualFocus::Until(now + FOCUS_HOUR),
            FocusPick::Always => ManualFocus::Indefinite,
            FocusPick::Off => ManualFocus::Off,
        };
    }

    pub fn manual_focus(&mut self, now: Instant) -> ManualFocus {
        if let ManualFocus::Until(until) = self.manual_focus {
            if now >= until {
                self.manual_focus = ManualFocus::Off;
            }
        }
        self.manual_focus
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        self.fullscreen = on;
    }

    pub fn focus_active(&mut self, now: Instant) -> bool {
        self.fullscreen || !matches!(self.manual_focus(now), ManualFocus::Off)
    }

    pub fn pause(&mut self) {
        self.last_resume = None;
    }

    pub fn resume(&mut self, now: Instant) -> bool {
        if let Some(prev) = self.last_resume {
            if now.saturating_duration_since(prev) < WAKE_DEDUP {
                return false;
            }
        }
        self.last_resume = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leave_close_after_visit_and_editing_resets_away() {
        let t0 = Instant::now();
        let mut b = Behavior::new();
        b.opened(OpenReason::Peek, t0);

        // Unvisited non-Wake does not auto-close.
        assert!(!b.tick(t0 + Duration::from_secs(10), false, false, false));

        // Visit inside, then leave.
        assert!(!b.tick(t0 + Duration::from_secs(11), true, false, false));
        let leave = t0 + Duration::from_secs(12);
        assert!(!b.tick(leave, false, false, false));
        assert!(!b.tick(leave + Duration::from_millis(1499), false, false, false));

        // Editing resets away timer.
        assert!(!b.tick(leave + Duration::from_millis(1499), false, false, true));
        let after_edit = leave + Duration::from_secs(5);
        assert!(!b.tick(after_edit, false, false, false));
        assert!(b.tick(after_edit + LEAVE_CLOSE, false, false, false));
    }

    #[test]
    fn pinned_and_outside_click_rules() {
        let t0 = Instant::now();
        let mut b = Behavior::new();
        b.opened(OpenReason::Click, t0);

        assert!(b.close_on_blur(false));
        assert!(!b.close_on_blur(true));
        assert!(b.close_on_escape());
        assert!(b.tick(t0, false, true, false));
        assert!(!b.tick(t0, true, true, false));

        b.toggle_pin();
        assert!(b.pinned());
        assert!(!b.close_on_blur(false));
        assert!(!b.close_on_escape());
        assert!(!b.tick(t0, false, true, false));

        b.closed();
        assert!(!b.pinned());
    }

    #[test]
    fn wake_timer_pauses_on_editing_and_switches_after_visit() {
        let t0 = Instant::now();
        let mut b = Behavior::new();
        b.opened(OpenReason::Wake, t0);

        assert!(!b.tick(t0 + Duration::from_secs(5), false, false, false));
        // Pause while editing for 20s; elapsed remains 5s.
        assert!(!b.tick(t0 + Duration::from_secs(10), false, false, true));
        assert!(!b.tick(t0 + Duration::from_secs(25), false, false, true));
        // Resume at t0 + 25s.
        assert!(!b.tick(t0 + Duration::from_secs(25), false, false, false));
        assert!(!b.tick(t0 + Duration::from_secs(34), false, false, false));
        assert!(b.tick(t0 + Duration::from_secs(35), false, false, false));

        // Visiting switches to LEAVE_CLOSE behavior.
        b.opened(OpenReason::Wake, t0);
        assert!(!b.tick(t0 + Duration::from_secs(1), true, false, false));
        assert!(!b.tick(t0 + Duration::from_secs(2), false, false, false));
        assert!(b.tick(t0 + Duration::from_secs(2) + LEAVE_CLOSE, false, false, false));
    }

    #[test]
    fn hover_peek_fires_once_and_respects_focus() {
        let t0 = Instant::now();
        let mut b = Behavior::new();
        b.hover_notch(t0);
        // Repeated hover does not reset start time.
        b.hover_notch(t0 + Duration::from_millis(200));
        assert!(!b.peek_due(t0 + Duration::from_millis(299)));
        assert!(b.peek_due(t0 + HOVER_PEEK));
        assert!(!b.peek_due(t0 + HOVER_PEEK + Duration::from_millis(50)));

        b.hover_notch(t0 + Duration::from_secs(1));
        b.leave_notch();
        assert!(!b.peek_due(t0 + Duration::from_secs(2)));

        b.set_fullscreen(true);
        b.hover_notch(t0 + Duration::from_secs(3));
        assert!(!b.peek_due(t0 + Duration::from_secs(4)));

        // Opened cancels pending peek.
        b.set_fullscreen(false);
        b.hover_notch(t0 + Duration::from_secs(5));
        b.opened(OpenReason::Click, t0 + Duration::from_secs(5));
        assert!(!b.peek_due(t0 + Duration::from_secs(6)));
    }

    #[test]
    fn manual_focus_and_expiry() {
        let t0 = Instant::now();
        let mut b = Behavior::new();
        assert_eq!(b.manual_focus(t0), ManualFocus::Off);
        assert!(!b.focus_active(t0));

        b.toggle_manual_focus(true, t0);
        assert_eq!(b.manual_focus(t0), ManualFocus::Until(t0 + FOCUS_HOUR));
        assert!(b.focus_active(t0));

        // Toggling same mode turns it off.
        b.toggle_manual_focus(true, t0);
        assert_eq!(b.manual_focus(t0), ManualFocus::Off);

        // Switching mode directly to Indefinite and back to Off.
        b.toggle_manual_focus(true, t0);
        b.toggle_manual_focus(false, t0);
        assert_eq!(b.manual_focus(t0), ManualFocus::Indefinite);
        b.toggle_manual_focus(false, t0);
        assert_eq!(b.manual_focus(t0), ManualFocus::Off);

        // Expired Until becomes Off.
        b.toggle_manual_focus(true, t0);
        assert_eq!(b.manual_focus(t0 + FOCUS_HOUR), ManualFocus::Off);
        assert!(!b.focus_active(t0 + FOCUS_HOUR));
    }

    #[test]
    fn resume_dedup_and_pause() {
        let t0 = Instant::now();
        let mut b = Behavior::new();
        assert!(b.resume(t0));
        assert!(!b.resume(t0 + Duration::from_millis(1999)));
        assert!(b.resume(t0 + WAKE_DEDUP));
        b.pause();
        assert!(b.resume(t0 + WAKE_DEDUP + Duration::from_millis(100)));
    }
}
