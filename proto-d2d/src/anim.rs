//! Time-based open/close progress. 0.0 = closed, 1.0 = open.
use std::time::{Duration, Instant};

const FULL_DURATION_SECS: f32 = 0.32;

pub struct Anim {
    open: bool,
    running: bool,
    start_value: f32,
    start_time: Instant,
    duration: Duration,
    value: f32,
}

impl Anim {
    pub fn new() -> Self {
        Self {
            open: false,
            running: false,
            start_value: 0.0,
            start_time: Instant::now(),
            duration: Duration::from_secs_f32(FULL_DURATION_SECS),
            value: 0.0,
        }
    }

    /// Flip the target; reversing mid-flight continues from the current value.
    pub fn toggle(&mut self, now: Instant) {
        if self.running {
            let (cur, _) = self.eval(now);
            self.value = cur;
        }
        self.open = !self.open;
        let target = if self.open { 1.0 } else { 0.0 };
        let dist = (target - self.value).abs();
        if dist <= f32::EPSILON {
            self.value = target;
            self.running = false;
            return;
        }
        self.start_value = self.value;
        self.start_time = now;
        // Scale duration by remaining travel so mid-flight reversals keep a steady feel.
        self.duration = Duration::from_secs_f32(FULL_DURATION_SECS * dist);
        self.running = true;
    }

    pub fn target_open(&self) -> bool {
        self.open
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// (eased value, true only on the call that completes the transition)
    pub fn tick(&mut self, now: Instant) -> (f32, bool) {
        if !self.running {
            return (self.value, false);
        }
        let (v, done) = self.eval(now);
        self.value = v;
        if done {
            self.running = false;
        }
        (v, done)
    }

    fn eval(&self, now: Instant) -> (f32, bool) {
        let target = if self.open { 1.0 } else { 0.0 };
        let denom = self.duration.as_secs_f32();
        if denom <= 0.0 {
            return (target, true);
        }
        let t = (now.saturating_duration_since(self.start_time).as_secs_f32() / denom).clamp(0.0, 1.0);
        if t >= 1.0 {
            return (target, true);
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        (self.start_value + (target - self.start_value) * eased, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversing_mid_flight_does_not_jump_and_finishes_closed() {
        let mut a = Anim::new();
        let t0 = Instant::now();
        a.toggle(t0);
        let t1 = t0 + Duration::from_millis(100);
        let (before, done) = a.tick(t1);
        assert!(!done && before > 0.0 && before < 1.0);
        a.toggle(t1);
        assert!((a.tick(t1).0 - before).abs() < 1e-4);
        assert_eq!(a.tick(t1 + Duration::from_secs(1)), (0.0, true));
        assert!(!a.is_running());
    }
}
