use std::fmt;
use std::future::Future;
use std::sync::OnceLock;
use std::time::Duration;

use chrono::{DateTime, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::google_auth::{self, AuthError};
use crate::models::{AppCache, CalendarEvent, Project, TaskItem};
use crate::storage;

const TASKS_BASE_URL: &str = "https://tasks.googleapis.com/tasks/v1";
const CALENDAR_PRIMARY_EVENTS_URL: &str =
    "https://www.googleapis.com/calendar/v3/calendars/primary/events";
const UNTITLED_FALLBACK: &str = "(Tanpa judul)";
const MAX_PAGES: usize = 50;

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    AuthExpired(String),
    Network(String),
    NotFound(String),
    Api { status: u16, message: String },
    Other(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuthExpired(msg) => write!(f, "AUTH_EXPIRED: {msg}"),
            Self::Network(msg) => write!(f, "NETWORK_ERROR: {msg}"),
            Self::NotFound(msg) => write!(f, "API_ERROR: {msg}"),
            Self::Api { status, message } => write!(f, "API_ERROR: HTTP {status}: {message}"),
            Self::Other(msg) => write!(f, "API_ERROR: {msg}"),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<AuthError> for ApiError {
    fn from(err: AuthError) -> Self {
        match err {
            AuthError::AuthExpired(msg) => Self::AuthExpired(msg),
            AuthError::Network(msg) => Self::Network(msg),
            AuthError::MissingCredentials(msg) | AuthError::Other(msg) => Self::Other(msg),
        }
    }
}

#[derive(Deserialize)]
struct GoogleErrorEnvelope {
    error: Option<GoogleErrorBody>,
}

#[derive(Deserialize)]
struct GoogleErrorBody {
    message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleTaskListsResponse {
    #[serde(default)]
    items: Vec<GoogleTaskList>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTaskList {
    id: Option<String>,
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleTasksResponse {
    #[serde(default)]
    items: Vec<GoogleTask>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTask {
    id: Option<String>,
    title: Option<String>,
    notes: Option<String>,
    due: Option<String>,
    parent: Option<String>,
    status: Option<String>,
    deleted: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleCalendarEventsResponse {
    #[serde(default)]
    items: Vec<GoogleCalendarEvent>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct GoogleCalendarEvent {
    id: Option<String>,
    summary: Option<String>,
    status: Option<String>,
    start: Option<GoogleCalendarDateTime>,
    end: Option<GoogleCalendarDateTime>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleCalendarDateTime {
    date: Option<String>,
    date_time: Option<String>,
}

#[derive(Serialize)]
struct CreateTaskPayload<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<String>,
}

#[derive(Serialize)]
struct CompleteTaskPayload<'a> {
    status: &'a str,
}

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest client")
    })
}

fn non_empty_trimmed(value: Option<&str>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn title_or_fallback(value: Option<&str>) -> String {
    non_empty_trimmed(value).unwrap_or_else(|| UNTITLED_FALLBACK.to_string())
}

pub fn format_google_due_date(due_date: &str) -> String {
    format!("{}T00:00:00.000Z", due_date.trim())
}

fn extract_due_date(raw_due: Option<&str>) -> Option<String> {
    let raw = raw_due?.trim();
    if raw.is_empty() {
        return None;
    }
    // Google Tasks stores due dates as UTC midnight representing a date-only value.
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.date_naive().format("%Y-%m-%d").to_string());
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .map(|d| d.format("%Y-%m-%d").to_string())
}

pub fn classify_http_error(status: StatusCode, body: &str) -> ApiError {
    let message = serde_json::from_str::<GoogleErrorEnvelope>(body)
        .ok()
        .and_then(|env| env.error)
        .and_then(|err| err.message)
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| format!("Permintaan Google API gagal (HTTP {}).", status.as_u16()));

    match status {
        StatusCode::UNAUTHORIZED => ApiError::AuthExpired(
            "Sesi Google habis atau tidak valid. Silakan login ulang.".to_string(),
        ),
        StatusCode::NOT_FOUND => ApiError::NotFound(message),
        _ => ApiError::Api {
            status: status.as_u16(),
            message,
        },
    }
}

fn parse_task_lists_page(body: &str) -> Result<(Vec<Project>, Option<String>), ApiError> {
    let page: GoogleTaskListsResponse = serde_json::from_str(body)
        .map_err(|_| ApiError::Other("Respons daftar Task Lists Google tidak valid.".to_string()))?;

    let projects = page
        .items
        .into_iter()
        .filter_map(|item| {
            let id = non_empty_trimmed(item.id.as_deref())?;
            Some(Project {
                id,
                title: title_or_fallback(item.title.as_deref()),
            })
        })
        .collect();

    Ok((projects, non_empty_trimmed(page.next_page_token.as_deref())))
}

fn map_google_task(project_id: &str, item: GoogleTask) -> Option<TaskItem> {
    if item.deleted == Some(true) || item.status.as_deref() == Some("completed") {
        return None;
    }
    let id = non_empty_trimmed(item.id.as_deref())?;
    Some(TaskItem {
        id,
        project_id: project_id.to_string(),
        title: title_or_fallback(item.title.as_deref()),
        notes: non_empty_trimmed(item.notes.as_deref()),
        due_date: extract_due_date(item.due.as_deref()),
        parent_id: non_empty_trimmed(item.parent.as_deref()),
        completed: false,
    })
}

fn parse_tasks_page(
    project_id: &str,
    body: &str,
) -> Result<(Vec<TaskItem>, Option<String>), ApiError> {
    let page: GoogleTasksResponse = serde_json::from_str(body)
        .map_err(|_| ApiError::Other("Respons daftar Tasks Google tidak valid.".to_string()))?;

    let tasks = page
        .items
        .into_iter()
        .filter_map(|item| map_google_task(project_id, item))
        .collect();

    Ok((tasks, non_empty_trimmed(page.next_page_token.as_deref())))
}

fn parse_calendar_events_page<Tz: TimeZone>(
    body: &str,
    today: NaiveDate,
    tz: &Tz,
) -> Result<(Vec<CalendarEvent>, Option<String>), ApiError>
where
    Tz::Offset: fmt::Display,
{
    let page: GoogleCalendarEventsResponse = serde_json::from_str(body)
        .map_err(|_| ApiError::Other("Respons Google Calendar tidak valid.".to_string()))?;

    let mut events = Vec::new();
    for item in page.items {
        if item.status.as_deref() == Some("cancelled") {
            continue;
        }
        let Some(id) = non_empty_trimmed(item.id.as_deref()) else {
            continue;
        };
        let Some(start) = item.start else {
            continue;
        };
        let title = title_or_fallback(item.summary.as_deref());

        if let Some(start_date_str) = non_empty_trimmed(start.date.as_deref()) {
            // Google Calendar uses exclusive end dates for all-day events, so yesterday's event can overlap timeMin.
            if let Ok(start_date) = NaiveDate::parse_from_str(&start_date_str, "%Y-%m-%d") {
                if start_date > today {
                    continue;
                }
            }
            if let Some(end_date_str) = item
                .end
                .as_ref()
                .and_then(|e| non_empty_trimmed(e.date.as_deref()))
            {
                if let Ok(end_date) = NaiveDate::parse_from_str(&end_date_str, "%Y-%m-%d") {
                    if end_date <= today {
                        continue;
                    }
                }
            }
            events.push(CalendarEvent {
                id,
                title,
                start_time: String::new(),
                end_time: String::new(),
                all_day: true,
            });
            continue;
        }

        if let Some(start_dt_str) = non_empty_trimmed(start.date_time.as_deref()) {
            let Ok(start_dt) = DateTime::parse_from_rfc3339(&start_dt_str) else {
                continue;
            };
            let start_time = start_dt.with_timezone(tz).format("%H:%M").to_string();
            let end_time = item
                .end
                .as_ref()
                .and_then(|e| non_empty_trimmed(e.date_time.as_deref()))
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(tz).format("%H:%M").to_string())
                .unwrap_or_default();

            events.push(CalendarEvent {
                id,
                title,
                start_time,
                end_time,
                all_day: false,
            });
        }
    }

    Ok((events, non_empty_trimmed(page.next_page_token.as_deref())))
}

fn local_midnight(date: NaiveDate) -> DateTime<Local> {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .expect("midnight is always a valid NaiveDateTime");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())
        .unwrap_or_else(Local::now)
}

fn tasks_list_url(project_id: &str, task_id: Option<&str>) -> Result<Url, ApiError> {
    let mut url = Url::parse(&format!("{TASKS_BASE_URL}/lists"))
        .map_err(|_| ApiError::Other("URL dasar Google Tasks tidak valid.".to_string()))?;
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|_| ApiError::Other("Gagal membangun URL Google Tasks.".to_string()))?;
        segments.push(project_id).push("tasks");
        if let Some(tid) = task_id {
            segments.push(tid);
        }
    }
    Ok(url)
}

