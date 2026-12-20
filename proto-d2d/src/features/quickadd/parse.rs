//! Pure quick-add parsers for notes, to-dos, and Indonesian trailing date tokens.

use chrono::{Datelike, Duration, NaiveDate};

const SHORT_MONTHS_ID: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedNote {
    pub title: String,
    pub notes: String,
    pub subtasks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTodo {
    pub title: String,
    pub subtasks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTodoDateToken {
    pub clean_title: String,
    pub due_date: String,
    pub label: String,
    pub raw_token: String,
}

fn weekday_id(lower: &str) -> Option<(u32, &'static str)> {
    match lower {
        "minggu" => Some((0, "Minggu")),
        "senin" => Some((1, "Senin")),
        "selasa" => Some((2, "Selasa")),
        "rabu" => Some((3, "Rabu")),
        "kamis" => Some((4, "Kamis")),
        "jumat" => Some((5, "Jumat")),
        "sabtu" => Some((6, "Sabtu")),
        _ => None,
    }
}

fn format_short_date_id(date: NaiveDate) -> String {
    format!("{} {}", date.day(), SHORT_MONTHS_ID[date.month0() as usize])
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map_or(30, |d| d.day())
}

fn resolve_next_day_of_month(base: NaiveDate, target_day: u32) -> Option<NaiveDate> {
    if !(1..=31).contains(&target_day) {
        return None;
    }
    let y0 = base.year();
    let m0 = base.month0();
    if target_day >= base.day() && target_day <= days_in_month(y0, m0 + 1) {
        return NaiveDate::from_ymd_opt(y0, m0 + 1, target_day);
    }
    for offset in 1..=12u32 {
        let total = m0 + offset;
        let y = y0 + (total / 12) as i32;
        let m = (total % 12) + 1;
        if target_day <= days_in_month(y, m) {
            return NaiveDate::from_ymd_opt(y, m, target_day);
        }
    }
    None
}

fn split_last_token(s: &str) -> Option<(&str, &str, usize)> {
    let end = s.trim_end();
    let ws_idx = end.rfind(char::is_whitespace)?;
    let ws_len = end[ws_idx..].chars().next()?.len_utf8();
    let word = &end[ws_idx + ws_len..];
    let before = end[..ws_idx].trim_end();
    if before.is_empty() || word.is_empty() {
        return None;
    }
    Some((before, word, ws_idx + ws_len))
}

/// Parses a trailing date token from the first line relative to `today` ("YYYY-MM-DD").
pub fn parse_todo_date_token(first_line: &str, today: &str) -> Option<ParsedTodoDateToken> {
    let trimmed = first_line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = NaiveDate::parse_from_str(today, "%Y-%m-%d").ok()?;
    let (before1, w1, idx1) = split_last_token(trimmed)?;
    let lower1 = w1.to_lowercase();

    let (clean_title, raw_token, target, prefix) = if lower1 == "besok" {
        (before1, &trimmed[idx1..], base.checked_add_signed(Duration::days(1)), "Besok")
    } else if lower1 == "lusa" {
        (before1, &trimmed[idx1..], base.checked_add_signed(Duration::days(2)), "Lusa")
    } else if let Some(digits) = lower1.strip_prefix('+') {
        if (1..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
            let n: i64 = digits.parse().ok()?;
            if !(1..=365).contains(&n) {
                return None;
            }
            let prefix = format!("+{n}h");
            let target = base.checked_add_signed(Duration::days(n))?;
            let short = format_short_date_id(target);
            return Some(ParsedTodoDateToken {
                clean_title: before1.to_owned(),
                due_date: target.format("%Y-%m-%d").to_string(),
                label: format!("{prefix} · {short}"),
                raw_token: trimmed[idx1..].to_owned(),
            });
        }
        return None;
    } else if let Some((day_idx, label)) = weekday_id(&lower1) {
        let diff = (day_idx + 7 - base.weekday().num_days_from_sunday()) % 7;
        let ahead = if diff == 0 { 7 } else { diff };
        (before1, &trimmed[idx1..], base.checked_add_signed(Duration::days(ahead as i64)), label)
    } else if let Some((before2, w2, idx2)) = split_last_token(before1) {
        if w2.eq_ignore_ascii_case("hari") && lower1 == "ini" {
            (before2, &trimmed[idx2..], Some(base), "Hari ini")
        } else if w2.eq_ignore_ascii_case("tgl")
            && (1..=2).contains(&w1.len())
            && w1.bytes().all(|b| b.is_ascii_digit())
        {
            let day: u32 = w1.parse().ok()?;
            (before2, &trimmed[idx2..], resolve_next_day_of_month(base, day), "")
        } else {
            return None;
        }
    } else {
        return None;
    };

    let target = target?;
    let short = format_short_date_id(target);
    let label = if prefix.is_empty() { short } else { format!("{prefix} · {short}") };
    Some(ParsedTodoDateToken {
        clean_title: clean_title.to_owned(),
        due_date: target.format("%Y-%m-%d").to_string(),
        label,
        raw_token: raw_token.to_owned(),
    })
}

fn strip_note_bullet(s: &str) -> Option<&str> {
    let rest = s.strip_prefix('-').or_else(|| s.strip_prefix('*'))?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let item = rest.trim();
    (!item.is_empty()).then_some(item)
}

pub fn parse_note_quick_add(raw: &str) -> ParsedNote {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ParsedNote { title: String::new(), notes: String::new(), subtasks: Vec::new() };
    }
    let lines: Vec<&str> = trimmed.lines().collect();
    if lines.len() > 1 {
        let title = lines[0].trim().to_owned();
        let mut note_lines = Vec::new();
        let mut subtasks = Vec::new();
        for &line in &lines[1..] {
            if let Some(item) = strip_note_bullet(line.trim()) {
                subtasks.push(item.to_owned());
            } else {
                note_lines.push(line);
            }
        }
        let rest = note_lines.join("\n").trim().to_owned();
        let notes = if !rest.is_empty() {
            rest
        } else if !subtasks.is_empty() {
            String::new()
        } else {
            title.clone()
        };
        return ParsedNote { title, notes, subtasks };
    }
    let title = trimmed.split_whitespace().take(5).collect::<Vec<_>>().join(" ");
    ParsedNote { title, notes: trimmed.to_owned(), subtasks: Vec::new() }
}

pub fn parse_todo_quick_add(raw: &str) -> ParsedTodo {
    let lines: Vec<&str> = raw.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return ParsedTodo { title: String::new(), subtasks: Vec::new() };
    }
    let title = lines[0].to_owned();
    let subtasks = lines[1..]
        .iter()
        .filter_map(|line| {
            let s = match line.strip_prefix('-').or_else(|| line.strip_prefix('*')) {
                Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => rest.trim(),
                _ => line,
            };
            (!s.is_empty()).then(|| s.to_owned())
        })
        .collect();
    ParsedTodo { title, subtasks }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-20 is a Sunday.
    const TODAY: &str = "2026-12-20";

    #[test]
    fn date_token_besok_lusa_plus() {
        let b = parse_todo_date_token("Beli susu besok", TODAY).unwrap();
        assert_eq!(b.clean_title, "Beli susu");
        assert_eq!(b.due_date, "2026-12-21");
        assert_eq!(b.label, "Besok · 21 Des");

        let l = parse_todo_date_token("Kirim laporan lusa", TODAY).unwrap();
        assert_eq!(l.due_date, "2026-12-22");
        assert_eq!(l.label, "Lusa · 22 Des");

        let p = parse_todo_date_token("Follow up +3", TODAY).unwrap();
        assert_eq!(p.clean_title, "Follow up");
        assert_eq!(p.due_date, "2026-12-23");
        assert_eq!(p.label, "+3h · 23 Des");

        assert!(parse_todo_date_token("Bad +0", TODAY).is_none());
        assert!(parse_todo_date_token("Bad +366", TODAY).is_none());
    }

    #[test]
    fn date_token_weekday_same_day_is_next_week() {
        let same = parse_todo_date_token("Rapat minggu", TODAY).unwrap();
        assert_eq!(same.due_date, "2026-12-27");
        assert_eq!(same.label, "Minggu · 27 Des");

        let mon = parse_todo_date_token("Standup Senin", TODAY).unwrap();
        assert_eq!(mon.due_date, "2026-12-21");
        assert_eq!(mon.label, "Senin · 21 Des");
    }

    #[test]
    fn date_token_tgl_wraps_to_next_month() {
        let future = parse_todo_date_token("Bayar kos tgl 25", TODAY).unwrap();
        assert_eq!(future.due_date, "2026-12-25");
        assert_eq!(future.label, "25 Des");

        let past = parse_todo_date_token("Tagihan tgl 5", TODAY).unwrap();
        assert_eq!(past.due_date, "2027-01-05");
        assert_eq!(past.label, "5 Jan");

        assert!(parse_todo_date_token("Salah tgl 32", TODAY).is_none());
    }

    #[test]
    fn date_token_only_without_title_is_none() {
        assert!(parse_todo_date_token("besok", TODAY).is_none());
        assert!(parse_todo_date_token("hari ini", TODAY).is_none());
        assert!(parse_todo_date_token("tgl 10", TODAY).is_none());
        assert!(parse_todo_date_token("   +3  ", TODAY).is_none());
        assert!(parse_todo_date_token("senin", TODAY).is_none());
    }

    #[test]
    fn note_single_line_uses_first_five_words_as_title() {
        let n = parse_note_quick_add("satu dua tiga empat lima enam tujuh");
        assert_eq!(n.title, "satu dua tiga empat lima");
        assert_eq!(n.notes, "satu dua tiga empat lima enam tujuh");
        assert!(n.subtasks.is_empty());
    }

    #[test]
    fn note_multiline_with_bullets() {
        let n = parse_note_quick_add("Belanja mingguan\n- Telur\n* Susu\nCatatan tambahan");
        assert_eq!(n.title, "Belanja mingguan");
        assert_eq!(n.notes, "Catatan tambahan");
        assert_eq!(n.subtasks, vec!["Telur", "Susu"]);

        let bullets_only = parse_note_quick_add("Checklist\n- A\n- B");
        assert_eq!(bullets_only.title, "Checklist");
        assert_eq!(bullets_only.notes, "");
        assert_eq!(bullets_only.subtasks, vec!["A", "B"]);
    }

    #[test]
    fn todo_with_subtasks() {
        let t = parse_todo_quick_add("Rilis v1\n\n- Build\n* Test\n-\nDeploy\n");
        assert_eq!(t.title, "Rilis v1");
        assert_eq!(t.subtasks, vec!["Build", "Test", "Deploy"]);
    }
}
