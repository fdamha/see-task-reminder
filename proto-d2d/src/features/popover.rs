//! Shared helpers for floating popovers: backdrop hit, popoverIn animation, placement, container box.

use std::time::{Duration, Instant};

use windows_numerics::Matrix3x2;

use crate::anim::ease_out;
use crate::features::Frame;
use crate::paint::{rgba, rrect};

pub const HIT_BACKDROP: u8 = 0;
const HIT_BOX: u8 = 1;
pub const EDGE: f32 = 8.0;
const RADIUS: f32 = 12.0;
const ANIM: Duration = Duration::from_millis(160);

pub fn animating(since: Instant) -> bool {
    since.elapsed() < ANIM
}

pub fn progress(since: Instant, animate: bool) -> f32 {
    if !animate {
        return 1.0;
    }
    ease_out((since.elapsed().as_secs_f32() / ANIM.as_secs_f32()).min(1.0))
}

/// Place a popover of size `(w, h)` near `(x, y)`, flipping above when needed and clamping to `bounds`.
pub fn place(x: f32, y: f32, w: f32, h: f32, bounds: [f32; 4], margin: f32) -> (f32, f32) {
    let [bl, bt, br, bb] = bounds;
    let min_x = bl + margin;
    let left = x.clamp(min_x, (br - margin - w).max(min_x));
    let min_y = bt + margin;
    let max_y = (bb - margin - h).max(min_y);
    let top = if h > bb - bt - 2.0 * margin {
        min_y
    } else if y + h > bb - margin {
        (y - h).clamp(min_y, max_y)
    } else {
        y.clamp(min_y, max_y)
    };
    (left, top)
}

/// Register the full-window backdrop hit and the popover box hit underneath items.
pub fn hit_frame(f: &mut Frame, rect: [f32; 4]) {
    f.hit(HIT_BACKDROP, 0, 0, [0.0, 0.0, 10_000.0, 10_000.0]);
    f.hit(HIT_BOX, 0, 0, rect);
}

pub fn draw_box(f: &Frame, rect: [f32; 4], alpha: f32) {
    let t = f.theme;
    let [l, top, r, b] = rect;
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(t.popover, alpha));
        f.dc.FillRoundedRectangle(&rrect(l, top, r, b, RADIUS), &f.brush);
        f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1 * alpha));
        f.dc.DrawRoundedRectangle(&rrect(l + 0.5, top + 0.5, r - 0.5, b - 0.5, RADIUS), &f.brush, 1.0, None);
    }
}

/// Apply popoverIn (-4 -> 0 DIP, scale 0.98 -> 1); pass the result to `end_anim`.
pub fn begin_anim(f: &Frame, rect: [f32; 4], progress: f32) -> Option<Matrix3x2> {
    if progress >= 1.0 {
        return None;
    }
    let [l, top, r, b] = rect;
    let s = 0.98 + 0.02 * progress;
    let local = Matrix3x2 {
        M11: s,
        M12: 0.0,
        M21: 0.0,
        M22: s,
        M31: (l + r) * 0.5 * (1.0 - s),
        M32: (top + b) * 0.5 * (1.0 - s) - 4.0 * (1.0 - progress),
    };
    let mut prev = Matrix3x2::default();
    // SAFETY: f.dc is valid inside BeginDraw/EndDraw.
    unsafe {
        f.dc.GetTransform(&mut prev);
        f.dc.SetTransform(&(local * prev));
    }
    Some(prev)
}

pub fn end_anim(f: &Frame, prev: Option<Matrix3x2>) {
    if let Some(prev) = prev {
        // SAFETY: restoring the exact transform saved by begin_anim.
        unsafe { f.dc.SetTransform(&prev) };
    }
}
