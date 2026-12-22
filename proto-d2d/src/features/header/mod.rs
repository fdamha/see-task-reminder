//! Panel header (StatusBar): date badge, done-today chip, sync status, and pin/sync/settings/close buttons,
//! plus the bars for an expired session, failed changes and a sync problem.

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
const BTN_GAP: f32 = 2.0;
const BTN_R: f32 = BTN_SIZE * 0.5;
const BTN_ICON: f32 = 13.0;
const HIT_SYNC: u8 = 0;
const HIT_PIN: u8 = 1;
const HIT_CLOSE: u8 = 2;
const HIT_SETTINGS: u8 = 3;
const HIT_SEARCH: u8 = 4;
const HIT_LOGIN: u8 = 5;
const HIT_RETRY: u8 = 6;
const HIT_DISCARD: u8 = 7;

const BAR_H: f32 = 28.0;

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
    } else if s.contains("antre") {
        (Icon::Queue, t.st_warn)
    } else if s.contains("menyinkron") || s.contains("...") {
        (Icon::Refresh, t.st_info)
    } else if s.contains("tersinkron") {
        (Icon::Synced, t.st_ok)
    } else {
        (Icon::Idle, t.muted)
    }
}

/// One alert bar; `buttons` are (hit, label, width, fill, text colour), right to left.
fn draw_bar(f: &mut Frame, y: f32, text: &str, buttons: &[(u8, &str, f32, u32, u32)]) -> Result<()> {
    let t = f.theme;
    let mid = DWRITE_PARAGRAPH_ALIGNMENT_CENTER;
    let fmt_text = f.format(Face::Body, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5, DWRITE_TEXT_ALIGNMENT_LEADING, mid, false, true)?;
    let fmt_btn = f.format(Face::Display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.0, DWRITE_TEXT_ALIGNMENT_CENTER, mid, false, false)?;
    // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
    unsafe {
        f.brush.SetColor(&rgba(mix_hex(t.st_stuck, t.surface, 0.16), 1.0));
        f.dc.FillRoundedRectangle(&rrect(f.x0, y, f.x1, y + BAR_H, 12.0), &f.brush);
    }
    let hover = f.hovered().map(|h| h.0);
    let mut right = f.x1 - 6.0;
    for &(kind, label, w, bg, fg) in buttons {
        let r = [right - w, y + 4.0, right, y + BAR_H - 4.0];
        let bg = if hover == Some(kind) { mix_hex(t.ink, bg, 0.12 * f.hover_t) } else { bg };
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(bg, 1.0));
            f.dc.FillRoundedRectangle(&rrect(r[0], r[1], r[2], r[3], 10.0), &f.brush);
        }
        draw_text(f.dc, &f.brush, &fmt_btn, label, rect_f(r[0], r[1], r[2], r[3]), rgba(fg, 1.0));
        f.hit(kind, 0, 0, r);
        right = r[0] - 4.0;
    }
    draw_text(f.dc, &f.brush, &fmt_text, text, rect_f(f.x0 + 10.0, y, right, y + BAR_H), rgba(t.st_stuck, 1.0));
    Ok(())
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

        let right_w = 4.0 + 5.0 * (BTN_SIZE + BTN_GAP) + 1.0; // 145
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
        let chip_x1 = x0 + left_w - 6.0;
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
        let st_x = date_x + date_w + 6.0;
        let st_max_x = chip_x0 - 4.0;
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
            // a cut-off word says less than the icon alone
            let fits = measure_text(f.dw, &fmt_status, &data.status, 200.0)?.1 <= st_max_x - st_x - 16.0;
            if !data.status.is_empty() && fits {
                draw_text(
                    f.dc,
                    &f.brush,
                    &fmt_status,
                    &data.status,
                    rect_f(st_x + 16.0, hy, st_max_x, hy + HEADER_H),
                    rgba(st_color, 1.0),
                );
            }
        }

        // Right buttons: Search, Pin, Refresh (Sync), Settings & Close.
        let btn_y = hy + (HEADER_H - BTN_SIZE) * 0.5;
        let icon_off = (BTN_SIZE - BTN_ICON) * 0.5;
        let search_x = right_x + 4.0;
        let pin_x = search_x + BTN_SIZE + BTN_GAP;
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
        let search_bg = if hov == Some(HIT_SEARCH) {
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

        // magnifier (no icon for it): circle plus handle
        let (cx, cy) = (search_x + BTN_R, btn_y + BTN_R);
        // SAFETY: f.dc and f.brush are valid.
        unsafe {
            f.brush.SetColor(&rgba(search_bg, 1.0));
            f.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: BTN_R, radiusY: BTN_R }, &f.brush);
            f.brush.SetColor(&rgba(t.ink, 1.0));
            let lens = D2D1_ELLIPSE { point: Vector2 { X: cx - 1.0, Y: cy - 1.0 }, radiusX: 4.0, radiusY: 4.0 };
            f.dc.DrawEllipse(&lens, &f.brush, 1.5, None);
            f.dc.DrawLine(Vector2 { X: cx + 2.0, Y: cy + 2.0 }, Vector2 { X: cx + 5.0, Y: cy + 5.0 }, &f.brush, 1.5, None);
        }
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

        // the status text may be hidden or cut off, so the tooltip says what is wrong
        let s = data.status.to_ascii_lowercase();
        let sync_tip = if s.contains("gagal") {
            "Gagal sinkron: klik untuk sinkron ulang"
        } else if s.contains("offline") {
            "Offline: klik untuk sinkron ulang"
        } else if s.contains("hanya baca") {
            "App lama aktif: hanya baca"
        } else {
            "Sinkron sekarang"
        };
        f.hit(HIT_SYNC, 0, 0, [st_x, hy, st_max_x.max(st_x + 20.0), hy + HEADER_H]);
        f.tip(sync_tip);
        f.hit(HIT_SEARCH, 0, 0, [search_x, btn_y, search_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip("Cari (Ctrl+K)");
        f.hit(HIT_PIN, 0, 0, [pin_x, btn_y, pin_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip(if data.pinned { "Lepas sematan" } else { "Sematkan panel" });
        f.hit(HIT_SYNC, 0, 0, [sync_x, btn_y, sync_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip(sync_tip);
        f.hit(HIT_SETTINGS, 0, 0, [set_x, btn_y, set_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip("Pengaturan");
        f.hit(HIT_CLOSE, 0, 0, [close_x, btn_y, close_x + BTN_SIZE, btn_y + BTN_SIZE]);
        f.tip("Tutup (Esc)");
        f.top = div_y;

        if data.needs_login {
            let y = f.top + 6.0;
            draw_bar(f, y, "Sesi Google berakhir", &[(HIT_LOGIN, "Login ulang", 76.0, t.ink, t.canvas)])?;
            f.top = y + BAR_H;
        }
        let failed = data.cache.failed_ops.len();
        if failed > 0 {
            let y = f.top + 6.0;
            let buttons = [
                (HIT_DISCARD, "Buang", 48.0, mix_hex(t.st_stuck, t.surface, 0.28), t.st_stuck),
                (HIT_RETRY, "Coba lagi", 64.0, 0xf3b9aa, t.on_card),
            ];
            draw_bar(f, y, &format!("{failed} perubahan gagal"), &buttons)?;
            f.top = y + BAR_H;
        }
        // The header is narrow and cuts the status text off, so a problem gets its own bar; the bars above already cover login and failed changes.
        let problem = data.status.contains("Offline") || data.status.contains("Gagal") || data.status.contains("App lama aktif");
        if !data.needs_login && failed == 0 && problem {
            let y = f.top + 6.0;
            draw_bar(f, y, &data.status, &[])?;
            f.top = y + BAR_H;
        }
        Ok(())
    }

    fn animating(&self) -> bool {
        self.spin_start.is_some()
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        match hit.kind {
            HIT_SYNC => Some(Action::Sync),
            HIT_SEARCH => Some(Action::OpenPalette),
            HIT_LOGIN => Some(Action::Login),
            HIT_RETRY => Some(Action::RetryFailed),
            HIT_DISCARD => Some(Action::DiscardFailed),
            HIT_PIN => Some(Action::TogglePin),
            HIT_SETTINGS => Some(Action::OpenSettings),
            HIT_CLOSE => Some(Action::Close),
            _ => None,
        }
    }
}
