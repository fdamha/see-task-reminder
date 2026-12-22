//! Time-based open/close progress. 0.0 = closed, 1.0 = open.
use std::time::{Duration, Instant};

const OPEN_DURATION_SECS: f32 = 0.23;
const CLOSE_DURATION_SECS: f32 = 0.18;
// Underdamped spring: zeta=0.8 (~1.5% overshoot), omega=32 rad/s (peak ~0.164 s, snap jump < 0.005).
const SPRING_Z: f32 = 0.8;
const SPRING_W: f32 = 32.0;

pub struct Anim {
    open: bool,
    running: bool,
    enabled: bool,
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
            enabled: true,
            start_value: 0.0,
            start_time: Instant::now(),
            duration: Duration::from_secs_f32(OPEN_DURATION_SECS),
            value: 0.0,
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    /// Flip the target; reversing mid-flight continues from the current value.
    pub fn toggle(&mut self, now: Instant) {
        if self.running {
            let (cur, _) = self.eval(now);
            self.value = cur;
        }
        self.open = !self.open;
        if !self.enabled {
            self.start_value = self.value;
            self.start_time = now;
            self.duration = Duration::ZERO;
            self.running = true;
            return;
        }
        let target = if self.open { 1.0 } else { 0.0 };
        let dist = (target - self.value).abs();
        if dist <= f32::EPSILON {
            self.value = target;
            self.running = false;
            return;
        }
        self.start_value = self.value;
        self.start_time = now;
        // Full spring duration when opening; scale closing by remaining travel.
        self.duration = if self.open {
            Duration::from_secs_f32(OPEN_DURATION_SECS)
        } else {
            Duration::from_secs_f32(CLOSE_DURATION_SECS * dist.min(1.0))
        };
        self.running = true;
    }

    /// Closed at once, no transition.
    pub fn snap_closed(&mut self) {
        self.open = false;
        self.running = false;
        self.value = 0.0;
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
        if !self.enabled {
            return (target, true);
        }
        let denom = self.duration.as_secs_f32();
        if denom <= 0.0 {
            return (target, true);
        }
        let elapsed = now.saturating_duration_since(self.start_time).as_secs_f32();
        if elapsed >= denom {
            return (target, true);
        }
        if self.open {
            let wd = SPRING_W * (1.0 - SPRING_Z * SPRING_Z).sqrt();
            let decay = (-SPRING_Z * SPRING_W * elapsed).exp();
            let x = 1.0 - decay * ((wd * elapsed).cos() + (SPRING_Z * SPRING_W / wd) * (wd * elapsed).sin());
            (self.start_value + (1.0 - self.start_value) * x, false)
        } else {
            let t = (elapsed / denom).clamp(0.0, 1.0);
            // ease-in: the panel visibly starts to leave (ease-out looked like it just vanished)
            let eased = t * t;
            ((self.start_value + (target - self.start_value) * eased).max(0.0), false)
        }
    }
}

/// Scroll that eases toward its target, independent of the frame rate.
#[derive(Default)]
pub struct Smooth {
    pub pos: f32,
    target: f32,
    last: Option<Instant>,
}

const SMOOTH_TAU: f32 = 0.055;

impl Smooth {
    /// Move the target by `delta` within 0..=max; repeated wheel notches add up.
    pub fn add(&mut self, delta: f32, max: f32) {
        self.to((self.target + delta).clamp(0.0, max.max(0.0)));
    }

    /// Ease toward `target`.
    pub fn to(&mut self, target: f32) {
        self.target = target;
    }

