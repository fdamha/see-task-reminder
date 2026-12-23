use std::{cell::RefCell, collections::HashMap};
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
    D2D1_FILL_MODE_ALTERNATE, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, ID2D1DeviceContext, ID2D1Factory, ID2D1PathGeometry,
    ID2D1SolidColorBrush,
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Note,
    Pin,
    Plus,
    Refresh,
    Warning,
    Offline,
    Queue,
    Synced,
    Idle,
    Close,
    Check,
    Clock,
    Star,
    FilletTop,
    FilletBottom,
    Pencil,
    Copy,
    Trash,
    Grid,
    Gear,
    Clip,
    Snooze,
    Eye,
}

fn path_data(icon: Icon) -> &'static str {
    match icon {
        Icon::Note => "M3 1h7l3 3v11H3V1zm6.5 1.5V5H12L9.5 2.5zM5 7v1.5h6V7H5zm0 3v1.5h4V10H5z",
        Icon::Pin => "M5 1h6v1.5L10 3v4l2.5 2.5V11H9v4l-1 1-1-1v-4H3.5V9.5L6 7V3L5 2.5z",
        Icon::Plus => "M7 2h2v5h5v2H9v5H7V9H2V7h5V2z",
        Icon::Refresh => "M8 2a6 6 0 0 1 5.2 3H11v2h5V2h-2v1.8A8 8 0 0 0 0 8h2a6 6 0 0 1 6-6zm6 6a6 6 0 0 1-11.2 3H5V9H0v5h2v-1.8A8 8 0 0 0 16 8h-2z",
        Icon::Warning => "M8.86 1.5a1 1 0 0 0-1.72 0L1.14 12.5a1 1 0 0 0 .86 1.5h12a1 1 0 0 0 .86-1.5L8.86 1.5zM8 5a.75.75 0 0 1 .75.75v3.5a.75.75 0 0 1-1.5 0v-3.5A.75.75 0 0 1 8 5zm0 7.25a.875.875 0 1 0 0-1.75.875.875 0 0 0 0 1.75z",
        Icon::Offline => "M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zM4 7.25a.75.75 0 0 0 0 1.5h8a.75.75 0 0 0 0-1.5H4z",
        Icon::Queue => "M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm.75 3.5a.75.75 0 0 0-1.5 0v3.75c0 .2.08.39.22.53l2.25 2.25a.75.75 0 1 0 1.06-1.06L8.75 7.94V4.5z",
        Icon::Synced => "M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm3.78 5.28a.75.75 0 0 0-1.06-1.06L7 8.94 5.28 7.22a.75.75 0 0 0-1.06 1.06l2.25 2.25a.75.75 0 0 0 1.06 0l4.25-4.25z",
        Icon::Idle => "M3 2a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H3zm2 7.5a1 1 0 1 0 0 2h6a1 1 0 1 0 0-2H5z",
        Icon::Close => "M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z",
        Icon::Check => "M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z",
        Icon::Clock => "M8 1.5A6.5 6.5 0 1 0 14.5 8 6.51 6.51 0 0 0 8 1.5zm.75 3.25v3.08l2.2 1.32-.75 1.25L7.25 8.65V4.75h1.5z",
        Icon::Star => "M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.6L8 11.83 3.88 14l.79-4.6L1.33 6.15l4.61-.67L8 1.3z",
        Icon::FilletTop => "M16 0 C16 8.837 8.837 16 0 16 L16 16 Z",
        Icon::FilletBottom => "M0 0 C8.837 0 16 7.163 16 16 L16 0 Z",
        Icon::Pencil => "M11.6 1.8l2.6 2.6-8.4 8.4-3.3.7.7-3.3 8.4-8.4z",
        Icon::Copy => "M5 1h8v10h-2V3H5V1zM2 4h8v11H2V4z",
        Icon::Trash => "M5 1h6v2h3v2H2V3h3V1zm-2 5h10v9H3V6z",
        Icon::Grid => "M2 2h5v5H2V2zm7 0h5v5H9V2zM2 9h5v5H2V9zm7 0h5v5H9V9z",
        Icon::Clip => "M12 4.5v7a4 4 0 0 1-8 0V4a3 3 0 0 1 6 0v7a2 2 0 0 1-4 0V4.5h1.3V11a.7.7 0 0 0 1.4 0V4a1.7 1.7 0 0 0-3.4 0v7.5a2.7 2.7 0 0 0 5.4 0v-7z",
        Icon::Snooze => "M1 6h7v1.6L4 12.4h4V14H1v-1.6L5 7.6H1V6z M9 2h6v1.4L11.5 7.6H15V9H9V7.6L12.5 3.4H9V2z",
        Icon::Eye => "M1 8C2.6 4.8 5.1 3 8 3C10.9 3 13.4 4.8 15 8C13.4 11.2 10.9 13 8 13C5.1 13 2.6 11.2 1 8Z M8 5.2A2.8 2.8 0 1 1 8 10.8A2.8 2.8 0 1 1 8 5.2Z",
        Icon::Gear => "M6.55 2.59 L6.70 0.61 9.30 0.61 9.45 2.59 10.80 3.15 12.30 1.86 14.14 3.70 12.85 5.20 13.41 6.55 15.39 6.70 15.39 9.30 13.41 9.45 12.85 10.80 14.14 12.30 12.30 14.14 10.80 12.85 9.45 13.41 9.30 15.39 6.70 15.39 6.55 13.41 5.20 12.85 3.70 14.14 1.86 12.30 3.15 10.80 2.59 9.45 0.61 9.30 0.61 6.70 2.59 6.55 3.15 5.20 1.86 3.70 3.70 1.86 5.20 3.15 Z M8 5.4 A2.6 2.6 0 1 1 8 10.6 A2.6 2.6 0 1 1 8 5.4 Z",
    }
}