async fn send_authed_get(token: &str, url: Url) -> Result<String, ApiError> {
    let response = http_client()
        .get(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal menghubungi Google API: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons Google API: {e}")))?;

    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }
    Ok(body)
}

async fn fetch_task_lists_remote(token: &str) -> Result<Vec<Project>, ApiError> {
    let mut projects = Vec::new();
    let mut page_token: Option<String> = None;

    for _ in 0..MAX_PAGES {
        let mut url = Url::parse(&format!("{TASKS_BASE_URL}/users/@me/lists"))
            .map_err(|_| ApiError::Other("URL Task Lists Google tidak valid.".to_string()))?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("maxResults", "100");
            if let Some(ref pt) = page_token {
                query.append_pair("pageToken", pt);
            }
        }

        let body = send_authed_get(token, url).await?;
        let (batch, next_token) = parse_task_lists_page(&body)?;
        projects.extend(batch);
        match next_token {
            Some(next) => page_token = Some(next),
            None => break,
        }
    }

    Ok(projects)
}

async fn fetch_tasks_for_list_remote(
    token: &str,
    project_id: &str,
) -> Result<Vec<TaskItem>, ApiError> {
    let mut tasks = Vec::new();
    let mut page_token: Option<String> = None;

    for _ in 0..MAX_PAGES {
        let mut url = tasks_list_url(project_id, None)?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("showCompleted", "false");
            query.append_pair("showHidden", "false");
            query.append_pair("maxResults", "100");
            if let Some(ref pt) = page_token {
                query.append_pair("pageToken", pt);
            }
        }

        let body = send_authed_get(token, url).await?;
        let (batch, next_token) = parse_tasks_page(project_id, &body)?;
        tasks.extend(batch);
        match next_token {
            Some(next) => page_token = Some(next),
            None => break,
        }
    }

    Ok(tasks)
}

