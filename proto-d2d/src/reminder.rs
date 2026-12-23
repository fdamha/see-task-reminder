//! Deadline reminders: which moments a task is reminded at, and what is still unanswered.
//! The clock is passed in, so the rules are tested without waiting.

use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use see_core::models::{AppCache, TaskItem};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Reminder moments that can be changed in Settings, as minutes after midnight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Times {
    /// The day before the date (H-1).
    pub day_before: u16,
    /// Morning of the date; also the next morning after an unanswered day.
    pub morning: u16,
    pub noon: u16,
    pub afternoon: u16,
    pub evening: u16,
}

impl Default for Times {
    fn default() -> Self {
        Self { day_before: 16 * 60, morning: 9 * 60, noon: 12 * 60 + 30, afternoon: 16 * 60, evening: 19 * 60 + 30 }
    }
}

/// One task with a reminder the user has not answered.
#[derive(Clone, PartialEq, Debug)]
pub struct Alert {
    pub task_id: String,
    pub title: String,
    /// Short "when": "Hari ini", "Besok", "Jam 14.00", "Belum selesai".
    pub label: String,
}

/// A midnight moment older than this is dropped: the laptop was not on.
const MIDNIGHT_GRACE_MIN: i64 = 10;
/// The saved cursor is refreshed when it lags this far behind.
const SAVE_EVERY_SEC: i64 = 60;
/// Notification text limit, in UTF-16 units (kept strictly below).
const TEXT_LIMIT: usize = 200;
/// Answers are kept this long after the date, so "Urungkan" finds them again.
const KEEP_DAYS: i64 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Normal,
    /// 00:00 after the date: only while the laptop is on.
    Midnight,
    /// One hour before a timed task: sounds even after "Sudah tahu".
    HourBefore,
}

/// chrono is built without serde, so moments are stored as text.
const STAMP: &str = "%Y-%m-%dT%H:%M:%S";

fn parse_stamp(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, STAMP).ok()
}

/// The date and time a delivery or a silence belongs to.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct When {
    due: String,
    time: Option<String>,
    /// Only to find the task again when Google replaces its temporary id.
    #[serde(default)]
    title: String,
}