#[derive(Debug)]
enum Cmd {
    Move(f32, f32),
    Line(f32, f32),
    Cubic { c1: (f32, f32), c2: (f32, f32), to: (f32, f32) },
    Arc { rx: f32, ry: f32, rot: f32, large: bool, sweep: bool, to: (f32, f32) },
    Close,
}

struct Parser<'a> {
    bytes: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn skip_sep(&mut self) {
        while self.i < self.bytes.len() && matches!(self.bytes[self.i], b' ' | b'\t' | b'\r' | b'\n' | b',') {
            self.i += 1;
        }
    }

    fn next_cmd(&mut self) -> Option<u8> {
        self.skip_sep();
        let b = *self.bytes.get(self.i)?;
        if b.is_ascii_alphabetic() {
            self.i += 1;
            Some(b)
        } else {
            None
        }
    }

    fn num(&mut self) -> Result<f32, &'static str> {
        self.skip_sep();
        let start = self.i;
        if matches!(self.bytes.get(self.i), Some(b'+' | b'-')) {
            self.i += 1;
        }
        let mut dot = false;
        let mut digits = false;
        while self.i < self.bytes.len() {
            match self.bytes[self.i] {
                b'0'..=b'9' => {
                    digits = true;
                    self.i += 1;
                }
                b'.' if !dot => {
                    dot = true;
                    self.i += 1;
                }
                _ => break,
            }
        }
        if !digits {
            return Err("expected number");
        }
        std::str::from_utf8(&self.bytes[start..self.i])
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or("bad number")
    }

    fn flag(&mut self) -> Result<bool, &'static str> {
        self.skip_sep();
        match self.bytes.get(self.i) {
            Some(b'0') => {
                self.i += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.i += 1;
                Ok(true)
            }
            _ => Err("expected arc flag"),
        }
    }

    fn has_num(&mut self) -> bool {
        self.skip_sep();
        matches!(self.bytes.get(self.i), Some(b'0'..=b'9' | b'+' | b'-' | b'.'))
    }
}

fn parse(d: &str) -> Result<Vec<Cmd>, &'static str> {
    let mut p = Parser { bytes: d.as_bytes(), i: 0 };
    let mut out = Vec::new();
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut cmd = 0u8;

    loop {
        if let Some(c) = p.next_cmd() {
            cmd = c;
        } else if !p.has_num() {
            break;
        } else if cmd == 0 {
            return Err("missing command");
        }

        match cmd {
            b'M' | b'm' => {
                let (x, y) = (p.num()?, p.num()?);
                (cx, cy) = if cmd == b'm' { (cx + x, cy + y) } else { (x, y) };
                (sx, sy) = (cx, cy);
                out.push(Cmd::Move(cx, cy));
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let (x, y) = (p.num()?, p.num()?);
                (cx, cy) = if cmd == b'l' { (cx + x, cy + y) } else { (x, y) };
                out.push(Cmd::Line(cx, cy));
            }
            b'H' | b'h' => {
                let x = p.num()?;
                cx = if cmd == b'h' { cx + x } else { x };
                out.push(Cmd::Line(cx, cy));
            }
            b'V' | b'v' => {
                let y = p.num()?;
                cy = if cmd == b'v' { cy + y } else { y };
                out.push(Cmd::Line(cx, cy));
            }
            b'C' | b'c' => {
                let (x1, y1) = (p.num()?, p.num()?);
                let (x2, y2) = (p.num()?, p.num()?);
                let (x, y) = (p.num()?, p.num()?);
                let (c1, c2, to) = if cmd == b'c' {
                    ((cx + x1, cy + y1), (cx + x2, cy + y2), (cx + x, cy + y))
                } else {
                    ((x1, y1), (x2, y2), (x, y))
                };
                (cx, cy) = to;
                out.push(Cmd::Cubic { c1, c2, to });
            }
            b'A' | b'a' => {
                let (rx, ry, rot) = (p.num()?, p.num()?, p.num()?);
                let (large, sweep) = (p.flag()?, p.flag()?);
                let (x, y) = (p.num()?, p.num()?);
                let to = if cmd == b'a' { (cx + x, cy + y) } else { (x, y) };
                (cx, cy) = to;
                out.push(Cmd::Arc { rx: rx.abs(), ry: ry.abs(), rot, large, sweep, to });
            }
            b'Z' | b'z' => {
                (cx, cy) = (sx, sy);
                out.push(Cmd::Close);
                cmd = 0;
            }
            _ => return Err("unknown path command"),
        }
    }
    Ok(out)
}

