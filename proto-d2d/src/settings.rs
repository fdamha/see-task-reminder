//! Settings only the native app has, kept apart from `cache.json` (the old app rewrites that).

use std::path::PathBuf;

use crate::reminder::Times;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Resting on the notch also opens the panel; off (default) = click only.
    pub hover_open: bool,
    /// Animations (also needs the Windows "Animation effects" setting).
    pub effects: bool,
    /// Size of the whole panel in percent: one of `ZOOMS`.
    pub zoom: u8,
    /// When reminders sound.
    pub times: Times,
    /// A file note answered with "Sudah tahu" lights up again every hour. Default off.
    pub relight: bool,
    /// Notification sounds. Default on.
    pub sound: bool,
}

pub const ZOOMS: [u8; 3] = [100, 115, 130];

impl Default for Settings {
    fn default() -> Self {
        Self { hover_open: false, effects: true, zoom: 100, times: Times::default(), relight: false, sound: true }
    }
}

fn path() -> Option<PathBuf> {
    see_core::storage::app_data_dir().ok().map(|d| d.join("native.txt"))
}

fn parse(text: &str) -> Settings {
    let on = |key: &str| !text.lines().any(|l| l.trim() == format!("{key}=0"));
    let zoom = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("zoom=")?.parse().ok())
        .filter(|z| ZOOMS.contains(z))
        .unwrap_or(100);
    let hover_open = text.lines().any(|l| l.trim() == "hover_peek=1");
    let relight = text.lines().any(|l| l.trim() == "relight=1");
    let def = Times::default();
    let time = |key: &str, fallback: u16| {
        text.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')?.parse().ok()).filter(|m| *m < 24 * 60).unwrap_or(fallback)
    };
    let times = Times {
        day_before: time("day_before", def.day_before),
        morning: time("morning", def.morning),
        noon: time("noon", def.noon),
        afternoon: time("afternoon", def.afternoon),
        evening: time("evening", def.evening),
    };
    Settings { hover_open, effects: on("effects"), zoom, times, relight, sound: on("sound") }
}

fn serialize(s: Settings) -> String {
    let t = s.times;
    format!(
        "hover_peek={}\neffects={}\nzoom={}\nday_before={}\nmorning={}\nnoon={}\nafternoon={}\nevening={}\nrelight={}\nsound={}\n",
        s.hover_open as u8, s.effects as u8, s.zoom, t.day_before, t.morning, t.noon, t.afternoon, t.evening, s.relight as u8, s.sound as u8
    )
}

pub fn load() -> Settings {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map_or_else(Settings::default, |t| parse(&t))
}

pub fn save(s: Settings) {
    if let Some(p) = path() {
        let _ = std::fs::write(p, serialize(s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for s in [Settings::default(), Settings { hover_open: true, effects: false, zoom: 130, times: Times { morning: 8 * 60, ..Times::default() }, relight: true, sound: false }] {
            assert_eq!(parse(&serialize(s)), s);
        }
        assert_eq!(parse(""), Settings::default());
        // a file saved before there were sounds: everything kept, sounds on
        let old = parse("hover_peek=1\neffects=0\nzoom=115\nrelight=1\n");
        assert!(old.sound && old.hover_open && !old.effects && old.relight && old.zoom == 115);
        // the old key was on by default: it must not turn hover back on
        assert!(!parse("hover_open=1").hover_open);
    }
}