/// A rename does not bring an answered reminder back.
impl PartialEq for When {
    fn eq(&self, other: &Self) -> bool {
        self.due == other.due && self.time == other.time
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Delivery {
    when: When,
    /// Moment of the last delivery; decides the label.
    at: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// The last moment checked; `None` before the first run.
    cursor: Option<String>,
    active: BTreeMap<String, Delivery>,
    silenced: BTreeMap<String, When>,
    /// Timed tasks whose "T - 1h" (or less) has been announced.
    last_hour: BTreeMap<String, When>,
}

#[derive(Default)]
pub struct Reminder {
    state: State,
    /// `None` = memory only (tests).
    path: Option<PathBuf>,
    /// Cursor as last written to disk.
    saved: Option<NaiveDateTime>,
}

fn at_minutes(day: NaiveDate, minutes: u16) -> NaiveDateTime {
    day.and_time(NaiveTime::MIN) + Duration::minutes(minutes.into())
}

/// Due date and time of a task that can be reminded at all.
fn when_of(cache: &AppCache, task: &TaskItem) -> Option<(When, NaiveDate, Option<NaiveTime>)> {
    if task.completed || task.parent_id.is_some() {
        return None;
    }
    let due = task.due_date.as_ref()?;
    let day = NaiveDate::parse_from_str(due, "%Y-%m-%d").ok()?;
    let time = cache.task_times.get(&task.id).and_then(|t| NaiveTime::parse_from_str(t, "%H:%M").ok());
    let when = When { due: due.clone(), time: time.map(|t| t.format("%H:%M").to_string()), title: task.title.clone() };
    Some((when, day, time))
}

/// Every moment of one task, sorted, all after its creation.
fn schedule(day: NaiveDate, time: Option<NaiveTime>, created: Option<NaiveDateTime>, times: Times) -> Vec<(NaiveDateTime, Kind)> {
    use Kind::{HourBefore, Midnight, Normal};
    let (Some(before), Some(after)) = (day.pred_opt(), day.succ_opt()) else { return Vec::new() };
    let morning = at_minutes(day, times.morning);
    let chain = [
        (at_minutes(day, times.noon), Normal),
        (at_minutes(day, times.afternoon), Normal),
        (at_minutes(day, times.evening), Normal),
        (at_minutes(after, 0), Midnight),
        (at_minutes(after, times.morning), Normal),
    ];
    let mut list = Vec::new();
    if let Some(made) = created.filter(|c| c.date() == day) {
        let first = match made.hour() * 60 + made.minute() {
            m if m < 11 * 60 => 0,
            m if m < 15 * 60 => 1,
            m if m < 18 * 60 + 30 => 2,
            _ => 3,
        };
        list.extend_from_slice(&chain[first..]);
    } else {
        list.push((at_minutes(before, times.day_before), Normal));
        list.push((morning, Normal));
        list.extend_from_slice(&chain);
    }
    if let Some(time) = time {
        list.push((day.and_time(time) - Duration::hours(1), HourBefore));
    }
    list.retain(|(m, _)| created.map_or(true, |c| *m > c));
    // on a tie "T - 1h" wins, so it still sounds when silenced
    list.sort_by_key(|(m, k)| (*m, *k != HourBefore));
    list.dedup_by_key(|(m, _)| *m);
    list
}

fn label(day: NaiveDate, time: Option<NaiveTime>, at: NaiveDate) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
    match time {
        Some(t) if day == at => format!("Jam {}", t.format("%H.%M")),
        _ if day == at => "Hari ini".into(),
        _ if Some(day) == at.succ_opt() => "Besok".into(),
        _ if day < at => "Belum selesai".into(),
        _ => format!("{} {}", day.format("%-d"), MONTHS[chrono::Datelike::month0(&day) as usize]),
    }
}

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// One line per label, in the order of `alerts`.
fn notification(alerts: &[Alert]) -> String {
    let lines = |shown: usize| {
        let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
        for a in &alerts[..shown] {
            match groups.iter_mut().find(|g| g.0 == a.label) {
                Some(g) => g.1.push(&a.title),
                None => groups.push((&a.label, vec![&a.title])),
            }
        }
        let mut out: Vec<String> = groups.iter().map(|(l, t)| format!("{l}: {}", t.join(", "))).collect();
        if shown < alerts.len() {
            out.push(format!("dan {} lainnya", alerts.len() - shown));
        }
        out.join("\n")
    };
    if let Some(text) = (1..=alerts.len()).rev().map(lines).find(|t| units(t) < TEXT_LIMIT) {
        return text;
    }
    // even the first title is too long: cut it
    let Some(first) = alerts.first() else { return String::new() };
    let tail = if alerts.len() > 1 { format!("\ndan {} lainnya", alerts.len() - 1) } else { String::new() };
    let mut text = format!("{}: ", first.label);
    let room = TEXT_LIMIT.saturating_sub(units(&text) + units(&tail) + 2);
    let mut used = 0;
    text.extend(first.title.chars().take_while(|c| {
        used += c.len_utf16();
        used <= room
    }));
    text.push('…');
    text + &tail
}

impl Reminder {
    /// State from `%APPDATA%\SeeTaskReminder\reminders.json`.
    pub fn load() -> Self {
        Self::open(see_core::storage::app_data_dir().ok().map(|d| d.join("reminders.json")))
    }

    fn open(path: Option<PathBuf>) -> Self {
        let state: State = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let saved = state.cursor.as_deref().and_then(parse_stamp);
        Self { state, path, saved }
    }

