//! Panel header (StatusBar): date badge, done-today chip, sync status, and pin/sync/settings/close buttons.

use std::time::Instant;

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::data::Shared;
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, measure_text, mix_hex, rect_f, rgba, rrect, CARD_R, GAP};
use crate::theme::Theme;

const HEADER_H: f32 = 36.0;
const BTN_SIZE: f32 = 26.0;
const BTN_GAP: f32 = 3.0;
const BTN_R: f32 = BTN_SIZE * 0.5;
const BTN_ICON: f32 = 13.0;
const HIT_SYNC: u8 = 0;
const HIT_PIN: u8 = 1;
const HIT_CLOSE: u8 = 2;
const HIT_SETTINGS: u8 = 3;

const SHORT_DAYS: [&str; 7] = ["MIN", "SEN", "SEL", "RAB", "KAM", "JUM", "SAB"];
const SHORT_MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MEI", "JUN", "JUL", "AGU", "SEP", "OKT", "NOV", "DES",
];

#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp: *mut SystemTime);
}

fn today_badge() -> String {
    let mut st = SystemTime {
        year: 0,
        month: 1,
        day_of_week: 0,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        ms: 0,
    };
    // SAFETY: st is a valid writable stack struct matching Win32 SYSTEMTIME.
    unsafe { GetLocalTime(&mut st) };
    let d = SHORT_DAYS.get(st.day_of_week as usize).copied().unwrap_or("");
    let m = SHORT_MONTHS
        .get(st.month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("");
    format!("{d} {} {m}", st.day)
}

fn status_icon_color(status: &str, t: &Theme) -> (Icon, u32) {
    let s = status.to_ascii_lowercase();
    if s.contains("gagal") {
        (Icon::Warning, t.st_stuck)
    } else if s.contains("offline") {
        (Icon::Offline, t.st_warn)
    } else if s.contains("antrean") {
        (Icon::Queue, t.st_warn)
    } else if s.contains("menyinkron") || s.contains("...") {
        (Icon::Refresh, t.st_info)
    } else if s.contains("tersinkron") {
        (Icon::Synced, t.st_ok)
    } else {
        (Icon::Idle, t.muted)
    }
}

#[derive(Default)]
pub struct Header {
    /// When the sync icon started spinning; `None` while not syncing.
    spin_start: Option<Instant>,
}

impl Feature for Header {
    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        let t = f.theme;
        let hy = f.top;
        let x0 = f.x0;
        let x1 = f.x1;
        let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let ctr = DWRITE_TEXT_ALIGNMENT_CENTER;

        let fmt_date = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, lead, mid, false, false)?;
        let fmt_status = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, lead, mid, false, true)?;
        let fmt_chip = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, ctr, mid, false, false)?;

        let right_w = 4.0 + 4.0 * (BTN_SIZE + BTN_GAP) + 1.0; // 121
        let right_x = x1 - right_w;
        let left_w = right_x - GAP - x0;

        let left_box = rrect(x0, hy, x0 + left_w, hy + HEADER_H, CARD_R);
        let right_box = rrect(right_x, hy, x1, hy + HEADER_H, CARD_R);
        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&left_box, &f.brush);
            f.dc.FillRoundedRectangle(&right_box, &f.brush);
        }

        // Date label.
        let date_str = today_badge();
        let (_, date_w, _) = measure_text(f.dw, &fmt_date, &date_str, 120.0)?;
        let date_x = x0 + 10.0;
        draw_text(
            f.dc,
            &f.brush,
            &fmt_date,
            &date_str,
            rect_f(date_x, hy, date_x + date_w + 2.0, hy + HEADER_H),
            rgba(t.ink, 1.0),
        );

        // Done-today chip "✓ N" at right edge of left box.
        let chip_str = format!("✓ {}", data.done_today);
        let (_, chip_tw, _) = measure_text(f.dw, &fmt_chip, &chip_str, 64.0)?;
        let chip_w = chip_tw + 12.0;
        let chip_x1 = x0 + left_w - 8.0;
        let chip_x0 = chip_x1 - chip_w;
        let chip_rr = rrect(chip_x0, hy + 8.0, chip_x1, hy + HEADER_H - 8.0, 10.0);
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.surface_strong, 1.0));
            f.dc.FillRoundedRectangle(&chip_rr, &f.brush);
        }
        draw_text(
            f.dc,
            &f.brush,
            &fmt_chip,
            &chip_str,
            rect_f(chip_x0, hy + 8.0, chip_x1, hy + HEADER_H - 8.0),
            rgba(t.st_ok, 1.0),
        );

        // Status icon + data.status text (clickable Sync).
        let (st_icon, st_color) = status_icon_color(&data.status, t);
        let st_x = date_x + date_w + 8.0;
        let st_max_x = chip_x0 - 6.0;
        let syncing = data.animate && data.status.contains("Menyinkron");
        self.spin_start = if syncing { self.spin_start.or_else(|| Some(Instant::now())) } else { None };
        if st_max_x > st_x + 14.0 {
            // SAFETY: f.brush is valid.
            unsafe { f.brush.SetColor(&rgba(st_color, 1.0)) };
            // Sync spin: one turn per 900 ms around the icon centre, composed with the panel transform.
            let mut prev = Matrix3x2::default();
            if let Some(s) = self.spin_start {
                let deg = s.elapsed().as_secs_f32() * 1000.0 % 900.0 / 900.0 * 360.0;
                let center = Vector2 { X: st_x + 7.0, Y: hy + HEADER_H * 0.5 };
                // SAFETY: f.dc is valid inside BeginDraw/EndDraw.
                unsafe {
                    f.dc.GetTransform(&mut prev);
                    f.dc.SetTransform(&(Matrix3x2::rotation_around(deg, center) * prev));
                }
            }
            icons::draw(f.dc, &f.brush, st_icon, st_x, hy + (HEADER_H - 14.0) * 0.5, 14.0);
            if self.spin_start.is_some() {
                // SAFETY: f.dc is valid.
                unsafe { f.dc.SetTransform(&prev) };
            }
            if !data.status.is_empty() && st_max_x > st_x + 22.0 {
                draw_text(
                    f.dc,
                    &f.brush,
                    &fmt_status,
                    &data.status,
                    rect_f(st_x + 18.0, hy, st_max_x, hy + HEADER_H),
                    rgba(st_color, 1.0),
                );
            }
        }

        // Right buttons: Pin, Refresh (Sync), Settings & Close.
        let btn_y = hy + (HEADER_H - BTN_SIZE) * 0.5;
        let icon_off = (BTN_SIZE - BTN_ICON) * 0.5;
        let pin_x = right_x + 4.0;
        let sync_x = pin_x + BTN_SIZE + BTN_GAP;
        let set_x = sync_x + BTN_SIZE + BTN_GAP;
        let close_x = set_x + BTN_SIZE + BTN_GAP;
        let hov = f.hovered().map(|h| h.0);

        let pin_bg = if data.pinned {
            t.st_warn
        } else if hov == Some(HIT_PIN) {
            mix_hex(t.surface_hover, t.surface_strong, f.hover_t)
        } else {
            t.surface_strong
        };
        let sync_bg = if hov == Some(HIT_SYNC) {
            mix_hex(t.surface_hover, t.surface_strong, f.hover_t)
        } else {
            t.surface_strong
        };
        let set_bg = if hov == Some(HIT_SETTINGS) {
            mix_hex(t.surface_hover, t.surface_strong, f.hover_t)
        } else {
            t.surface_strong
        };
        let close_hov = hov == Some(HIT_CLOSE);
        let close_bg = if close_hov {
            mix_hex(0xf3b9aa, t.surface_strong, f.hover_t)
        } else {
            t.surface_strong
        };
        let close_fg = if close_hov {
            mix_hex(t.on_card, t.ink, f.hover_t)
        } else {
            t.ink
        };

        let draw_btn = |dc: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
                        brush: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush,
                        x: f32,
                        bg: u32,
                        fg: u32,
                        icon: Icon| {
            // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
            unsafe {
                brush.SetColor(&rgba(bg, 1.0));
                dc.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: Vector2 { X: x + BTN_R, Y: btn_y + BTN_R },
                        radiusX: BTN_R,
                        radiusY: BTN_R,
                    },
                    brush,
                );
                brush.SetColor(&rgba(fg, 1.0));
            }
            icons::draw(dc, brush, icon, x + icon_off, btn_y + icon_off, BTN_ICON);
        };

        draw_btn(f.dc, &f.brush, pin_x, pin_bg, if data.pinned { t.canvas } else { t.ink }, Icon::Pin);
        draw_btn(f.dc, &f.brush, sync_x, sync_bg, t.ink, Icon::Refresh);
        draw_btn(f.dc, &f.brush, set_x, set_bg, t.ink, Icon::Gear);
        draw_btn(f.dc, &f.brush, close_x, close_bg, close_fg, Icon::Close);

        // Header bottom divider (pb-1.5 = 6px + 1px hairline_soft).
        let div_y = hy + HEADER_H + 6.0;
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(t.hairline_soft.0, t.hairline_soft.1));
            f.dc.FillRectangle(&rect_f(x0, div_y, x1, div_y + 1.0), &f.brush);
        }

        f.hit(HIT_SYNC, 0, 0, [st_x, hy, st_max_x.max(st_x + 20.0), hy + HEADER_H]);
        f.tip("Sinkron sekarang");
        f.hit(HIT_PIN, 0, 0, [pin_x, btn_y, pin_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip(if data.pinned { "Lepas sematan" } else { "Sematkan panel" });
        f.hit(HIT_SYNC, 0, 0, [sync_x, btn_y, sync_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip("Sinkron sekarang");
        f.hit(HIT_SETTINGS, 0, 0, [set_x, btn_y, set_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip("Pengaturan");
        f.hit(HIT_CLOSE, 0, 0, [close_x, btn_y, close_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip("Tutup (Esc)");
        f.top = div_y;
        Ok(())
    }

    fn animating(&self) -> bool {
        self.spin_start.is_some()
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_SYNC => Some(Action::Sync),
            HIT_PIN => Some(Action::TogglePin),
            HIT_SETTINGS => Some(Action::OpenSettings),
            HIT_CLOSE => Some(Action::Close),
            _ => None,
        }
    }
}
