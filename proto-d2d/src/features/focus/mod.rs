//! "Fokus hari ini" section (starred, incomplete tasks).

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows_numerics::Vector2;

use crate::data::{self, Shared, TaskChange};
use crate::features::{Action, Face, Feature, Frame, Hit};
use crate::icons::{self, Icon};
use crate::paint::{draw_text, min_hit_box, rect_f, rgba, rrect, CARD_R};

struct Item {
    id: String,
    project_id: String,
    title: String,
    swatch: u32,
}

#[derive(Default)]
pub struct Focus {
    items: Vec<Item>,
    // a task was checked or unchecked: rebuild from the shared data on the next draw
    stale: bool,
}

impl Focus {
    fn rebuild(&mut self, data: &Shared) {
        self.items = data
            .cache
            .starred_task_ids
            .iter()
            .filter_map(|id| data.cache.tasks.iter().find(|t| t.id == *id && !t.completed))
            .map(|t| Item {
                id: t.id.clone(),
                project_id: t.project_id.clone(),
                title: t.title.clone(),
                swatch: data
                    .tabs
                    .iter()
                    .find(|tab| tab.id == t.project_id)
                    .map_or(data::COLOR_HEX[0], |tab| tab.color),
            })
            .collect();
    }
}

impl Feature for Focus {
    fn data_changed(&mut self, data: &Shared) {
        self.rebuild(data);
    }

    fn task_changed(&mut self, _change: &TaskChange) {
        self.stale = true;
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()> {
        if std::mem::take(&mut self.stale) {
            self.rebuild(data);
        }
        let div_y = f.top;
        if self.items.is_empty() {
            f.top = div_y + 4.0;
            return Ok(());
        }

        let t = f.theme;
        let (x0, x1) = (f.x0, f.x1);
        let sy = div_y + 1.0;
        let h = 26.0 + self.items.len() as f32 * 29.0;

        let label_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_BOLD,
            9.5,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;
        let chip_fmt = f.format(
            Face::Display,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            10.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            false,
        )?;
        let status_fmt = f.format(
            Face::Body,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            10.5,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
            true,
        )?;

        // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
        unsafe {
            f.brush.SetColor(&rgba(t.surface, 1.0));
            f.dc.FillRoundedRectangle(&rrect(x0, sy, x1, sy + h, CARD_R), &f.brush);
            f.brush.SetColor(&rgba(t.st_warn, 1.0));
        }
        icons::draw(f.dc, &f.brush, Icon::Star, x0 + 8.0, sy + 8.0, 10.0);
        draw_text(f.dc, &f.brush, &label_fmt, "FOKUS HARI INI", rect_f(x0 + 22.0, sy + 6.0, x1 - 40.0, sy + 20.0), rgba(t.muted, 1.0));
        draw_text(f.dc, &f.brush, &chip_fmt, &format!("{}/3", self.items.len()), rect_f(x1 - 30.0, sy + 6.0, x1 - 8.0, sy + 20.0), rgba(t.muted_2, 1.0));

        let hov = f.hovered();
        for (i, item) in self.items.iter().enumerate() {
            let ry = sy + 24.0 + i as f32 * 29.0;
            let cy = ry + 12.5;
            let dot = |cx: f32, r: f32| D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r };
            // SAFETY: f.dc and f.brush are valid inside BeginDraw/EndDraw.
            unsafe {
                f.brush.SetColor(&rgba(t.canvas, 1.0));
                f.dc.FillRoundedRectangle(&rrect(x0 + 8.0, ry, x1 - 8.0, ry + 25.0, 8.0), &f.brush);
                if hov == Some((0, i, 0)) {
                    f.brush.SetColor(&rgba(data::COLOR_HEX[4], 1.0));
                } else {
                    f.brush.SetColor(&rgba(t.ink, 0.15));
                }
                f.dc.FillEllipse(&dot(x0 + 23.0, 7.0), &f.brush);
                f.brush.SetColor(&rgba(item.swatch, 1.0));
                f.dc.FillEllipse(&dot(x0 + 40.0, 4.0), &f.brush);
                if hov == Some((2, i, 0)) {
                    f.brush.SetColor(&rgba(t.ink, 0.10));
                    f.dc.FillEllipse(&dot(x1 - 22.0, 8.0), &f.brush);
                }
            }
            draw_text(f.dc, &f.brush, &status_fmt, &item.title, rect_f(x0 + 50.0, ry, x1 - 36.0, ry + 25.0), rgba(t.ink, if hov == Some((1, i, 0)) { 0.85 } else { 1.0 }));
            // SAFETY: f.brush is valid inside BeginDraw/EndDraw.
            unsafe { f.brush.SetColor(&rgba(t.st_warn, 1.0)) };
            icons::draw(f.dc, &f.brush, Icon::Star, x1 - 27.0, cy - 5.0, 10.0);
            f.hit(0, i, 0, min_hit_box(x0 + 23.0, cy, 14.0));
            f.tip("Tandai selesai");
            f.hit(1, i, 0, [x0 + 46.0, ry, x1 - 36.0, ry + 25.0]);
            f.tip("Buka tugas");
            f.hit(2, i, 0, min_hit_box(x1 - 22.0, cy, 10.0));
            f.tip("Lepas dari Fokus hari ini");
        }

        f.top = sy + h + 9.0;
        Ok(())
    }

    fn click(&mut self, hit: Hit, _rect: [f32; 4], data: &Shared) -> Option<Action> {
        let id = &self.items.get(hit.a)?.id;
        match hit.kind {
            1 => return Some(Action::ShowTask(id.clone())),
            2 => {
                let rest = data.cache.starred_task_ids.iter().filter(|s| *s != id);
                return Some(Action::SetStarred(rest.cloned().collect()));
            }
            _ => {}
        }
        let item = self.items.remove(hit.a);
        Some(Action::SetDone {
            project_id: item.project_id,
            task_id: item.id,
            done: true,
        })
    }
}