async fn fetch_today_calendar_events_remote(token: &str) -> Result<Vec<CalendarEvent>, ApiError> {
    let today = Local::now().date_naive();
    let tomorrow = today.succ_opt().unwrap_or(today);
    let time_min = local_midnight(today).to_rfc3339();
    let time_max = local_midnight(tomorrow).to_rfc3339();

    let mut events = Vec::new();
    let mut page_token: Option<String> = None;

    for _ in 0..MAX_PAGES {
        let mut url = Url::parse(CALENDAR_PRIMARY_EVENTS_URL)
            .map_err(|_| ApiError::Other("URL Google Calendar tidak valid.".to_string()))?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("singleEvents", "true");
            query.append_pair("orderBy", "startTime");
            query.append_pair("timeMin", &time_min);
            query.append_pair("timeMax", &time_max);
            query.append_pair("maxResults", "100");
            if let Some(ref pt) = page_token {
                query.append_pair("pageToken", pt);
            }
        }

        let body = send_authed_get(token, url).await?;
        let (batch, next_token) = parse_calendar_events_page(&body, today, &Local)?;
        events.extend(batch);
        match next_token {
            Some(next) => page_token = Some(next),
            None => break,
        }
    }

    Ok(events)
}

async fn fetch_all_google_data_remote(
    token: &str,
) -> Result<(Vec<Project>, Vec<TaskItem>, Vec<CalendarEvent>), ApiError> {
    let projects = fetch_task_lists_remote(token).await?;
    let mut tasks = Vec::new();
    for project in &projects {
        let list_tasks = fetch_tasks_for_list_remote(token, &project.id).await?;
        tasks.extend(list_tasks);
    }
    let calendar_events = fetch_today_calendar_events_remote(token).await?;
    Ok((projects, tasks, calendar_events))
}

pub(crate) async fn create_task_remote(
    token: &str,
    project_id: &str,
    title: &str,
    due_date: Option<&str>,
) -> Result<TaskItem, ApiError> {
    let url = tasks_list_url(project_id, None)?;
    let payload = CreateTaskPayload {
        title,
        due: non_empty_trimmed(due_date).map(|d| format_google_due_date(&d)),
    };

    let response = http_client()
        .post(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membuat tugas di Google Tasks: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons pembuatan tugas: {e}")))?;

    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }

    let created: GoogleTask = serde_json::from_str(&body)
        .map_err(|_| ApiError::Other("Respons tugas baru Google tidak valid.".to_string()))?;

    map_google_task(project_id, created)
        .ok_or_else(|| ApiError::Other("Respons tugas baru Google tidak memiliki ID.".to_string()))
}

