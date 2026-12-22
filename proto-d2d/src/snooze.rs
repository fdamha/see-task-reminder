//! Snooze choices: a native popup menu and the date each choice means.

use chrono::{Datelike, Duration, NaiveDate};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow, SetForegroundWindow,
    TrackPopupMenu, MF_STRING, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

#[derive(Clone, Copy)]
pub enum Choice {
    Today,
    Tomorrow,
    NextMonday,
    NoDate,
}

pub const ITEMS: [(Choice, PCWSTR); 4] = [
    (Choice::Today, w!("Hari ini")),
    (Choice::Tomorrow, w!("Besok")),
    (Choice::NextMonday, w!("Senin depan")),
    (Choice::NoDate, w!("Tanpa tanggal")),
];

/// New due date (YYYY-MM-DD, `None` = no date) for a choice made on `today`.
pub fn due_date(choice: Choice, today: &str) -> Option<String> {
    let day = NaiveDate::parse_from_str(today, "%Y-%m-%d").ok()?;
    let target = match choice {
        Choice::Today => day,
        Choice::Tomorrow => day + Duration::days(1),
        Choice::NextMonday => day + Duration::days(7 - day.weekday().num_days_from_monday() as i64),
        Choice::NoDate => return None,
    };
    Some(target.format("%Y-%m-%d").to_string())
}

/// Show the menu at the pointer. Focus goes back to whoever had it.
pub fn menu(hwnd: HWND) -> Option<Choice> {
    // SAFETY: the menu lives for this call only; pt is a valid out-pointer.
    let picked = unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, (_, label)) in ITEMS.iter().enumerate() {
            let _ = AppendMenuW(menu, MF_STRING, i + 1, *label);
        }
        let prev = GetForegroundWindow();
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, None, hwnd, None).0;
        let _ = DestroyMenu(menu);
        if prev != hwnd {
            crate::system::restore_focus(hwnd, prev);
        }
        picked
    };
    ITEMS.get((picked as usize).checked_sub(1)?).map(|i| i.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        // 2026-12-20 is a Sunday
        assert_eq!(due_date(Choice::Today, "2026-12-20").as_deref(), Some("2026-12-20"));
        assert_eq!(due_date(Choice::Tomorrow, "2026-12-31").as_deref(), Some("2027-01-01"));
        assert_eq!(due_date(Choice::NextMonday, "2026-12-20").as_deref(), Some("2026-12-21"));
        assert_eq!(due_date(Choice::NextMonday, "2026-12-21").as_deref(), Some("2026-12-28"));
        assert_eq!(due_date(Choice::NoDate, "2026-12-20"), None);
    }
}