    /// Jump there at once.
    pub fn snap(&mut self, v: f32) {
        self.pos = v;
        self.target = v;
        self.last = None;
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    /// True while more frames are needed.
    pub fn moving(&self) -> bool {
        self.pos != self.target
    }

    /// Advance to `now` and return the position to draw.
    pub fn step(&mut self, now: Instant) -> f32 {
        if self.moving() {
            let dt = self.last.map_or(0.016, |l| now.saturating_duration_since(l).as_secs_f32().min(0.032));
            self.pos += (self.target - self.pos) * (1.0 - (-dt / SMOOTH_TAU).exp());
            if (self.target - self.pos).abs() < 0.3 {
                self.pos = self.target;
            }
            self.last = self.moving().then_some(now);
        }
        self.pos
    }
}

/// 1 - (1-t)^3, for t in 0..=1.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

const HEIGHT_SECS: f32 = 0.18;

/// Panel height that glides to a new value in 180 ms.
#[derive(Default)]
pub struct HeightAnim {
    from: f32,
    to: f32,
    value: f32,
    start: Option<Instant>,
}

impl HeightAnim {
    pub fn reset(&mut self, v: f32) {
        (self.from, self.to, self.value, self.start) = (v, v, v, None);
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn running(&self) -> bool {
        self.start.is_some()
    }

    /// Changes below 4 DIPs are ignored.
    pub fn set(&mut self, to: f32, now: Instant, instant: bool) {
        if instant {
            self.reset(to);
        } else if (to - self.to).abs() >= 4.0 {
            (self.from, self.to, self.start) = (self.value, to, Some(now));
        }
    }

    pub fn tick(&mut self, now: Instant) -> f32 {
        if let Some(start) = self.start {
            let t = now.saturating_duration_since(start).as_secs_f32() / HEIGHT_SECS;
            self.value = self.from + (self.to - self.from) * ease_out(t);
            if t >= 1.0 {
                self.reset(self.to);
            }
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_overshoots_within_bounds_and_snaps_to_one() {
        let mut a = Anim::new();
        let t0 = Instant::now();
        a.toggle(t0);
        let mut max_v = 0.0f32;
        let mut last_v = 0.0f32;
        for ms in 1..230 {
            let (v, done) = a.tick(t0 + Duration::from_millis(ms));
            assert!(!done);
            max_v = max_v.max(v);
            last_v = v;
        }
        assert!(max_v > 1.0 && max_v <= 1.02, "max_v={max_v}");
        assert!((1.0 - last_v).abs() < 0.005, "snap jump={}", (1.0 - last_v).abs());
        assert_eq!(a.tick(t0 + Duration::from_millis(230)), (1.0, true));
        assert!(!a.is_running());
    }

    #[test]
    fn close_is_monotonic_non_negative_and_finishes_at_180ms() {
        let mut a = Anim::new();
        let t0 = Instant::now();
        a.toggle(t0);
        let t1 = t0 + Duration::from_millis(250);
        assert_eq!(a.tick(t1), (1.0, true));

        a.toggle(t1);
        let mut prev = 1.0f32;
        for ms in 1..180 {
            let (v, done) = a.tick(t1 + Duration::from_millis(ms));
            assert!(!done);
            assert!(v >= 0.0 && v <= prev, "v={v}, prev={prev}");
            prev = v;
        }
        assert_eq!(a.tick(t1 + Duration::from_millis(180)), (0.0, true));
        assert!(!a.is_running());
    }

    #[test]
    fn reversing_mid_flight_does_not_jump_both_ways() {
        let mut a = Anim::new();
        let t0 = Instant::now();
        // open -> close
        a.toggle(t0);
        let t1 = t0 + Duration::from_millis(100);
        let (before_close, done) = a.tick(t1);
        assert!(!done && before_close > 0.0);
        a.toggle(t1);
        assert!((a.tick(t1).0 - before_close).abs() < 1e-4);

        // close -> open
        let t2 = t1 + Duration::from_millis(60);
        let (before_open, done) = a.tick(t2);
        assert!(!done && before_open > 0.0 && before_open < before_close);
        a.toggle(t2);
        assert!((a.tick(t2).0 - before_open).abs() < 1e-4);
        assert_eq!(a.tick(t2 + Duration::from_secs(1)), (1.0, true));
        assert!(!a.is_running());
    }

    #[test]
    fn disabled_finishes_on_first_tick() {
        let mut a = Anim::new();
        let t0 = Instant::now();
        a.set_enabled(false);
        a.toggle(t0);
        assert!(a.is_running());
        assert_eq!(a.tick(t0), (1.0, true));
        assert!(!a.is_running());

        // disabling mid-flight also finishes on the next tick
        a.set_enabled(true);
        a.toggle(t0);
        let t1 = t0 + Duration::from_millis(50);
        let (_, done) = a.tick(t1);
        assert!(!done);
        a.set_enabled(false);
        assert_eq!(a.tick(t1), (0.0, true));
        assert!(!a.is_running());
    }

    #[test]
    fn smooth_and_height_reach_their_targets() {
        let t0 = Instant::now();
        let mut s = Smooth::default();
        s.add(100.0, 60.0);
        assert!(s.step(t0) > 0.0 && s.moving());
        for i in 1..60 {
            s.step(t0 + Duration::from_millis(16 * i));
        }
        assert_eq!((s.pos, s.moving()), (60.0, false));
        let mut h = HeightAnim::default();
        h.reset(700.0);
        h.set(702.0, t0, false);
        assert!(!h.running());
        h.set(400.0, t0, false);
        assert!(h.tick(t0 + Duration::from_millis(90)) < 700.0);
        assert_eq!((h.tick(t0 + Duration::from_millis(200)), h.running()), (400.0, false));
    }
}
