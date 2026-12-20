//! Card data, scroll, hover and hit testing. Coordinates are panel-local DIPs
//! (origin = panel top-left). No Win32 here.

use crate::ui::{PANEL_H, PANEL_W};

pub const PAD: f32 = 16.0;
pub const GAP: f32 = 10.0;
/// Cards scroll below this line; the header above it stays put.
pub const GRID_TOP: f32 = 62.0;
pub const CARD_H: f32 = 148.0;

pub struct Task { pub title: String, pub done: bool }
pub struct Card { pub title: &'static str, pub accent: u32, pub tasks: Vec<Task> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Card(usize),
    Check { card: usize, task: usize },
    Title { card: usize, task: usize },
}

pub struct Model {
    pub cards: Vec<Card>,
    /// 0..=max_scroll()
    pub scroll: f32,
    pub hover: Option<Hit>,
}

/// [left, top, right, bottom] of card `i` in a 2-column grid, after scrolling.
pub fn card_rect(i: usize, scroll: f32) -> [f32; 4] {
    let w = (PANEL_W - 2.0 * PAD - GAP) * 0.5;
    let left = PAD + (i % 2) as f32 * (w + GAP);
    let top = GRID_TOP + (i / 2) as f32 * (CARD_H + GAP) - scroll;
    [left, top, left + w, top + CARD_H]
}

/// Center of the check circle of task `t` (0 or 1) in card `i`, after scrolling.
pub fn check_center(i: usize, t: usize, scroll: f32) -> (f32, f32) {
    let [left, top, _, _] = card_rect(i, scroll);
    (left + 19.0, top + 76.0 + t as f32 * 36.0)
}

/// Where the title of task `t` in card `i` is drawn (and edited).
pub fn title_rect(i: usize, t: usize, scroll: f32) -> [f32; 4] {
    let (cx, cy) = check_center(i, t, scroll);
    [cx + 13.0, cy - 14.0, card_rect(i, scroll)[2] - 10.0, cy + 14.0]
}

impl Model {
    /// Blank input keeps the old title.
    pub fn rename(&mut self, card: usize, task: usize, title: &str) {
        let title = title.trim();
        if !title.is_empty() {
            self.cards[card].tasks[task].title = title.to_owned();
        }
    }

    /// 20 dummy cards (Indonesian titles), 2 tasks each, distinct-ish accents.
    pub fn new() -> Self {
        const DATA: [(&str, u32, &str, &str); 20] = [
            ("Desain UI", 0x60A5FA, "Wireframe popup", "Skala tipografi"),
            ("Backend API", 0x34D399, "Endpoint auth", "Cache respons"),
            ("Rilis v2", 0xFBBF24, "Catatan rilis", "Uji regresi"),
            ("Pemasaran", 0xF472B6, "Draf pengumuman", "Materi visual"),
            ("Dokumentasi", 0xA78BFA, "Panduan singkat", "Contoh setelan"),
            ("Keamanan", 0xFB7185, "Audit izin", "Rotasi kunci"),
            ("Basis Data", 0x38BDF8, "Indeks kueri", "Skema migrasi"),
            ("Notifikasi", 0x4ADE80, "Suara pengingat", "Jadwal tunda"),
            ("Sinkronisasi", 0xFACC15, "Cek konflik", "Antrean offline"),
            ("Aksesibilitas", 0xE879F9, "Fokus keyboard", "Kontras teks"),
            ("Performa", 0x2DD4BF, "Kurangi alokasi", "Profil render"),
            ("Lokalisasi", 0xFB923C, "String menu", "Format tanggal"),
            ("Analitik", 0x818CF8, "Pelacakan galat", "Laporan mingguan"),
            ("Pengujian", 0xA3E635, "Uji unit model", "Skenario scroll"),
            ("Onboarding", 0xF43F5E, "Tur singkat", "Daftar contoh"),
            ("Integrasi", 0x22D3EE, "OAuth token", "Refresh otomatis"),
            ("Cadangan", 0xC084FC, "Ekspor JSON", "Uji pemulihan"),
            ("Tema Warna", 0xF59E0B, "Mode gelap", "Aksen kartu"),
            ("Instalasi", 0x10B981, "Paket MSI", "Auto-start"),
            ("Umpan Balik", 0xEC4899, "Form laporan", "Tinjau isu"),
        ];
        let cards = DATA
            .into_iter()
            .map(|(title, accent, t0, t1)| Card {
                title,
                accent,
                tasks: vec![
                    Task { title: t0.into(), done: false },
                    Task { title: t1.into(), done: false },
                ],
            })
            .collect();
        Self { cards, scroll: 0.0, hover: None }
    }

