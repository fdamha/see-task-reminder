//! When deadline reminders may sound: not while locked, asleep, waiting for a sync, in focus or mid-pick.

use std::time::{Duration, Instant};

/// The longest reminders wait for a sync before going by the list on this laptop.
pub const SETTLE_LIMIT: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Gate {
    away: bool,
    locked: bool,
    waiting: Option<Instant>,
    /// The "N tugas terbuka" note after a wake is still to be said.
    wake_due: bool,
}

impl Gate {
    pub fn starting(now: Instant) -> Self {
        Self { waiting: Some(now + SETTLE_LIMIT), ..Self::default() }
    }

    pub fn sleep(&mut self) {
        self.away = true;
    }

    pub fn lock(&mut self) {
        self.locked = true;
    }

    pub fn resume(&mut self) {
        self.away = false;
    }

    /// Unlocking proves the laptop is awake too: the resume message may never come.
    pub fn unlock(&mut self) {
        (self.locked, self.away) = (false, false);
    }

    /// Just woken: say it once the list has been synced again.
    pub fn woke(&mut self, now: Instant) {
        (self.waiting, self.wake_due) = (Some(now + SETTLE_LIMIT), true);
    }

    /// Someone can be looking: not locked, not asleep.
    pub fn here(&self) -> bool {
        !self.away && !self.locked
    }

    pub fn synced(&mut self) {
        self.waiting = None;
    }

    /// `picking` = an overlay such as the calendar is open: its in-between values must not sound.
    pub fn ready(&self, now: Instant, picking: bool) -> bool {
        !(picking || self.waiting.is_some_and(|until| now < until) || self.away || self.locked)
    }

    /// `true` once: the plain "tasks open" note is due. `said` = a reminder already spoke.
    pub fn take_wake(&mut self, said: bool, focus: bool) -> bool {
        !focus && std::mem::take(&mut self.wake_due) && !said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_also_ends_a_sleep_whose_resume_never_came() {
        let mut g = Gate::default();
        g.sleep();
        g.lock();
        g.unlock();
        assert!(g.ready(Instant::now(), false));
    }

    #[test]
    fn nothing_sounds_while_picking() {
        assert!(!Gate::default().ready(Instant::now(), true));
    }

    #[test]
    fn wake_note_waits_out_focus_mode() {
        let mut g = Gate::default();
        g.woke(Instant::now());
        assert!(!g.take_wake(false, true));
        assert!(g.take_wake(false, false));
        assert!(!g.take_wake(false, false));
    }

    #[test]
    fn waits_for_the_sync_but_not_forever() {
        let now = Instant::now();
        let g = Gate::starting(now);
        assert!(!g.ready(now, false));
        assert!(g.ready(now + SETTLE_LIMIT, false));
    }
}
