//! Pure quick-add parsers for notes, to-dos, and Indonesian trailing date and time tokens.

use chrono::{Datelike, Duration, NaiveDate};

const SHORT_MONTHS_ID: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Tokens the user dismissed (typed but to be kept as plain text).
#[derive(Clone, Copy, Default, Debug)]
pub struct Dismiss {
    pub project: bool,
    pub date: bool,
    pub time: bool,
    pub star: bool,
}

/// What the first quick-add line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// The line without the accepted tokens.
    pub title: String,
    /// Index into the `projects` titles given to `parse_line`.
    pub project: Option<usize>,
    pub date: Option<ParsedTodoDateToken>,
    pub time: Option<ParsedTime>,
    pub starred: bool,
}

#[derive(Clone, Copy)]
enum SpanKind {
    Project,
    Date,
    Time,
    Star,
}

fn compact_lower(s: &str) -> (String, String) {
    let lower = s.trim().to_lowercase();
    let compact: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
    (lower, compact)
}

fn match_project_by_tag(raw_tag: &str, projects: &[&str]) -> Option<usize> {
    let query = raw_tag.trim().to_lowercase();
    if query.is_empty() || projects.is_empty() {
        return None;
    }

    for (i, title) in projects.iter().enumerate() {
        let (lower, compact) = compact_lower(title);
        if lower == query || compact == query {
            return Some(i);
        }
    }

    let mut prefix_match = None;
    let mut prefix_count = 0usize;
    for (i, title) in projects.iter().enumerate() {
        let (lower, compact) = compact_lower(title);
        if lower.starts_with(&query) || compact.starts_with(&query) {
            prefix_match = Some(i);
            prefix_count += 1;
        }
    }
    if prefix_count == 1 {
        return prefix_match;
    }

    let mut word_match = None;
    let mut word_count = 0usize;
    for (i, title) in projects.iter().enumerate() {
        let lower = title.trim().to_lowercase();
        if lower.split_whitespace().any(|w| w.starts_with(&query)) {
            word_match = Some(i);
            word_count += 1;
        }
    }
    if word_count == 1 {
        return word_match;
    }

    None
}