    pub fn max_scroll(&self) -> f32 {
        let rows = self.cards.len().div_ceil(2);
        if rows == 0 {
            return 0.0;
        }
        let bottom = GRID_TOP + rows as f32 * CARD_H + (rows - 1) as f32 * GAP;
        (bottom + PAD - PANEL_H).max(0.0)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if y < GRID_TOP || y > PANEL_H {
            return None;
        }
        for (i, card) in self.cards.iter().enumerate() {
            let [l, t, r, b] = card_rect(i, self.scroll);
            if x >= l && x <= r && y >= t && y <= b {
                for ti in 0..card.tasks.len() {
                    let (cx, cy) = check_center(i, ti, self.scroll);
                    if (y - cy).abs() <= 16.0 {
                        return Some(if x <= cx + 13.0 {
                            Hit::Check { card: i, task: ti }
                        } else {
                            Hit::Title { card: i, task: ti }
                        });
                    }
                }
                return Some(Hit::Card(i));
            }
        }
        None
    }

    /// None = pointer left. Returns true if hover changed.
    pub fn set_hover(&mut self, pos: Option<(f32, f32)>) -> bool {
        let next = pos.and_then(|(x, y)| self.hit(x, y));
        let changed = next != self.hover;
        self.hover = next;
        changed
    }

    /// Toggles a task when its check circle is hit. Returns true if changed.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        if let Some(Hit::Check { card, task }) = self.hit(x, y) {
            let t = &mut self.cards[card].tasks[task];
            t.done = !t.done;
            return true;
        }
        false
    }

    /// Positive = content moves up. Clamped. Returns true if changed.
    pub fn scroll_by(&mut self, delta: f32) -> bool {
        let next = (self.scroll + delta).clamp(0.0, self.max_scroll());
        let changed = next != self.scroll;
        self.scroll = next;
        changed
    }

    pub fn remaining(&self) -> usize {
        self.cards.iter().flat_map(|c| &c.tasks).filter(|t| !t.done).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_is_clamped() {
        let mut m = Model::new();
        assert!(!m.scroll_by(-10.0));
        assert_eq!(m.scroll, 0.0);
        assert!(m.scroll_by(10_000.0));
        assert_eq!(m.scroll, m.max_scroll());
        let last_bottom = card_rect(m.cards.len() - 1, m.scroll)[3];
        assert_eq!(last_bottom, PANEL_H - PAD);
    }

    #[test]
    fn check_click_toggles_task() {
        let mut m = Model::new();
        let before = m.remaining();
        let (cx, cy) = check_center(0, 1, m.scroll);
        assert!(m.click(cx, cy));
        assert!(m.cards[0].tasks[1].done);
        assert_eq!(m.remaining(), before - 1);
        assert_eq!(m.hit(cx + 80.0, cy), Some(Hit::Title { card: 0, task: 1 }));
        assert!(m.click(cx, cy + 15.0));
        assert!(!m.cards[0].tasks[1].done);
        assert_eq!(m.remaining(), before);
    }

    #[test]
    fn rename_trims_and_ignores_blank() {
        let mut m = Model::new();
        m.rename(0, 0, "  Baru  ");
        m.rename(0, 0, "   ");
        assert_eq!(m.cards[0].tasks[0].title, "Baru");
    }

    #[test]
    fn header_click_is_ignored() {
        let mut m = Model::new();
        m.scroll_by(50.0);
        let (cx, cy) = check_center(0, 0, m.scroll);
        assert_eq!(m.hit(cx, GRID_TOP - 1.0), None);
        assert!(!m.click(cx, cy.min(GRID_TOP - 1.0)));
    }
}
