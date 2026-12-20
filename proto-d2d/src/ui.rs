//! Layout and drawing. Geometry is in DIPs inside a fixed window of
//! (NOTCH_W + PANEL_W) x PANEL_H; `scale` converts DIPs to physical pixels.
use windows::core::{w, Result};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows_numerics::Vector2;

pub const NOTCH_W: f32 = 22.0;
pub const NOTCH_H: f32 = 144.0;
pub const PANEL_W: f32 = 350.0;
pub const PANEL_H: f32 = 700.0;

const NOTCH_R: f32 = 10.0;
const PANEL_R: f32 = 18.0;
const PAD: f32 = 16.0;
const GAP: f32 = 10.0;
const GRID_TOP: f32 = 62.0;
const CARD_H: f32 = 148.0;
const CARD_R: f32 = 12.0;

struct Card {
    title: &'static str,
    accent: u32,
    tasks: [&'static str; 2],
}

const CARDS: [Card; 6] = [
    Card {
        title: "Desain UI",
        accent: 0x60A5FA,
        tasks: ["Wireframe popup", "Skala tipografi"],
    },
    Card {
        title: "Backend API",
        accent: 0x34D399,
        tasks: ["Endpoint auth", "Cache respons"],
    },
    Card {
        title: "Rilis v2",
        accent: 0xFBBF24,
        tasks: ["Catatan rilis", "Uji regresi"],
    },
    Card {
        title: "Pemasaran",
        accent: 0xF472B6,
        tasks: ["Draf pengumuman", "Materi visual"],
    },
    Card {
        title: "Dokumentasi",
        accent: 0xA78BFA,
        tasks: ["Panduan singkat", "Contoh setelan"],
    },
    Card {
        title: "Keamanan",
        accent: 0xFB7185,
        tasks: ["Audit izin", "Rotasi kunci"],
    },
];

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

fn panel_left(value: f32) -> f32 {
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

fn make_format(
    dw: &IDWriteFactory,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    size: f32,
    center: bool,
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
    if center {
        // SAFETY: fmt is a valid newly created text format.
        unsafe {
            fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        }
    } else {
        // SAFETY: fmt is a valid newly created text format.
        unsafe {
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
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
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

/// Called between BeginDraw/EndDraw on an already transparent-cleared target.
pub fn draw(dc: &ID2D1DeviceContext, dw: &IDWriteFactory, value: f32) -> Result<()> {
    let v = value.clamp(0.0, 1.0);
    let px = panel_left(v);
    let nx = px - NOTCH_W;
    let ny = notch_top();

    let bg_notch = rgba(0x14151A, 0.96);
    let bg_panel = rgba(0x111216, 0.98);
    let bg_card = rgba(0x1B1D24, 1.0);
    let border = rgba(0x2D303A, 1.0);
    let text_hi = rgba(0xF4F4F5, 1.0);
    let text_dim = rgba(0xCBD0DB, 1.0);

    // SAFETY: dc is an active D2D1 device context between BeginDraw and EndDraw.
    let brush = unsafe { dc.CreateSolidColorBrush(&bg_notch, None)? };

    let notch_fmt = make_format(dw, DWRITE_FONT_WEIGHT_BOLD, 13.0, true)?;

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
    draw_text(
        dc,
        &brush,
        &notch_fmt,
        "6",
        dip_rect(nx, ny, nx + NOTCH_W, ny + NOTCH_H),
        text_hi,
    );

    if v <= 0.0 {
        return Ok(());
    }

    let title_fmt = make_format(dw, DWRITE_FONT_WEIGHT_BOLD, 20.0, false)?;
    let card_fmt = make_format(dw, DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.5, false)?;
    let task_fmt = make_format(dw, DWRITE_FONT_WEIGHT_NORMAL, 12.0, false)?;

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
        dip_rect(px + PAD, 16.0, px + PANEL_W - PAD, 50.0),
        text_hi,
    );

    let card_w = (PANEL_W - PAD * 2.0 - GAP) * 0.5;
    for (i, card) in CARDS.iter().enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let cx = px + PAD + col * (card_w + GAP);
        let cy = GRID_TOP + row * (CARD_H + GAP);
        let accent = rgba(card.accent, 1.0);

        let card_rr = D2D1_ROUNDED_RECT {
            rect: dip_rect(cx, cy, cx + card_w, cy + CARD_H),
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
            brush.SetColor(&bg_card);
            dc.FillRoundedRectangle(&card_rr, &brush);
            brush.SetColor(&border);
            dc.DrawRoundedRectangle(&card_rr, &brush, 1.0, None);
            brush.SetColor(&accent);
            dc.FillRoundedRectangle(&accent_bar, &brush);
        }

        draw_text(
            dc,
            &brush,
            &card_fmt,
            card.title,
            dip_rect(cx + 12.0, cy + 24.0, cx + card_w - 12.0, cy + 48.0),
            text_hi,
        );

        for (ti, task) in card.tasks.iter().enumerate() {
            let ty = cy + 64.0 + ti as f32 * 36.0;
            let ellipse = D2D1_ELLIPSE {
                point: Vector2 {
                    X: cx + 19.0,
                    Y: ty + 12.0,
                },
                radiusX: 6.5,
                radiusY: 6.5,
            };
            // SAFETY: dc and brush are valid inside BeginDraw/EndDraw.
            unsafe {
                brush.SetColor(&rgba(card.accent, 0.85));
                dc.DrawEllipse(&ellipse, &brush, 1.5, None);
            }
            draw_text(
                dc,
                &brush,
                &task_fmt,
                task,
                dip_rect(cx + 32.0, ty - 2.0, cx + card_w - 10.0, ty + 26.0),
                text_dim,
            );
        }
    }

    Ok(())
}
