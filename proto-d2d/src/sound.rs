//! The "tetes" notification sounds: built into the exe and played by Windows.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_NOSTOP};

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    /// Rising: the notch starts breathing for a file's notes.
    Note,
    /// Falling: something was closed with notes still open (phase 18.4).
    #[allow(dead_code)]
    Left,
    /// Three notes: a deadline moment has come.
    Deadline,
}

fn wav(sound: Sound) -> &'static [u8] {
    match sound {
        Sound::Note => include_bytes!("../sounds/note.wav"),
        Sound::Left => include_bytes!("../sounds/left.wav"),
        Sound::Deadline => include_bytes!("../sounds/deadline.wav"),
    }
}

/// `on` = the setting, `here` = not locked or asleep, `quiet` = focus mode or a full screen app.
pub fn audible(on: bool, here: bool, quiet: bool) -> bool {
    on && here && !quiet
}

pub fn play(sound: Sound) {
    let mut flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
    // only a deadline may cut off a sound that is still playing
    if !matches!(sound, Sound::Deadline) {
        flags |= SND_NOSTOP;
    }
    // SAFETY: with SND_MEMORY the pointer is the WAV image itself; it is static, so it outlives the async play.
    let _ = unsafe { PlaySoundW(PCWSTR(wav(sound).as_ptr().cast()), None, flags) };
}

/// Going back and forth between windows within this time does not ring again.
const AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);

/// Which notes have had the notch lit lately, so each lighting rings once.
#[derive(Default)]
pub struct Lit(HashMap<String, Instant>);

impl Lit {
    /// Call for as long as the notch is lit. `true` = some of these have just started.
    pub fn starts<'a>(&mut self, ids: impl Iterator<Item = &'a str>, now: Instant) -> bool {
        let mut new = false;
        for id in ids {
            let last = self.0.insert(id.to_owned(), now);
            new |= last.is_none_or(|t| now.duration_since(t) > AGAIN_AFTER);
        }
        new
    }

    /// Call while the notch is out of sight: what was lit lately stays so, nothing new is marked.
    pub fn keep<'a>(&mut self, ids: impl Iterator<Item = &'a str>, now: Instant) {
        for id in ids {
            if let Some(t) = self.0.get_mut(id).filter(|t| now.duration_since(**t) <= AGAIN_AFTER) {
                *t = now;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_when_off_locked_or_busy() {
        assert!(audible(true, true, false));
        assert!(!audible(false, true, false));
        assert!(!audible(true, false, false));
        assert!(!audible(true, true, true));
    }

    #[test]
    fn rings_once_per_lighting() {
        let (mut lit, t0) = (Lit::default(), Instant::now());
        let at = |s| t0 + Duration::from_secs(s);
        assert!(lit.starts(["a"].into_iter(), at(0)));
        // still breathing, however long
        for s in (2..1200).step_by(2) {
            assert!(!lit.starts(["a"].into_iter(), at(s)));
        }
        // a second note on the same file
        assert!(lit.starts(["a", "b"].into_iter(), at(1200)));
        // away for a minute and back, then away for longer
        assert!(!lit.starts(["a"].into_iter(), at(1260)));
        assert!(lit.starts(["a"].into_iter(), at(1260 + 301)));
    }

    #[test]
    fn a_long_look_at_the_panel_is_not_a_new_lighting() {
        let (mut lit, t0) = (Lit::default(), Instant::now());
        let at = |s| t0 + Duration::from_secs(s);
        assert!(lit.starts(["a"].into_iter(), at(0)));
        for s in (2..900).step_by(2) {
            lit.keep(["a", "b"].into_iter(), at(s));
        }
        assert!(!lit.starts(["a"].into_iter(), at(900)));
        // a note first seen behind the panel still rings once the notch shows it
        assert!(lit.starts(["b"].into_iter(), at(900)));
        // and one that had long gone dark is not kept alive by the panel
        lit.keep(["a"].into_iter(), at(2000));
        assert!(lit.starts(["a"].into_iter(), at(2000)));
    }

    #[test]
    fn the_three_files_are_small_wavs() {
        for s in [Sound::Note, Sound::Left, Sound::Deadline] {
            assert!(wav(s).starts_with(b"RIFF") && wav(s).len() < 40_000, "{s:?}");
        }
    }
}