fn pt(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

pub fn draw(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    icon: Icon,
    x: f32,
    y: f32,
    size: f32,
) {
    // SAFETY: dc is a valid COM pointer supplied by the caller.
    let Ok(factory) = (unsafe { dc.GetFactory() }) else { return };
    let Some(geo) = geometry(&factory, icon) else { return };
    // SAFETY: dc, brush and geo are valid; geo belongs to dc's factory.
    unsafe {
        let mut prev = Matrix3x2::default();
        dc.GetTransform(&mut prev);
        let s = size / 16.0;
        dc.SetTransform(&Matrix3x2 {
            M11: s * prev.M11,
            M12: s * prev.M12,
            M21: s * prev.M21,
            M22: s * prev.M22,
            M31: x * prev.M11 + y * prev.M21 + prev.M31,
            M32: x * prev.M12 + y * prev.M22 + prev.M32,
        });
        dc.FillGeometry(&geo, brush, None);
        dc.SetTransform(&prev);
    }
}

#[derive(Default)]
struct Cache {
    factory: usize,
    geos: HashMap<Icon, ID2D1PathGeometry>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

/// Drop cached geometries (call after the graphics chain is rebuilt).
pub fn clear_cache() {
    CACHE.with(|c| *c.borrow_mut() = Cache::default());
}

fn geometry(factory: &ID2D1Factory, icon: Icon) -> Option<ID2D1PathGeometry> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        // Cached geometries keep their factory alive, so the pointer is not reused.
        let id = factory.as_raw() as usize;
        if c.factory != id {
            c.geos.clear();
            c.factory = id;
        }
        if let Some(geo) = c.geos.get(&icon) {
            return Some(geo.clone());
        }
        let geo = build(factory, icon)?;
        c.geos.insert(icon, geo.clone());
        Some(geo)
    })
}

fn build(factory: &ID2D1Factory, icon: Icon) -> Option<ID2D1PathGeometry> {
    let cmds = parse(path_data(icon)).ok()?;
    // SAFETY: factory is valid; the sink is used only between Open and Close.
    unsafe {
        let geo = factory.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;
        sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        let mut open = false;
        for c in cmds {
            match c {
                Cmd::Move(px, py) => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(pt(px, py), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                Cmd::Line(px, py) if open => sink.AddLine(pt(px, py)),
                Cmd::Cubic { c1, c2, to } if open => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: pt(c1.0, c1.1),
                    point2: pt(c2.0, c2.1),
                    point3: pt(to.0, to.1),
                }),
                Cmd::Arc { rx, ry, rot, large, sweep, to } if open => sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: pt(to.0, to.1),
                    size: D2D_SIZE_F { width: rx, height: ry },
                    rotationAngle: rot,
                    sweepDirection: if sweep {
                        D2D1_SWEEP_DIRECTION_CLOCKWISE
                    } else {
                        D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                    },
                    arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                }),
                Cmd::Close if open => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
                _ => {}
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close().ok()?;
        Some(geo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_parse() {
        let icons = [
            Icon::Note,
            Icon::Plus,
            Icon::Refresh,
            Icon::Warning,
            Icon::Offline,
            Icon::Queue,
            Icon::Synced,
            Icon::Idle,
            Icon::Close,
            Icon::Check,
            Icon::Clock,
            Icon::Star,
            Icon::FilletTop,
            Icon::FilletBottom,
            Icon::Pin,
            Icon::Pencil,
            Icon::Copy,
            Icon::Trash,
            Icon::Grid,
            Icon::Gear,
            Icon::Clip,
            Icon::Snooze,
            Icon::Eye,
        ];
        for icon in icons {
            let cmds = parse(path_data(icon)).unwrap_or_else(|e| panic!("{icon:?}: {e}"));
            assert!(!cmds.is_empty(), "{icon:?} parsed empty");
        }
    }
}
