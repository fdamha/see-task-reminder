//! Snooze choices and the date each choice means.

use chrono::{Datelike, Duration, NaiveDate};

#[derive(Clone, Copy)]
pub enum Choice {
    Today,
    Tomorrow,
    NextMonday,
    NoDate,
}

pub const ITEMS: [(Choice, &str); 4] = [
    (Choice::Today, "Hari ini"),
    (Choice::Tomorrow, "Besok"),
    (Choice::NextMonday, "Senin depan"),
    (Choice::NoDate, "Tanpa tanggal"),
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
