//! Layout and drawing. Geometry is in DIPs inside a fixed window of
//! (NOTCH_W + PANEL_W) x PANEL_H; `scale` converts DIPs to physical pixels.
use windows::core::{w, Result};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_RANGE,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows_numerics::Vector2;

use crate::model::{Hit, Model, GRID_TOP, PAD};

pub const NOTCH_W: f32 = 22.0;
pub const NOTCH_H: f32 = 144.0;
pub const PANEL_W: f32 = 350.0;
pub const PANEL_H: f32 = 700.0;

const NOTCH_R: f32 = 10.0;
const PANEL_R: f32 = 18.0;
const CARD_R: f32 = 12.0;

const STATUS_LEFT: f32 = 130.0;
const STATUS_TOP: f32 = 16.0;
const STATUS_BOTTOM: f32 = 50.0;

const fn rgba(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

const fn dip_rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn px_rect(left: f32, top: f32, right: f32, bottom: f32, scale: f32) -> RECT {
    RECT {
        left: (left * scale).floor() as i32,
        top: (top * scale).floor() as i32,
        right: (right * scale).ceil() as i32,
        bottom: (bottom * scale).ceil() as i32,
    }
}

pub fn panel_left(value: f32) -> f32 {
    let v = value.clamp(0.0, 1.0);
    NOTCH_W + PANEL_W - v * PANEL_W
}

fn notch_top() -> f32 {
    (PANEL_H - NOTCH_H) * 0.5
}

/// Clickable rectangles in physical pixels: notch only, or notch + open panel.
pub fn region_rects(open: bool, scale: f32) -> Vec<RECT> {
    let ny = notch_top();
    let win_w = NOTCH_W + PANEL_W;
    if !open {
        return vec![px_rect(PANEL_W, ny, win_w, ny + NOTCH_H, scale)];
    }
    vec![
        px_rect(0.0, ny, win_w, ny + NOTCH_H, scale),
        px_rect(NOTCH_W, 0.0, win_w, PANEL_H, scale),
    ]
}

/// (x, y) in physical client pixels; value = animation progress 0..1.
pub fn hit_notch(x: i32, y: i32, value: f32, scale: f32) -> bool {
    let dx = x as f32 / scale;
    let dy = y as f32 / scale;
    let nx = panel_left(value) - NOTCH_W;
    let ny = notch_top();
    dx >= nx && dx <= nx + NOTCH_W && dy >= ny && dy <= ny + NOTCH_H
}

/// True when panel-local (px, py) DIPs fall inside the clickable header status area.
pub fn hit_status(px: f32, py: f32) -> bool {
    px >= STATUS_LEFT && px <= PANEL_W - PAD && py >= STATUS_TOP && py <= STATUS_BOTTOM
}

fn make_format(
    dw: &IDWriteFactory,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
    align: DWRITE_TEXT_ALIGNMENT,
    ellipsis: bool,
) -> Result<IDWriteTextFormat> {
    // SAFETY: static font/locale strings outlive the call; dw is a valid factory.
    let fmt = unsafe {
        dw.CreateTextFormat(
            w!("Segoe UI"),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("id-ID"),
        )?
    };
    // SAFETY: fmt is a valid newly created text format.
    unsafe {
        fmt.SetTextAlignment(align)?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        if ellipsis {
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let sign = dw.CreateEllipsisTrimmingSign(&fmt)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            fmt.SetTrimming(&trimming, Some(&sign))?;
        }
    }
    Ok(fmt)
}

fn draw_text(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) {
    let utf16: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: dc, brush, fmt are valid and utf16 slice lives for the duration of the call.
    unsafe {
        brush.SetColor(&color);
        dc.DrawText(
            &utf16,
            fmt,
            &rect,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

fn draw_strikethrough(
    dc: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    brush: &ID2D1SolidColorBrush,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let utf16: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: dc, dw, brush, fmt are valid and utf16 lives for CreateTextLayout.
    unsafe {
        let layout =
            dw.CreateTextLayout(&utf16, fmt, rect.right - rect.left, rect.bottom - rect.top)?;
        layout.SetStrikethrough(
            true,
            DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: utf16.len() as u32,
            },
        )?;
        brush.SetColor(&color);
        dc.DrawTextLayout(
            Vector2 {
                X: rect.left,
                Y: rect.top,
            },
            &layout,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    Ok(())
}

/// Called between BeginDraw/EndDraw on an already transparent-cleared target.
pub fn draw(dc: &ID2D1DeviceContext, dw: &IDWriteFactory, value: f32, model: &Model) -> Result<()> {
    let v = value.clamp(0.0, 1.0);
    let px = panel_left(v);
    let nx = px - NOTCH_W;
    let ny = notch_top();

    let bg_notch = rgba(0x14151A, 0.96);
    let bg_panel = rgba(0x111216, 0.98);
    let bg_card = rgba(0x1B1D24, 1.0);
    let bg_card_hover = rgba(0x232630, 1.0);
    let border = rgba(0x2D303A, 1.0);
    let border_hover = rgba(0x414656, 1.0);
    let text_hi = rgba(0xF4F4F5, 1.0);
    let text_dim = rgba(0xCBD0DB, 1.0);
    let text_muted = rgba(0x8A909E, 1.0);
    let text_done = rgba(0x717684, 1.0);

    // SAFETY: dc is an active D2D1 device context between BeginDraw and EndDraw.
    let brush = unsafe { dc.CreateSolidColorBrush(&bg_notch, None)? };

    let notch_fmt = make_format(
        dw,
        DWRITE_FONT_WEIGHT_BOLD,
        13.0,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        false,
    )?;

    // Extend the right side by NOTCH_R so only the left corners stay rounded;
    // the right side is hidden behind the panel or clipped at the window edge.
    let notch_rr = D2D1_ROUNDED_RECT {
        rect: dip_rect(nx, ny, nx + NOTCH_W + NOTCH_R, ny + NOTCH_H),
        radiusX: NOTCH_R,
        radiusY: NOTCH_R,
    };
    // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
    unsafe {
        brush.SetColor(&bg_notch);
        dc.FillRoundedRectangle(&notch_rr, &brush);
        brush.SetColor(&border);
        dc.DrawRoundedRectangle(&notch_rr, &brush, 1.0, None);
    }
    let remaining = model.remaining().to_string();
    draw_text(
        dc,
        &brush,
        &notch_fmt,
        &remaining,
        dip_rect(nx, ny, nx + NOTCH_W, ny + NOTCH_H),
        text_hi,
    );

    if v <= 0.0 {
        return Ok(());
    }

    let title_fmt = make_format(
        dw,
        DWRITE_FONT_WEIGHT_BOLD,
        20.0,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        false,
    )?;
    let status_fmt = make_format(
        dw,
        DWRITE_FONT_WEIGHT_NORMAL,
        11.5,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
        true,
    )?;
    let card_fmt = make_format(
        dw,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        13.5,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        true,
    )?;
    let task_fmt = make_format(
        dw,
        DWRITE_FONT_WEIGHT_NORMAL,
        12.0,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        true,
    )?;

    // Same trick for the panel: only left corners rounded, right edge sits flush at the screen.
    let panel_rr = D2D1_ROUNDED_RECT {
        rect: dip_rect(px, 0.0, px + PANEL_W + PANEL_R, PANEL_H),
        radiusX: PANEL_R,
        radiusY: PANEL_R,
    };
    // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
    unsafe {
        brush.SetColor(&bg_panel);
        dc.FillRoundedRectangle(&panel_rr, &brush);
        brush.SetColor(&border);
        dc.DrawRoundedRectangle(&panel_rr, &brush, 1.0, None);
    }

    draw_text(
        dc,
        &brush,
        &title_fmt,
        "Proyek",
        dip_rect(px + PAD, STATUS_TOP, px + STATUS_LEFT - 4.0, STATUS_BOTTOM),
        text_hi,
    );

    if !model.status.is_empty() {
        draw_text(
            dc,
            &brush,
            &status_fmt,
            &model.status,
            dip_rect(px + STATUS_LEFT, STATUS_TOP, px + PANEL_W - PAD, STATUS_BOTTOM),
            text_muted,
        );
    }

    let clip = dip_rect(px, GRID_TOP, px + PANEL_W, PANEL_H);
    // SAFETY: dc is valid inside BeginDraw/EndDraw; PopAxisAlignedClip balances this push.
    unsafe {
        dc.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
    }

    let draw_res = (|| -> Result<()> {
        if model.cards.is_empty() {
            draw_text(
                dc,
                &brush,
                &task_fmt,
                "Belum ada data",
                dip_rect(px + PAD, GRID_TOP + 24.0, px + PANEL_W - PAD, GRID_TOP + 52.0),
                text_muted,
            );
            return Ok(());
        }

        for (i, card) in model.cards.iter().enumerate() {
            let [l, t, r, b] = model.card_rect(i);
            if b <= GRID_TOP || t >= PANEL_H {
                continue;
            }
            let cx = px + l;
            let cr = px + r;
            let cy = t;
            let card_hovered = matches!(
                model.hover,
                Some(Hit::Card(c)) | Some(Hit::Check { card: c, .. }) | Some(Hit::Title { card: c, .. }) if c == i
            );
            let accent = rgba(card.accent, 1.0);

            let card_rr = D2D1_ROUNDED_RECT {
                rect: dip_rect(cx, cy, cr, b),
                radiusX: CARD_R,
                radiusY: CARD_R,
            };
            let accent_bar = D2D1_ROUNDED_RECT {
                rect: dip_rect(cx + 12.0, cy + 12.0, cx + 36.0, cy + 15.0),
                radiusX: 1.5,
                radiusY: 1.5,
            };

            // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
            unsafe {
                brush.SetColor(if card_hovered { &bg_card_hover } else { &bg_card });
                dc.FillRoundedRectangle(&card_rr, &brush);
                brush.SetColor(if card_hovered { &border_hover } else { &border });
                dc.DrawRoundedRectangle(&card_rr, &brush, 1.0, None);
                brush.SetColor(&accent);
                dc.FillRoundedRectangle(&accent_bar, &brush);
            }

            draw_text(
                dc,
                &brush,
                &card_fmt,
                &card.title,
                dip_rect(cx + 12.0, cy + 24.0, cr - 12.0, cy + 48.0),
                text_hi,
            );

            if card.tasks.is_empty() {
                draw_text(
                    dc,
                    &brush,
                    &task_fmt,
                    "Kosong",
                    dip_rect(cx + 12.0, cy + 48.0, cr - 12.0, b - 10.0),
                    text_muted,
                );
                continue;
            }

            for (ti, task) in card.tasks.iter().enumerate() {
                let (chx, chy) = model.check_center(i, ti);
                let ox = px + chx;
                let check_hovered = model.hover == Some(Hit::Check { card: i, task: ti });
                let ellipse = D2D1_ELLIPSE {
                    point: Vector2 { X: ox, Y: chy },
                    radiusX: 6.5,
                    radiusY: 6.5,
                };
                // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
                unsafe {
                    if task.done {
                        brush.SetColor(&accent);
                        dc.FillEllipse(&ellipse, &brush);
                        brush.SetColor(&bg_card);
                        dc.DrawLine(
                            Vector2 { X: ox - 3.0, Y: chy + 0.2 },
                            Vector2 { X: ox - 0.8, Y: chy + 2.5 },
                            &brush,
                            1.6,
                            None,
                        );
                        dc.DrawLine(
                            Vector2 { X: ox - 0.8, Y: chy + 2.5 },
                            Vector2 { X: ox + 3.2, Y: chy - 2.3 },
                            &brush,
                            1.6,
                            None,
                        );
                    } else {
                        if check_hovered {
                            brush.SetColor(&rgba(card.accent, 0.22));
                            dc.FillEllipse(&ellipse, &brush);
                        }
                        brush.SetColor(&rgba(card.accent, if check_hovered { 1.0 } else { 0.85 }));
                        dc.DrawEllipse(&ellipse, &brush, 1.5, None);
                    }
                }
                let text_rect = dip_rect(ox + 13.0, chy - 14.0, cr - 10.0, chy + 14.0);
                if model.hover == Some(Hit::Title { card: i, task: ti }) {
                    // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
                    unsafe {
                        brush.SetColor(&rgba(0xFFFFFF, 0.06));
                        dc.FillRectangle(&text_rect, &brush);
                    }
                }
                if task.done {
                    draw_strikethrough(dc, dw, &brush, &task_fmt, &task.title, text_rect, text_done)?;
                } else {
                    draw_text(dc, &brush, &task_fmt, &task.title, text_rect, text_dim);
                }
            }
        }

        let max_scroll = model.max_scroll();
        if max_scroll > 0.0 {
            let track_top = GRID_TOP + 4.0;
            let track_h = PANEL_H - track_top - 8.0;
            let thumb_h = (track_h * (track_h / (track_h + max_scroll))).clamp(28.0, track_h);
            let thumb_y = track_top + (model.scroll / max_scroll).clamp(0.0, 1.0) * (track_h - thumb_h);
            let bar = D2D1_ROUNDED_RECT {
                rect: dip_rect(px + PANEL_W - 6.0, thumb_y, px + PANEL_W - 3.0, thumb_y + thumb_h),
                radiusX: 1.5,
                radiusY: 1.5,
            };
            // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
            unsafe {
                brush.SetColor(&rgba(0xFFFFFF, 0.22));
                dc.FillRoundedRectangle(&bar, &brush);
            }
        }

        Ok(())
    })();

    // SAFETY: balances PushAxisAlignedClip above even on early Err.
    unsafe {
        dc.PopAxisAlignedClip();
    }

    draw_res
}
