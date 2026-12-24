//! The reminder card that grows out of the closed notch: hover opens it, a click pins it.

use std::time::{Duration, Instant};

const ENTER: Duration = Duration::from_millis(250);
const LEAVE: Duration = Duration::from_millis(280);
const GROW: f32 = 0.18;
/// A click this soon after the card was put away is the tail of a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Peek {
    pub open: bool,
    pinned: bool,
    /// Put away: hovering does nothing until the pointer has left.
    held: bool,
    dismissed: Option<Instant>,
    over: Option<Instant>,
    away: Option<Instant>,
    /// 0 = the tab, 1 = the whole card.
    t: f32,
    last: Option<Instant>,
}

impl Peek {
    /// Called while the pointer is watched; `over` = it is on the tab or the card.
    /// `hover_opens` is false in focus mode: then only a click opens the card.
    pub fn tick(&mut self, now: Instant, over: bool, hover_opens: bool) {
        if over {
            self.away = None;
            if !self.open && (self.held || !hover_opens) {
                self.over = None;
            } else if !self.open && now.saturating_duration_since(*self.over.get_or_insert(now)) >= ENTER {
                self.open = true;
            }
        } else {
            self.left();
            self.over = None;
            if self.open && !self.pinned && now.saturating_duration_since(*self.away.get_or_insert(now)) >= LEAVE {
                self.close();
            }
        }
    }

    /// Put away by Esc or by one of its buttons.
    pub fn dismiss(&mut self, now: Instant) {
        self.close();
        (self.held, self.dismissed) = (true, Some(now));
    }

    /// The pointer is no longer on the notch.
    pub fn left(&mut self) {
        self.held = false;
    }

    pub fn pin(&mut self, now: Instant) {
        if self.dismissed.is_none_or(|at| now.saturating_duration_since(at) >= DOUBLE_CLICK) {
            (self.open, self.pinned, self.away) = (true, true, None);
        }
    }

    /// A press anywhere on screen; `over` = it landed on the tab or the card.
    pub fn press(&mut self, over: bool) {
        if self.pinned && !over {
            self.close();
        }
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn close(&mut self) {
        (self.open, self.pinned, self.over, self.away) = (false, false, None, None);
    }

    /// Gone at once: the panel or the capture bar took over, or nothing is left to remind.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn target(&self) -> f32 {
        if self.open { 1.0 } else { 0.0 }
    }

    pub fn moving(&self) -> bool {
        self.t != self.target()
    }

    /// The card takes (or still takes) more room than the tab.
    pub fn wide(&self) -> bool {
        self.open || self.t > 0.0
    }

    /// Nothing left to watch or draw.
    pub fn idle(&self) -> bool {
        !self.wide() && self.over.is_none()
    }

    /// Advance the growth and return it, eased.
    pub fn step(&mut self, now: Instant, animate: bool) -> f32 {
        // the first frame of a move counts as one frame, not the time spent at rest
        let dt = self.last.map_or(0.016, |l| now.saturating_duration_since(l).as_secs_f32().min(0.05));
        if !animate {
            self.t = self.target();
        } else if self.open {
            self.t = (self.t + dt / GROW).min(1.0);
        } else {
            self.t = (self.t - dt / GROW).max(0.0);
        }
        self.last = self.moving().then_some(now);
        1.0 - (1.0 - self.t).powi(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_mode_opens_on_a_click_only() {
        let mut p = Peek::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        p.tick(ms(0), true, false);
        p.tick(ms(900), true, false);
        assert!(!p.open);
        p.pin(ms(900));
        p.tick(ms(1000), true, false);
        assert!(p.open);
    }

    #[test]
    fn put_away_stays_away_until_the_pointer_leaves() {
        let mut p = Peek::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        p.tick(ms(0), true, true);
        p.tick(ms(250), true, true);
        p.dismiss(ms(300));
        p.tick(ms(400), true, true);
        p.tick(ms(2000), true, true);
        assert!(!p.open);
        p.tick(ms(2100), false, true);
        p.tick(ms(2200), true, true);
        p.tick(ms(2450), true, true);
        assert!(p.open);
    }

    #[test]
    fn the_second_half_of_a_double_click_does_not_reopen() {
        let mut p = Peek::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        p.pin(ms(0));
        p.dismiss(ms(1000));
        p.pin(ms(1200));
        assert!(!p.open);
        p.pin(ms(1700));
        assert!(p.open);
    }

    #[test]
    fn hover_waits_leave_waits_pin_stays() {
        let mut p = Peek::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        p.tick(ms(0), true, true);
        p.tick(ms(200), true, true);
        assert!(!p.open);
        p.tick(ms(250), true, true);
        assert!(p.open);
        p.tick(ms(300), false, true);
        p.tick(ms(500), false, true);
        assert!(p.open);
        p.tick(ms(580), false, true);
        assert!(!p.open);
        p.pin(ms(580));
        p.tick(ms(600), false, true);
        p.tick(ms(5000), false, true);
        assert!(p.open);
        p.close();
        assert!(!p.open && !p.pinned());
    }

    #[test]
    fn a_press_outside_closes_a_pinned_card_only() {
        let mut p = Peek::default();
        let at = Instant::now();
        p.pin(at);
        p.press(true);
        assert!(p.open);
        p.press(false);
        assert!(!p.open && !p.pinned());
        p.tick(at, true, true);
        p.tick(at + ENTER, true, true);
        p.press(false);
        assert!(p.open);
    }
}
