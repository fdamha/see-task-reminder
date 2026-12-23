//! The reminder card that grows out of the closed notch: hover opens it, a click pins it.

use std::time::{Duration, Instant};

const ENTER: Duration = Duration::from_millis(250);
const LEAVE: Duration = Duration::from_millis(280);
const GROW: f32 = 0.18;

#[derive(Default)]
pub struct Peek {
    pub open: bool,
    pinned: bool,
    over: Option<Instant>,
    away: Option<Instant>,
    /// 0 = the tab, 1 = the whole card.
    t: f32,
    last: Option<Instant>,
}

impl Peek {
    /// Called while the pointer is watched; `over` = it is on the tab or the card.
    pub fn tick(&mut self, now: Instant, over: bool) {
        if over {
            self.away = None;
            if !self.open && now.saturating_duration_since(*self.over.get_or_insert(now)) >= ENTER {
                self.open = true;
            }
        } else {
            self.over = None;
            if self.open && !self.pinned && now.saturating_duration_since(*self.away.get_or_insert(now)) >= LEAVE {
                self.close();
            }
        }
    }

    pub fn pin(&mut self) {
        (self.open, self.pinned, self.away) = (true, true, None);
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
    fn hover_waits_leave_waits_pin_stays() {
        let mut p = Peek::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        p.tick(ms(0), true);
        p.tick(ms(200), true);
        assert!(!p.open);
        p.tick(ms(250), true);
        assert!(p.open);
        p.tick(ms(300), false);
        p.tick(ms(500), false);
        assert!(p.open);
        p.tick(ms(580), false);
        assert!(!p.open);
        p.pin();
        p.tick(ms(600), false);
        p.tick(ms(5000), false);
        assert!(p.open);
        p.close();
        assert!(!p.open && !p.pinned());
    }
}