pub(crate) async fn complete_task_remote(
    token: &str,
    project_id: &str,
    task_id: &str,
) -> Result<(), ApiError> {
    let url = tasks_list_url(project_id, Some(task_id))?;
    let payload = CompleteTaskPayload {
        status: "completed",
    };

    let response = http_client()
        .patch(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal menandai tugas selesai di Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons selesai tugas: {e}")))?;

    // Treat 404 as success: the task was already deleted on the server.
    if status == StatusCode::NOT_FOUND {
        return Ok(());
    }
    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }
    Ok(())
}

async fn with_auth_retry<T, F, Fut>(op: F) -> Result<T, ApiError>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<T, ApiError>>,
{
    let token = google_auth::get_valid_access_token()
        .await
        .map_err(ApiError::from)?;

    match op(token.clone()).await {
        Ok(value) => Ok(value),
        Err(ApiError::AuthExpired(_)) => {
            let refreshed = google_auth::force_refresh_access_token(&token)
                .await
                .map_err(ApiError::from)?;
            match op(refreshed).await {
                Ok(value) => Ok(value),
                Err(ApiError::AuthExpired(msg)) => {
                    let _ = google_auth::mark_auth_expired();
                    Err(ApiError::AuthExpired(msg))
                }
                Err(err) => Err(err),
            }
        }
        Err(err) => Err(err),
    }
}

#[tauri::command]
pub async fn sync_google_data() -> Result<AppCache, String> {
    let (projects, tasks, calendar_events) =
        with_auth_retry(|token| async move { fetch_all_google_data_remote(&token).await })
            .await
            .map_err(|e| e.to_string())?;

    let synced_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let dir = storage::app_data_dir()?;
    storage::update_cache_in_dir(&dir, |cache| {
        cache.projects = projects;
        cache.tasks = tasks;
        cache.calendar_events = calendar_events;
        cache.last_synced_at = Some(synced_at);
        cache.auth_expired = false;
    })
}

#[tauri::command]
pub async fn create_task(
    project_id: String,
    title: String,
    due_date: Option<String>,
) -> Result<AppCache, String> {
    let trimmed_title = title.trim().to_string();
    if trimmed_title.is_empty() {
        return Err("API_ERROR: Judul tugas tidak boleh kosong.".to_string());
    }

    let pid = project_id.clone();
    let t = trimmed_title.clone();
    let d = due_date.clone();
    let created = with_auth_retry(move |token| {
        let pid = pid.clone();
        let t = t.clone();
        let d = d.clone();
        async move { create_task_remote(&token, &pid, &t, d.as_deref()).await }
    })
    .await
    .map_err(|e| e.to_string())?;

    let dir = storage::app_data_dir()?;
    storage::update_cache_in_dir(&dir, |cache| {
        cache.tasks.push(created);
        cache.last_used_project_id = Some(project_id.clone());
        cache.expanded_projects.insert(project_id, true);
        cache.auth_expired = false;
    })
}