/// Read trailing `!`, `#category` (trailing or inline) and (when `parse_date`) date and time tokens.
pub fn parse_line(line: &str, projects: &[&str], today: &str, parse_date: bool, dismiss: Dismiss) -> Tokens {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Tokens { title: String::new(), project: None, date: None, time: None, starred: false };
    }

    let mut working = trimmed;
    let mut project: Option<usize> = None;
    let mut date: Option<ParsedTodoDateToken> = None;
    let mut time: Option<ParsedTime> = None;
    let mut starred = false;
    // a timed task needs a date, so no time without a valid `today`
    let parse_time = parse_date && NaiveDate::parse_from_str(today, "%Y-%m-%d").is_ok();
    let mut spans: Vec<(SpanKind, usize, usize)> = Vec::new();

    for _ in 0..4 {
        if !starred {
            if let Some((before, "!", tok_start)) = split_last_token(working) {
                starred = true;
                spans.push((SpanKind::Star, tok_start, tok_start + 1));
                working = before;
                continue;
            }
        }

        if project.is_none() {
            if let Some((before, word, tok_start)) = split_last_token(working) {
                if let Some(tag) = word.strip_prefix('#') {
                    if !tag.is_empty() && !tag.contains('#') {
                        if let Some(idx) = match_project_by_tag(tag, projects) {
                            project = Some(idx);
                            spans.push((SpanKind::Project, tok_start, tok_start + word.len()));
                            working = before;
                            continue;
                        }
                    }
                }
            }
        }

        if parse_date && date.is_none() {
            if let Some(parsed_date) = parse_todo_date_token(working, today) {
                let end = working.len();
                let start = end.saturating_sub(parsed_date.raw_token.len());
                let next_len = working[..start].trim_end().len();
                date = Some(parsed_date);
                spans.push((SpanKind::Date, start, end));
                working = &trimmed[..next_len];
                continue;
            }
        }

        if parse_time && time.is_none() {
            if let Some((parsed_time, start)) = parse_time_token(working) {
                spans.push((SpanKind::Time, start, working.len()));
                time = Some(parsed_time);
                working = working[..start].trim_end();
                continue;
            }
        }

        break;
    }

    // Inline #tag fallback when no trailing project tag matched.
    if project.is_none() && !projects.is_empty() {
        let mut idx = 0usize;
        while let Some(ch) = working[idx..].chars().next() {
            if ch.is_whitespace() {
                idx += ch.len_utf8();
                continue;
            }
            let tok_start = idx;
            while let Some(c) = working[idx..].chars().next() {
                if c.is_whitespace() {
                    break;
                }
                idx += c.len_utf8();
            }
            let tok_end = idx;
            let raw_token = &working[tok_start..tok_end];
            if let Some(tag) = raw_token.strip_prefix('#') {
                if !tag.is_empty() && !tag.contains('#') {
                    if let Some(proj_idx) = match_project_by_tag(tag, projects) {
                        let has_rest = !working[..tok_start].trim().is_empty()
                            || !working[tok_end..].trim().is_empty();
                        if has_rest {
                            project = Some(proj_idx);
                            spans.push((SpanKind::Project, tok_start, tok_end));
                            break;
                        }
                    }
                }
            }
        }
    }

    spans.retain(|&(kind, _, _)| match kind {
        SpanKind::Project => !dismiss.project,
        SpanKind::Date => !dismiss.date,
        SpanKind::Time => !dismiss.time,
        SpanKind::Star => !dismiss.star,
    });
    spans.sort_unstable_by(|a, b| b.1.cmp(&a.1));

    let mut clean = trimmed.to_owned();
    for (_, start, end) in spans {
        clean.replace_range(start..end, "");
    }
    let collapsed = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = if collapsed.is_empty() { trimmed.to_owned() } else { collapsed };

    Tokens {
        title,
        project: if dismiss.project { None } else { project },
        date: if dismiss.date { None } else { date },
        time: if dismiss.time { None } else { time },
        starred: if dismiss.star { false } else { starred },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedNote {
    pub title: String,
    pub notes: String,
    pub subtasks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTodo {
    pub title: String,
    pub notes: String,
    pub subtasks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTodoDateToken {
    pub clean_title: String,
    pub due_date: String,
    pub label: String,
    pub raw_token: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTime {
    /// 24-hour "HH:MM".
    pub hhmm: String,
    /// "14.30"
    pub label: String,
    pub raw_token: String,
}

/// A trailing "jam 14", "jam 14.30" or "pukul 9:05" with a title before it, and where it starts.
fn parse_time_token(line: &str) -> Option<(ParsedTime, usize)> {
    let (before, clock, _) = split_last_token(line)?;
    let (_, word, start) = split_last_token(before)?;
    if !word.eq_ignore_ascii_case("jam") && !word.eq_ignore_ascii_case("pukul") {
        return None;
    }
    let (h, m) = clock.split_once(['.', ':']).unwrap_or((clock, "00"));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !(1..=2).contains(&h.len()) || m.len() != 2 || !digits(h) || !digits(m) {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    if h > 23 || m > 59 {
        return None;
    }
    let token = ParsedTime {
        hhmm: format!("{h:02}:{m:02}"),
        label: format!("{h:02}.{m:02}"),
        raw_token: line[start..].trim_end().to_owned(),
    };
    Some((token, start))
}

/// Text of the date pill: the date, or "Besok · 14.00" when a time was typed.
pub fn when_label(date: Option<&ParsedTodoDateToken>, time: Option<&ParsedTime>) -> Option<String> {
    let Some(time) = time else {
        return date.map(|d| d.label.clone());
    };
    let day = date.map_or("Hari ini", |d| d.label.split(" · ").next().unwrap_or(&d.label));
    Some(format!("{day} · {}", time.label))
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
        let (rest, subtasks) = split_body(&lines[1..]);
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
    let lines: Vec<&str> = raw.trim().lines().collect();
    let title = lines.first().map_or("", |l| l.trim()).to_owned();
    let (notes, subtasks) = split_body(lines.get(1..).unwrap_or_default());
    ParsedTodo { title, notes, subtasks }
}

/// Lines under the title: "- x" / "* x" are subtasks, the rest are notes.
fn split_body(lines: &[&str]) -> (String, Vec<String>) {
    let mut notes = Vec::new();
    let mut subtasks = Vec::new();
    for &line in lines {
        match strip_note_bullet(line.trim()) {
            Some(item) => subtasks.push(item.to_owned()),
            None => notes.push(line),
        }
    }
    (notes.join("\n").trim().to_owned(), subtasks)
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
        let t = parse_todo_quick_add("Rilis v1\n\n- Build\n* Test\nDeploy\n");
        assert_eq!(t.title, "Rilis v1");
        assert_eq!(t.notes, "Deploy");
        assert_eq!(t.subtasks, vec!["Build", "Test"]);

        let t = parse_todo_quick_add("Listrik\nCoba dari mas dedy");
        assert_eq!((t.title.as_str(), t.notes.as_str()), ("Listrik", "Coba dari mas dedy"));
        assert!(t.subtasks.is_empty());
    }

    #[test]
    fn parse_line_trailing_tokens_any_order() {
        let projects = ["Kerja", "Daftar Belanja", "Keluarga"];
        let t = parse_line("Kirim invoice #kerja besok !", &projects, TODAY, true, Dismiss::default());
        assert_eq!(t.title, "Kirim invoice");
        assert_eq!(t.project, Some(0));
        assert_eq!(t.date.as_ref().unwrap().due_date, "2026-12-21");
        assert!(t.starred);

        let t2 = parse_line("Beli telur ! #belanja lusa", &projects, TODAY, true, Dismiss::default());
        assert_eq!(t2.title, "Beli telur");
        assert_eq!(t2.project, Some(1));
        assert_eq!(t2.date.as_ref().unwrap().due_date, "2026-12-22");
        assert!(t2.starred);
    }

    #[test]
    fn parse_line_inline_and_prefix_and_ambiguous_tags() {
        let projects = ["Kerja", "Keluarga", "Daftar Belanja"];
        let inline = parse_line("Rapat #kerja jam 10", &projects, TODAY, true, Dismiss::default());
        assert_eq!(inline.title, "Rapat");
        assert_eq!(inline.project, Some(0));
        assert_eq!(inline.time.as_ref().unwrap().hhmm, "10:00");

        let leading = parse_line("#daftarbelanja Beli roti", &projects, TODAY, false, Dismiss::default());
        assert_eq!(leading.title, "Beli roti");
        assert_eq!(leading.project, Some(2));

        let ambig = parse_line("Catatan #k", &projects, TODAY, false, Dismiss::default());
        assert_eq!(ambig.title, "Catatan #k");
        assert_eq!(ambig.project, None);

        let unique_prefix = parse_line("Catatan #kel", &projects, TODAY, false, Dismiss::default());
        assert_eq!(unique_prefix.title, "Catatan");
        assert_eq!(unique_prefix.project, Some(1));
    }

    #[test]
    fn parse_line_requires_remaining_title_and_respects_parse_date() {
        let projects = ["Kerja"];
        let only_tag = parse_line("#kerja", &projects, TODAY, true, Dismiss::default());
        assert_eq!(only_tag.title, "#kerja");
        assert_eq!(only_tag.project, None);

        let only_star = parse_line("!", &projects, TODAY, true, Dismiss::default());
        assert_eq!(only_star.title, "!");
        assert!(!only_star.starred);

        let note_mode = parse_line("Ide #kerja besok !", &projects, TODAY, false, Dismiss::default());
        assert_eq!(note_mode.title, "Ide besok");
        assert_eq!(note_mode.project, Some(0));
        assert!(note_mode.date.is_none());
        assert!(note_mode.starred);
    }

    #[test]
    fn parse_line_dismiss_keeps_tokens_in_title() {
        let projects = ["Kerja"];
        let d = parse_line(
            "Kirim laporan #kerja besok !",
            &projects,
            TODAY,
            true,
            Dismiss { project: true, star: true, ..Dismiss::default() },
        );
        assert_eq!(d.title, "Kirim laporan #kerja !");
        assert_eq!(d.project, None);
        assert_eq!(d.date.as_ref().unwrap().due_date, "2026-12-21");
        assert!(!d.starred);
    }

    fn line(text: &str) -> Tokens {
        parse_line(text, &["Kerja"], TODAY, true, Dismiss::default())
    }

    #[test]
    fn time_token_forms() {
        for (text, hhmm) in [
            ("Rapat jam 14", "14:00"),
            ("Rapat jam 14.30", "14:30"),
            ("Rapat JAM 14:30", "14:30"),
            ("Rapat Pukul 9", "09:00"),
            ("Rapat jam 0.05", "00:05"),
            ("Rapat jam 23:59", "23:59"),
        ] {
            let t = line(text);
            assert_eq!(t.title, "Rapat", "{text}");
            assert_eq!(t.time.unwrap().hhmm, hhmm, "{text}");
        }
        assert_eq!(line("Rapat pukul 9").time.unwrap().label, "09.00");
    }

    #[test]
    fn time_token_invalid_stays_in_title() {
        for text in ["Rapat jam 24", "Rapat jam 14.60", "Rapat jam 14.5", "Rapat jam 123", "Rapat 14.30"] {
            let t = line(text);
            assert_eq!(t.title, text);
            assert!(t.time.is_none(), "{text}");
        }
        assert!(line("jam 14").time.is_none());
        assert_eq!(line("jam 14").title, "jam 14");
        assert!(parse_line("Ide jam 14", &[], TODAY, false, Dismiss::default()).time.is_none());
        assert!(parse_line("Ide jam 14", &[], "", true, Dismiss::default()).time.is_none());
    }

    #[test]
    fn time_token_any_order_and_dismiss() {
        for text in ["Rapat jam 14 besok #kerja !", "Rapat ! #kerja besok jam 14"] {
            let t = line(text);
            assert_eq!(t.title, "Rapat", "{text}");
            assert_eq!(t.project, Some(0));
            assert!(t.starred);
            assert_eq!(t.date.as_ref().unwrap().due_date, "2026-12-21");
            assert_eq!(when_label(t.date.as_ref(), t.time.as_ref()).unwrap(), "Besok · 14.00");
        }
        let today = line("Rapat jam 14");
        assert_eq!(when_label(today.date.as_ref(), today.time.as_ref()).unwrap(), "Hari ini · 14.00");

        let dismiss = Dismiss { time: true, ..Dismiss::default() };
        let d = parse_line("Rapat besok jam 14", &[], TODAY, true, dismiss);
        assert_eq!(d.title, "Rapat jam 14");
        assert!(d.time.is_none());
        assert_eq!(d.date.unwrap().due_date, "2026-12-21");
    }
}
