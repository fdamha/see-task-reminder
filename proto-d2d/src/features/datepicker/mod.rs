//! Calendar popover for one task's due date (webview: ProjectList.tsx date picker).

use std::time::{Duration as StdDuration, Instant};

use chrono::{Datelike, Duration, Months, NaiveDate};
use windows::core::Result;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::anim::ease_out;
use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit, Key};
use crate::paint::{draw_text, rect_f, rgba, rrect};
use crate::snooze;

const W: f32 = 232.0;
const PAD: f32 = 8.0;
const RADIUS: f32 = 12.0;
const EDGE: f32 = 8.0;
const CHIP_H: f32 = 18.0;
const NAV: f32 = 24.0;
const WEEKDAY_H: f32 = 14.0;
const CELL_H: f32 = 24.0;
const GAP: f32 = 2.0;
/// Everything above the day grid: padding, two chip rows, divider, month row, weekday row.
const GRID_TOP: f32 = PAD + CHIP_H * 2.0 + 4.0 + 8.0 + 9.0 + NAV + 6.0 + WEEKDAY_H + 4.0;
const ANIM: StdDuration = StdDuration::from_millis(160);
const SELECTED_BG: u32 = 0xf4d18c;

const HIT_BACKDROP: u8 = 0;
const HIT_BOX: u8 = 1;
const HIT_CHIP: u8 = 2;
const HIT_PREV: u8 = 3;
const HIT_NEXT: u8 = 4;
/// `a` = days from CE.
const HIT_DAY: u8 = 5;

const CHIPS: [&str; 5] = ["Hari ini", "Besok", "Senin", "+1 minggu", "Hapus tanggal"];
const WEEKDAYS: [&str; 7] = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
const MONTHS: [&str; 12] = [
    "Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November",
    "Desember",
];

struct Open {
    project_id: String,
    task_id: String,
    current: Option<NaiveDate>,
    /// Keyboard cursor; also decides the month shown. `None` until first draw or key (= current, else today).
    cursor: Option<NaiveDate>,
    keyboard: bool,
    at: (f32, f32),
    since: Instant,
}

#[derive(Default)]
pub struct DatePicker {
    open: Option<Open>,
}