#[tauri::command]
pub async fn complete_task(project_id: String, task_id: String) -> Result<AppCache, String> {
    let pid = project_id.clone();
    let tid = task_id.clone();
    with_auth_retry(move |token| {
        let pid = pid.clone();
        let tid = tid.clone();
        async move { complete_task_remote(&token, &pid, &tid).await }
    })
    .await
    .map_err(|e| e.to_string())?;

    let dir = storage::app_data_dir()?;
    storage::update_cache_in_dir(&dir, |cache| {
        cache.tasks.retain(|t| t.id != task_id);
        cache.auth_expired = false;
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn parse_task_lists_maps_projects_and_fallback_title() {
        let json = r#"{
            "items": [
                { "id": "list-1", "title": "Proyek CAD" },
                { "id": "list-2", "title": "   " },
                { "id": "", "title": "Diabaikan" }
            ],
            "nextPageToken": "page-2"
        }"#;

        let (projects, next_token) = parse_task_lists_page(json).expect("parse task lists");
        assert_eq!(next_token.as_deref(), Some("page-2"));
        assert_eq!(
            projects,
            vec![
                Project {
                    id: "list-1".to_string(),
                    title: "Proyek CAD".to_string(),
                },
                Project {
                    id: "list-2".to_string(),
                    title: UNTITLED_FALLBACK.to_string(),
                },
            ]
        );
    }

    #[test]
    fn parse_tasks_maps_subtasks_due_notes_and_filters_completed_deleted() {
        let json = r#"{
            "items": [
                {
                    "id": "t-1",
                    "title": "Revisi denah",
                    "notes": "  Cek elevasi  ",
                    "due": "2026-11-28T00:00:00.000Z",
                    "status": "needsAction"
                },
                {
                    "id": "t-1a",
                    "title": "",
                    "notes": "   ",
                    "parent": "t-1",
                    "status": "needsAction"
                },
                {
                    "id": "t-done",
                    "title": "Sudah selesai",
                    "status": "completed"
                },
                {
                    "id": "t-del",
                    "title": "Terhapus",
                    "status": "needsAction",
                    "deleted": true
                }
            ]
        }"#;

        let (tasks, next_token) = parse_tasks_page("list-1", json).expect("parse tasks");
        assert_eq!(next_token, None);
        assert_eq!(
            tasks,
            vec![
                TaskItem {
                    id: "t-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Revisi denah".to_string(),
                    notes: Some("Cek elevasi".to_string()),
                    due_date: Some("2026-11-28".to_string()),
                    parent_id: None,
                    completed: false,
                },
                TaskItem {
                    id: "t-1a".to_string(),
                    project_id: "list-1".to_string(),
                    title: UNTITLED_FALLBACK.to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: Some("t-1".to_string()),
                    completed: false,
                },
            ]
        );
    }

    #[test]
    fn parse_calendar_events_converts_timezones_and_filters_all_day_and_cancelled() {
        let wib = FixedOffset::east_opt(7 * 3600).expect("UTC+7");
        let today = NaiveDate::from_ymd_opt(2026, 11, 28).expect("valid date");

        let json = r#"{
            "items": [
                {
                    "id": "evt-timed",
                    "summary": "Review 3D",
                    "status": "confirmed",
                    "start": { "dateTime": "2026-11-28T03:00:00Z" },
                    "end": { "dateTime": "2026-11-28T04:30:00Z" }
                },
                {
                    "id": "evt-allday-today",
                    "summary": "",
                    "status": "confirmed",
                    "start": { "date": "2026-11-28" },
                    "end": { "date": "2026-11-29" }
                },
                {
                    "id": "evt-allday-yesterday",
                    "summary": "Acara kemarin",
                    "status": "confirmed",
                    "start": { "date": "2026-11-27" },
                    "end": { "date": "2026-11-28" }
                },
                {
                    "id": "evt-cancelled",
                    "summary": "Dibatalkan",
                    "status": "cancelled",
                    "start": { "dateTime": "2026-11-28T05:00:00Z" },
                    "end": { "dateTime": "2026-11-28T06:00:00Z" }
                }
            ]
        }"#;

        let (events, next_token) =
            parse_calendar_events_page(json, today, &wib).expect("parse calendar");
        assert_eq!(next_token, None);
        assert_eq!(
            events,
            vec![
                CalendarEvent {
                    id: "evt-timed".to_string(),
                    title: "Review 3D".to_string(),
                    start_time: "10:00".to_string(),
                    end_time: "11:30".to_string(),
                    all_day: false,
                },
                CalendarEvent {
                    id: "evt-allday-today".to_string(),
                    title: UNTITLED_FALLBACK.to_string(),
                    start_time: String::new(),
                    end_time: String::new(),
                    all_day: true,
                },
            ]
        );
    }

    #[test]
    fn format_due_date_and_classify_http_errors() {
        assert_eq!(
            format_google_due_date("2026-11-28"),
            "2026-11-28T00:00:00.000Z"
        );

        let unauth = classify_http_error(StatusCode::UNAUTHORIZED, r#"{"error":{"message":"Invalid Credentials"}}"#);
        assert!(matches!(unauth, ApiError::AuthExpired(_)));
        assert!(unauth.to_string().starts_with("AUTH_EXPIRED: "));

        let not_found = classify_http_error(StatusCode::NOT_FOUND, r#"{"error":{"message":"Task not found"}}"#);
        assert!(matches!(not_found, ApiError::NotFound(_)));

        let server_err = classify_http_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            r#"{"error":{"message":"Backend Error"}}"#,
        );
        assert!(matches!(
            server_err,
            ApiError::Api {
                status: 500,
                ..
            }
        ));
        assert!(server_err.to_string().starts_with("API_ERROR: "));
    }
}