    fn save(&mut self) {
        let Some(path) = &self.path else { return };
        let Ok(json) = serde_json::to_vec(&self.state) else { return };
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, path)).is_ok() {
            self.saved = self.state.cursor.as_deref().and_then(parse_stamp);
        }
    }

    /// Deliver the moments passed since the last call. `Some(text)` = show one notification.
    pub fn tick(&mut self, cache: &AppCache, now: NaiveDateTime, times: Times) -> Option<String> {
        let cursor = self.state.cursor.as_deref().and_then(parse_stamp);
        self.state.cursor = Some(now.format(STAMP).to_string());
        let mut changed = self.follow_new_ids(cache) | self.prune(cache, now.date());
        let mut new = BTreeSet::new();
        match cursor {
            // first run, or the clock moved back: nothing to deliver
            None => changed = true,
            Some(cursor) if now < cursor => changed = true,
            Some(cursor) => {
                for task in &cache.tasks {
                    let Some((when, day, time)) = when_of(cache, task) else { continue };
                    let created = cache
                        .task_created
                        .get(&task.id)
                        .and_then(|c| NaiveDateTime::parse_from_str(c, "%Y-%m-%dT%H:%M").ok());
                    let silent = self.state.silenced.get(&task.id) == Some(&when);
                    let mut at = schedule(day, time, created, times)
                        .into_iter()
                        .filter(|&(m, kind)| {
                            cursor < m
                                && m <= now
                                && (kind != Kind::Midnight || now - m <= Duration::minutes(MIDNIGHT_GRACE_MIN))
                                && (!silent || kind == Kind::HourBefore)
                        })
                        .last()
                        .map(|f| f.0);
                    // less than an hour to go and not said yet (made or re-timed late): say it now
                    let deadline = time.map(|t| day.and_time(t));
                    if deadline.is_some_and(|d| d - Duration::hours(1) <= now && now < d) {
                        if self.state.last_hour.get(&task.id) != Some(&when) {
                            at = Some(now);
                            self.state.last_hour.insert(task.id.clone(), when.clone());
                        }
                    }
                    if let Some(m) = at {
                        let at = m.format(STAMP).to_string();
                        self.state.active.insert(task.id.clone(), Delivery { when, at });
                        new.insert(task.id.clone());
                        changed = true;
                    }
                }
            }
        }
        let stale = self.saved.map_or(true, |s| (now - s).num_seconds().abs() > SAVE_EVERY_SEC);
        if changed || stale {
            self.save();
        }
        if new.is_empty() {
            return None;
        }
        let mut list = self.alerts(cache);
        list.retain(|a| new.contains(&a.task_id));
        (!list.is_empty()).then(|| notification(&list))
    }

    /// Move what was remembered under a temporary id to the task's real id.
    fn follow_new_ids(&mut self, cache: &AppCache) -> bool {
        let temporary = |id: &str| id.starts_with("offline-") || id.starts_with("tmp-add-");
        let gone = |id: &str| temporary(id) && !cache.tasks.iter().any(|t| t.id == id);
        let new_id = |when: &When| {
            let mut same = cache.tasks.iter().filter(|t| {
                t.title == when.title && when_of(cache, t).is_some_and(|w| w.0 == *when)
            });
            same.next().filter(|_| same.next().is_none()).map(|t| t.id.clone())
        };
        let mut moves: BTreeMap<String, String> = BTreeMap::new();
        let remembered = (self.state.active.iter().map(|(id, d)| (id, &d.when)))
            .chain(&self.state.silenced)
            .chain(&self.state.last_hour);
        for (id, when) in remembered {
            if gone(id) {
                if let Some(to) = new_id(when) {
                    moves.insert(id.clone(), to);
                }
            }
        }
        for (from, to) in &moves {
            if let Some(v) = self.state.active.remove(from) {
                self.state.active.insert(to.clone(), v);
            }
            if let Some(v) = self.state.silenced.remove(from) {
                self.state.silenced.insert(to.clone(), v);
            }
            if let Some(v) = self.state.last_hour.remove(from) {
                self.state.last_hour.insert(to.clone(), v);
            }
        }
        !moves.is_empty()
    }

    /// Forget by age, not by absence: a deleted or ticked task may come back with "Urungkan".
    fn prune(&mut self, cache: &AppCache, today: NaiveDate) -> bool {
        let oldest = (today - Duration::days(KEEP_DAYS)).format("%Y-%m-%d").to_string();
        let open = |id: &str, when: &When| {
            when.due >= oldest
                || cache.tasks.iter().any(|t| t.id == id && when_of(cache, t).is_some_and(|w| w.0 == *when))
        };
        let size = |s: &State| s.active.len() + s.silenced.len() + s.last_hour.len();
        let before = size(&self.state);
        self.state.active.retain(|id, d| open(id, &d.when));
        self.state.silenced.retain(|id, when| open(id, when));
        self.state.last_hour.retain(|id, when| open(id, when));
        before != size(&self.state)
    }

    /// Unanswered reminders, without tasks since ticked, deleted or moved to another date.
    pub fn alerts(&self, cache: &AppCache) -> Vec<Alert> {
        // "Besok" means tomorrow from the last look at the clock, not from the delivery
        let today = self.state.cursor.as_deref().and_then(parse_stamp).map(|c| c.date());
        let mut found = Vec::new();
        for task in &cache.tasks {
            let Some(delivery) = self.state.active.get(&task.id) else { continue };
            let Some((when, day, time)) = when_of(cache, task) else { continue };
            let Some(at) = parse_stamp(&delivery.at) else { continue };
            if when != delivery.when {
                continue;
            }
            // unanswered to the end of the day of its last moment (the morning after): it stops showing
            if today.zip(day.succ_opt()).is_some_and(|(today, last)| today > last) {
                continue;
            }
            let alert = Alert { task_id: task.id.clone(), title: task.title.clone(), label: label(day, time, today.unwrap_or(at.date())) };
            found.push(((day, time, task.title.clone()), alert));
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.into_iter().map(|f| f.1).collect()
    }

    /// "Nanti": put all of them away until their next moment.
    pub fn later(&mut self) {
        if !self.state.active.is_empty() {
            self.state.active.clear();
            self.save();
        }
    }

    /// "Sudah tahu" for one task.
    pub fn acknowledge(&mut self, cache: &AppCache, task_id: &str) {
        let delivered = self.state.active.remove(task_id);
        let current = cache.tasks.iter().find(|t| t.id == task_id).and_then(|t| when_of(cache, t)).map(|w| w.0);
        if let Some(when) = current.or(delivered.map(|d| d.when)) {
            self.state.silenced.insert(task_id.to_string(), when);
        }
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "23 12:30" = 23 December 2026.
    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(&format!("2026-12-{s}"), "%Y-%m-%d %H:%M").unwrap()
    }

    fn task(id: &str, due: Option<&str>) -> TaskItem {
        TaskItem {
            id: id.into(),
            project_id: "p".into(),
            title: id.into(),
            notes: None,
            due_date: due.map(|d| format!("2026-12-{d}")),
            parent_id: None,
            completed: false,
            completed_at: None,
        }
    }

    fn cache(due: &str, time: Option<&str>, created: Option<&str>) -> AppCache {
        let mut c = AppCache { tasks: vec![task("a", Some(due))], ..AppCache::default() };
        if let Some(t) = time {
            c.task_times.insert("a".into(), t.into());
        }
        if let Some(m) = created {
            c.task_created.insert("a".into(), dt(m).format("%Y-%m-%dT%H:%M").to_string());
        }
        c
    }

    /// A reminder that has already run once, at `now`.
    fn started(c: &AppCache, now: &str) -> Reminder {
        let mut r = Reminder::default();
        assert_eq!(r.tick(c, dt(now), Times::default()), None);
        r
    }

    /// Minute by minute, as the app would: the moments that sounded.
    fn run(r: &mut Reminder, c: &AppCache, from: &str, to: &str, times: Times) -> Vec<String> {
        let mut now = dt(from);
        let mut heard = Vec::new();
        while now <= dt(to) {
            if r.tick(c, now, times).is_some() {
                heard.push(now.format("%d %H:%M").to_string());
            }
            now += Duration::minutes(1);
        }
        heard
    }

    fn heard(c: &AppCache, from: &str, to: &str) -> Vec<String> {
        run(&mut started(c, from), c, from, to, Times::default())
    }

    #[test]
    fn creation_time_table() {
        let all = ["23 12:30", "23 16:00", "23 19:30", "24 00:00", "24 09:00"];
        for (made, first) in [
            ("23 08:00", 0),
            ("23 10:59", 0),
            ("23 11:00", 1),
            ("23 14:59", 1),
            ("23 15:00", 2),
            ("23 18:29", 2),
            ("23 18:30", 3),
            ("23 22:00", 3),
        ] {
            let c = cache("23", None, Some(made));
            assert_eq!(heard(&c, made, "25 23:00"), all[first..], "made {made}");
        }
    }

    #[test]
    fn made_in_advance() {
        let all = ["22 16:00", "23 09:00", "23 12:30", "23 16:00", "23 19:30", "24 00:00", "24 09:00"];
        for made in [Some("20 10:00"), None] {
            assert_eq!(heard(&cache("23", None, made), "20 10:00", "26 10:00"), all);
        }
        // made after the H-1 moment: that one is gone
        assert_eq!(heard(&cache("23", None, Some("22 17:00")), "22 15:00", "26 10:00"), all[1..]);
    }

    #[test]
    fn timed_task() {
        let rest = ["23 16:00", "23 19:30", "24 00:00", "24 09:00"];
        let c = cache("23", Some("14:00"), None);
        let want = [&["22 16:00", "23 09:00", "23 12:30", "23 13:00"][..], &rest].concat();
        assert_eq!(heard(&c, "20 10:00", "26 10:00"), want);
        // morning is "T - 1h": said once
        let c = cache("23", Some("10:00"), None);
        let want = [&["22 16:00", "23 09:00", "23 12:30"][..], &rest].concat();
        assert_eq!(heard(&c, "20 10:00", "26 10:00"), want);
        let c = cache("23", Some("00:30"), None);
        assert_eq!(heard(&c, "20 10:00", "26 10:00")[..3], ["22 16:00", "22 23:30", "23 09:00"]);
    }

    #[test]
    fn timed_task_made_within_the_hour_sounds_at_once() {
        let c = cache("23", Some("14:00"), Some("23 13:30"));
        assert_eq!(heard(&c, "23 13:30", "23 14:00"), ["23 13:30"]);
        // the time had already passed when it was made: only the later moments
        let c = cache("23", Some("09:00"), Some("23 15:00"));
        assert_eq!(heard(&c, "23 15:00", "23 18:00"), Vec::<String>::new());
    }

    #[test]
    fn time_set_less_than_an_hour_ahead_sounds() {
        let plain = cache("23", None, Some("23 08:00"));
        let mut r = started(&plain, "23 10:00");
        let timed = cache("23", Some("10:30"), Some("23 08:00"));
        assert_eq!(run(&mut r, &timed, "23 10:01", "23 10:29", Times::default()), ["23 10:01"]);
    }

    #[test]
    fn delete_or_tick_then_undo_keeps_the_answer() {
        let c = cache("23", None, Some("23 08:00"));
        let mut r = started(&c, "23 08:00");
        r.tick(&c, dt("23 12:30"), Times::default());
        r.acknowledge(&c, "a");
        let mut ticked = cache("23", None, Some("23 08:00"));
        ticked.tasks[0].completed = true;
        r.tick(&ticked, dt("23 12:31"), Times::default());
        r.tick(&AppCache { tasks: vec![task("other", None)], ..AppCache::default() }, dt("23 12:32"), Times::default());
        assert!(run(&mut r, &c, "23 12:33", "25 10:00", Times::default()).is_empty());
    }

    #[test]
    fn answer_follows_the_real_id() {
        let mut temp = cache("23", None, None);
        temp.tasks[0].id = "offline-1".into();
        temp.tasks.push(task("b", Some("23")));
        temp.tasks[1].id = "offline-2".into();
        let mut r = started(&temp, "22 10:00");
        r.tick(&temp, dt("22 16:00"), Times::default());
        r.acknowledge(&temp, "offline-1");
        let mut real = cache("23", None, None);
        real.tasks[0].id = "real-1".into();
        real.tasks[0].title = "a".into();
        real.tasks.push(task("b", Some("23")));
        r.tick(&real, dt("22 16:01"), Times::default());
        let listed: Vec<_> = r.alerts(&real).into_iter().map(|a| a.task_id).collect();
        assert_eq!(listed, ["b"]);
        r.acknowledge(&real, "b");
        assert!(run(&mut r, &real, "22 16:02", "25 10:00", Times::default()).is_empty());
    }

    #[test]
    fn old_answers_are_forgotten() {
        let c = cache("23", None, None);
        let mut r = started(&c, "22 10:00");
        r.acknowledge(&c, "a");
        r.tick(&AppCache::default(), dt("26 10:00"), Times::default());
        assert_eq!(r.state.silenced.len(), 1);
        r.tick(&AppCache::default(), dt("27 10:00"), Times::default());
        assert!(r.state.silenced.is_empty());
    }

    #[test]
    fn laptop_off_delivers_once() {
        let mut c = cache("23", None, None);
        c.tasks.push(task("b", Some("24")));
        let mut r = started(&c, "20 10:00");
        let text = r.tick(&c, dt("23 17:00"), Times::default());
        assert_eq!(text.as_deref(), Some("Hari ini: a\nBesok: b"));
        assert_eq!(r.tick(&c, dt("23 17:01"), Times::default()), None);
    }

    #[test]
    fn midnight_only_while_on() {
        let c = cache("23", None, Some("23 20:00"));
        let mut r = started(&c, "23 23:00");
        assert_eq!(r.tick(&c, dt("24 00:11"), Times::default()), None);
        assert!(r.tick(&c, dt("24 09:00"), Times::default()).is_some());
        let mut r = started(&c, "23 23:00");
        let text = r.tick(&c, dt("24 00:10"), Times::default());
        assert_eq!(text.as_deref(), Some("Belum selesai: a"));
    }

    #[test]
    fn later_comes_back() {
        let c = cache("23", None, Some("23 08:00"));
        let mut r = started(&c, "23 08:00");
        assert!(r.tick(&c, dt("23 12:30"), Times::default()).is_some());
        r.later();
        assert!(r.alerts(&c).is_empty());
        assert_eq!(r.tick(&c, dt("23 13:00"), Times::default()), None);
        assert!(r.tick(&c, dt("23 16:00"), Times::default()).is_some());
        assert_eq!(r.alerts(&c).len(), 1);
    }

    #[test]
    fn acknowledge_silences() {
        let c = cache("23", None, Some("23 08:00"));
        let mut r = started(&c, "23 08:00");
        r.tick(&c, dt("23 12:30"), Times::default());
        r.acknowledge(&c, "a");
        assert!(r.alerts(&c).is_empty());
        assert!(run(&mut r, &c, "23 12:31", "25 10:00", Times::default()).is_empty());
    }

    #[test]
    fn acknowledged_timed_still_sounds_an_hour_before() {
        let c = cache("23", Some("14:00"), None);
        let mut r = started(&c, "22 15:00");
        r.tick(&c, dt("22 16:00"), Times::default());
        r.acknowledge(&c, "a");
        assert_eq!(run(&mut r, &c, "22 16:01", "24 10:00", Times::default()), ["23 13:00"]);
        // delivered yesterday, looked at today: the label follows today
        assert_eq!(r.alerts(&c)[0].label, "Belum selesai");
        r.acknowledge(&c, "a");
        assert!(r.alerts(&c).is_empty());
    }

    #[test]
    fn new_date_or_time_re_enables() {
        let c = cache("23", None, Some("23 08:00"));
        let mut r = started(&c, "23 08:00");
        r.tick(&c, dt("23 12:30"), Times::default());
        r.acknowledge(&c, "a");
        let moved = cache("24", None, Some("23 08:00"));
        assert!(r.tick(&moved, dt("23 16:00"), Times::default()).is_some());
        // delivered, then moved: no longer listed
        assert!(r.alerts(&c).is_empty());
        let timed = cache("23", Some("18:00"), Some("23 08:00"));
        assert!(r.tick(&timed, dt("23 17:00"), Times::default()).is_some());
    }

    #[test]
    fn first_run_and_clock_back_are_silent() {
        let c = cache("23", None, None);
        let mut r = started(&c, "23 17:00");
        assert!(r.alerts(&c).is_empty());
        assert_eq!(r.tick(&c, dt("23 10:00"), Times::default()), None);
        assert!(r.tick(&c, dt("23 12:30"), Times::default()).is_some());
    }

    #[test]
    fn settings_times_are_used() {
        let times = Times { day_before: 17 * 60, morning: 7 * 60, noon: 12 * 60, afternoon: 15 * 60, evening: 20 * 60 };
        let c = cache("23", None, None);
        let mut r = started(&c, "22 10:00");
        let got = run(&mut r, &c, "22 10:00", "25 10:00", times);
        assert_eq!(got, ["22 17:00", "23 07:00", "23 12:00", "23 15:00", "23 20:00", "24 00:00", "24 07:00"]);
    }

    #[test]
    fn undated_completed_and_subtasks_ignored() {
        let mut done = task("done", Some("23"));
        done.completed = true;
        let mut sub = task("sub", Some("23"));
        sub.parent_id = Some("x".into());
        let c = AppCache { tasks: vec![task("none", None), done, sub], ..AppCache::default() };
        assert!(heard(&c, "20 10:00", "25 10:00").is_empty());
    }

    #[test]
    fn alerts_drop_ticked_and_deleted_and_sort() {
        let mut c = cache("24", None, None);
        c.tasks.push(task("b", Some("23")));
        let mut r = started(&c, "22 10:00");
        r.tick(&c, dt("23 16:00"), Times::default());
        let ids: Vec<_> = r.alerts(&c).into_iter().map(|a| (a.task_id, a.label)).collect();
        assert_eq!(ids, [("b".to_string(), "Hari ini".to_string()), ("a".to_string(), "Besok".to_string())]);
        c.tasks[0].completed = true;
        c.tasks.pop();
        assert!(r.alerts(&c).is_empty());
    }

    #[test]
    fn label_follows_today_after_the_laptop_was_off() {
        let c = cache("23", None, None);
        let mut r = started(&c, "22 15:00");
        let said = r.tick(&c, dt("23 08:00"), Times::default()).unwrap();
        assert!(said.starts_with("Hari ini"), "{said}");
    }

    #[test]
    fn unanswered_leaves_the_banner_after_the_day_of_its_last_moment() {
        let c = cache("23", None, None);
        let mut r = started(&c, "23 08:00");
        r.tick(&c, dt("24 09:00"), Times::default());
        r.tick(&c, dt("24 23:59"), Times::default());
        assert_eq!(r.alerts(&c).len(), 1);
        r.tick(&c, dt("25 00:00"), Times::default());
        assert!(r.alerts(&c).is_empty());
    }

    #[test]
    fn labels() {
        let day = dt("24 00:00").date();
        assert_eq!(label(day, None, dt("20 00:00").date()), "24 Des");
        assert_eq!(label(day, dt("24 14:00").time().into(), day), "Jam 14.00");
    }

    #[test]
    fn long_text_is_cut() {
        let alert = |i: usize, title: &str| Alert { task_id: i.to_string(), title: title.into(), label: "Hari ini".into() };
        let many: Vec<_> = (0..30).map(|i| alert(i, "Kirim gambar kerja")).collect();
        let text = notification(&many);
        assert!(units(&text) < TEXT_LIMIT);
        assert!(text.ends_with(" lainnya"));
        let text = notification(&[alert(0, &"x".repeat(400)), alert(1, "b")]);
        assert!(units(&text) < TEXT_LIMIT);
        assert!(text.ends_with("…\ndan 1 lainnya"));
    }

    #[test]
    fn state_survives_restart_and_corrupt_file() {
        let path = std::env::temp_dir().join(format!("see-reminder-test-{}.json", std::process::id()));
        std::fs::write(&path, "not json").unwrap();
        let c = cache("23", None, Some("23 08:00"));
        let mut r = Reminder::open(Some(path.clone()));
        assert_eq!(r.tick(&c, dt("23 08:00"), Times::default()), None);
        assert!(r.tick(&c, dt("23 12:30"), Times::default()).is_some());
        let mut r = Reminder::open(Some(path.clone()));
        assert_eq!(r.alerts(&c).len(), 1);
        assert_eq!(r.tick(&c, dt("23 12:31"), Times::default()), None);
        // an empty cache must not forget "Sudah tahu"
        r.acknowledge(&c, "a");
        r.tick(&AppCache::default(), dt("23 12:40"), Times::default());
        let mut r = Reminder::open(Some(path.clone()));
        assert_eq!(r.tick(&c, dt("23 16:00"), Times::default()), None);
        let _ = std::fs::remove_file(path);
    }
}