fn parse(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// Whole Monday-first weeks covering the month of `day`.
fn month_grid(day: NaiveDate) -> Vec<NaiveDate> {
    let Some(first) = day.with_day(1) else { return Vec::new() };
    let lead = first.weekday().num_days_from_monday() as i64;
    let len = first
        .checked_add_months(Months::new(1))
        .map_or(31, |next| next.signed_duration_since(first).num_days());
    let cells = (lead + len + 6) / 7 * 7;
    (0..cells).map(|i| first + Duration::days(i - lead)).collect()
}

fn height(weeks: usize) -> f32 {
    GRID_TOP + weeks as f32 * (CELL_H + GAP) - GAP + PAD
}

impl DatePicker {
    fn pick(&mut self, due: Option<String>) -> Option<Action> {
        let o = self.open.take()?;
        Some(Action::SetDue { project_id: o.project_id, task_id: o.task_id, due })
    }

    fn cursor(&self, data: &Shared) -> Option<NaiveDate> {
        let o = self.open.as_ref()?;
        o.cursor.or(o.current).or_else(|| parse(&data.today))
    }
}

impl Feature for DatePicker {
    fn open_date(&mut self, project_id: String, task_id: String, current: Option<String>, x: f32, y: f32) {
        self.open = Some(Open {
            project_id,
            task_id,
            current: current.as_deref().and_then(parse),
            cursor: None,
            keyboard: false,
            at: (x, y),
            since: Instant::now(),
        });
    }

    fn modal(&self) -> bool {
        self.open.is_some()
    }

    fn holds_open(&self) -> bool {
        self.open.is_some()
    }

    fn animating(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.since.elapsed() < ANIM)
    }

    fn min_height(&self) -> f32 {
        // room for six weeks, so month navigation never resizes the panel
        if self.open.is_some() { height(6) + EDGE * 2.0 } else { 0.0 }
    }

    fn dismiss(&mut self) {
        self.open = None;
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let Some(cursor) = self.cursor(data) else { return Ok(()) };
        let Some(o) = self.open.as_ref() else { return Ok(()) };
        let t = f.theme;
        let days = month_grid(cursor);
        let h = height(days.len() / 7);
        let progress = if data.animate {
            ease_out((o.since.elapsed().as_secs_f32() / ANIM.as_secs_f32()).min(1.0))
        } else {
            1.0
        };

        // below the pointer, or above it when there is no room, always inside the panel
        let min_x = f.x0 - 10.0 + EDGE;
        let left = o.at.0.clamp(min_x, (f.x1 + 10.0 - EDGE - W).max(min_x));
        let y = if o.at.1 + h > data.panel_h - EDGE { o.at.1 - h } else { o.at.1 };
        let top = y.clamp(EDGE, (data.panel_h - EDGE - h).max(EDGE));
        let (right, bottom) = (left + W, top + h);

        f.hit(HIT_BACKDROP, 0, 0, [0.0, 0.0, 10_000.0, 10_000.0]);
        f.hit(HIT_BOX, 0, 0, [left, top, right, bottom]);
        let hover = f.hovered();

        let fmt = |f: &Frame, weight: DWRITE_FONT_WEIGHT, size: f32| {
            f.format(Face::Body, weight, size, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false, false)
        };
        let fmt_chip = fmt(f, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0)?;
        let fmt_month = fmt(f, DWRITE_FONT_WEIGHT_BOLD, 11.0)?;
        let fmt_week = fmt(f, DWRITE_FONT_WEIGHT_SEMI_BOLD, 9.5)?;
        let fmt_day = fmt(f, DWRITE_FONT_WEIGHT_REGULAR, 10.5)?;
        let fmt_sel = fmt(f, DWRITE_FONT_WEIGHT_BOLD, 10.5)?;

        // popoverIn: -4 -> 0, 0.98 -> 1; hit areas stay at the final position
        let mut prev = Matrix3x2::default();
        let s = 0.98 + 0.02 * progress;
        let local = Matrix3x2 {
            M11: s,
            M12: 0.0,
            M21: 0.0,
            M22: s,
            M31: (left + W * 0.5) * (1.0 - s),
            M32: (top + h * 0.5) * (1.0 - s) - 4.0 * (1.0 - progress),
        };
        // SAFETY: dc and brush are valid inside BeginDraw/EndDraw; the transform is restored below.
        unsafe {
            f.dc.GetTransform(&mut prev);
            f.dc.SetTransform(&(local * prev));
            f.brush.SetColor(&rgba(t.popover, progress));
            f.dc.FillRoundedRectangle(&rrect(left, top, right, bottom, RADIUS), &f.brush);
            f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1 * progress));
            f.dc.DrawRoundedRectangle(&rrect(left + 0.5, top + 0.5, right - 0.5, bottom - 0.5, RADIUS), &f.brush, 1.0, None);
        }

        let fill = |f: &Frame, r: [f32; 4], rad: f32, color: u32| {
            // SAFETY: as above.
            unsafe {
                f.brush.SetColor(&rgba(color, progress));
                f.dc.FillRoundedRectangle(&rrect(r[0], r[1], r[2], r[3], rad), &f.brush);
            }
        };
        let ring = |f: &Frame, r: [f32; 4], rad: f32, color: u32, width: f32| {
            let i = width * 0.5;
            // SAFETY: as above.
            unsafe {
                f.brush.SetColor(&rgba(color, progress));
                f.dc.DrawRoundedRectangle(&rrect(r[0] + i, r[1] + i, r[2] - i, r[3] - i, rad), &f.brush, width, None);
            }
        };
        let text = |f: &Frame, fm, s: &str, r: [f32; 4], color: u32| {
            draw_text(f.dc, &f.brush, fm, s, rect_f(r[0], r[1], r[2], r[3]), rgba(color, progress));
        };

        let (inner_l, inner_r) = (left + PAD, right - PAD);
        let inner_w = inner_r - inner_l;

        // chips: three on the first row, two on the second
        for (i, label) in CHIPS.iter().enumerate() {
            let (row, col, n) = if i < 3 { (0.0, i, 3.0) } else { (1.0, i - 3, 2.0) };
            let w = (inner_w - 4.0 * (n - 1.0)) / n;
            let x = inner_l + col as f32 * (w + 4.0);
            let y = top + PAD + row * (CHIP_H + 4.0);
            let r = [x, y, x + w, y + CHIP_H];
            f.hit(HIT_CHIP, i, 0, r);
            let hot = hover == Some((HIT_CHIP, i, 0));
            fill(f, r, CHIP_H * 0.5, if hot { t.surface_hover } else { t.surface_strong });
            text(f, &fmt_chip, label, r, t.ink);
        }

        let line_y = top + PAD + CHIP_H * 2.0 + 4.0 + 8.0;
        // SAFETY: as above.
        unsafe {
            f.brush.SetColor(&rgba(t.hairline.0, t.hairline.1 * progress));
            f.dc.DrawLine(Vector2 { X: inner_l, Y: line_y + 0.5 }, Vector2 { X: inner_r, Y: line_y + 0.5 }, &f.brush, 1.0, None);
        }

        let nav_y = line_y + 9.0;
        for (kind, x, dir, tip) in [
            (HIT_PREV, inner_l, -1.0, "Bulan sebelumnya"),
            (HIT_NEXT, inner_r - NAV, 1.0, "Bulan berikutnya"),
        ] {
            let r = [x, nav_y, x + NAV, nav_y + NAV];
            f.hit(kind, 0, 0, r);
            f.tip(tip);
            let hot = hover == Some((kind, 0, 0));
            fill(f, r, 8.0, if hot { t.surface_hover } else { t.surface_strong });
            let (cx, cy) = (x + NAV * 0.5, nav_y + NAV * 0.5);
            let point = Vector2 { X: cx + 2.0 * dir, Y: cy };
            // SAFETY: as above.
            unsafe {
                f.brush.SetColor(&rgba(t.ink, progress));
                f.dc.DrawLine(Vector2 { X: cx - 2.0 * dir, Y: cy - 4.0 }, point, &f.brush, 1.6, None);
                f.dc.DrawLine(point, Vector2 { X: cx - 2.0 * dir, Y: cy + 4.0 }, &f.brush, 1.6, None);
            }
        }
        let title = format!("{} {}", MONTHS[cursor.month0() as usize], cursor.year());
        text(f, &fmt_month, &title, [inner_l + NAV, nav_y, inner_r - NAV, nav_y + NAV], t.ink);

        let col_w = (inner_w - GAP * 6.0) / 7.0;
        let week_y = nav_y + NAV + 6.0;
        for (i, name) in WEEKDAYS.iter().enumerate() {
            let x = inner_l + i as f32 * (col_w + GAP);
            text(f, &fmt_week, name, [x, week_y, x + col_w, week_y + WEEKDAY_H], t.muted);
        }

        let today = parse(&data.today);
        for (i, &day) in days.iter().enumerate() {
            let x = inner_l + (i % 7) as f32 * (col_w + GAP);
            let y = top + GRID_TOP + (i / 7) as f32 * (CELL_H + GAP);
            let r = [x, y, x + col_w, y + CELL_H];
            let a = day.num_days_from_ce() as usize;
            f.hit(HIT_DAY, a, 0, r);
            let selected = o.current == Some(day);
            if selected {
                fill(f, r, 6.0, SELECTED_BG);
            } else if hover == Some((HIT_DAY, a, 0)) {
                fill(f, r, 6.0, t.surface_hover);
            }
            if !selected && today == Some(day) {
                ring(f, r, 6.0, t.st_warn, 1.0);
            }
            if o.keyboard && cursor == day {
                ring(f, r, 6.0, t.ink, 2.0);
            }
            let color = if selected {
                t.on_card
            } else if day.month() == cursor.month() {
                t.ink
            } else {
                t.muted_2
            };
            text(f, if selected { &fmt_sel } else { &fmt_day }, &day.day().to_string(), r, color);
        }

        // SAFETY: restoring the transform saved above.
        unsafe { f.dc.SetTransform(&prev) };
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_BACKDROP => self.dismiss(),
            HIT_PREV | HIT_NEXT => {
                let c = self.cursor(data)?;
                let next = if hit.kind == HIT_PREV {
                    c.checked_sub_months(Months::new(1))
                } else {
                    c.checked_add_months(Months::new(1))
                };
                self.open.as_mut()?.cursor = next;
            }
            HIT_DAY => {
                let day = NaiveDate::from_num_days_from_ce_opt(hit.a as i32)?;
                return self.pick(Some(day.format("%Y-%m-%d").to_string()));
            }
            HIT_CHIP => {
                let due = match hit.a {
                    0 => Some(snooze::due_date(snooze::Choice::Today, &data.today)?),
                    1 => Some(snooze::due_date(snooze::Choice::Tomorrow, &data.today)?),
                    2 => Some(snooze::due_date(snooze::Choice::NextMonday, &data.today)?),
                    3 => Some((parse(&data.today)? + Duration::days(7)).format("%Y-%m-%d").to_string()),
                    _ => None,
                };
                return self.pick(due);
            }
            _ => {}
        }
        None
    }

    fn context(&mut self, hit: Hit, _data: &Shared) -> Option<Action> {
        if hit.kind == HIT_BACKDROP {
            self.dismiss();
        }
        None
    }

    fn wheel(&mut self, _y: f32, _notches: f32, _horizontal: bool) -> Option<bool> {
        self.open.is_some().then_some(false)
    }

    fn key(&mut self, key: Key, data: &Shared) -> Option<Option<Action>> {
        let cursor = self.cursor(data);
        let o = self.open.as_mut()?;
        let step = match key {
            Key::Escape => {
                self.dismiss();
                return Some(None);
            }
            Key::Enter | Key::Space => {
                return Some(cursor.and_then(|d| self.pick(Some(d.format("%Y-%m-%d").to_string()))));
            }
            Key::Left => -1,
            Key::Right => 1,
            Key::Up => -7,
            Key::Down => 7,
            Key::Delete => return Some(None),
        };
        o.cursor = cursor.map(|d| d + Duration::days(step));
        o.keyboard = true;
        Some(None)
    }

    fn char_input(&mut self, _c: char, _data: &Shared) -> Option<Option<Action>> {
        self.open.is_some().then_some(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid() {
        let d = |s| parse(s).unwrap();
        // December 2026 starts on a Tuesday
        let g = month_grid(d("2026-12-22"));
        assert_eq!((g.len(), g[0], g[34]), (35, d("2026-11-30"), d("2027-01-03")));
        // February 2027 starts on a Monday and fills exactly four weeks
        let g = month_grid(d("2027-02-10"));
        assert_eq!((g.len(), g[0], g[27]), (28, d("2027-02-01"), d("2027-02-28")));
        // August 2026 starts on a Saturday and needs six weeks
        assert_eq!(month_grid(d("2026-08-01")).len(), 42);
    }
}
