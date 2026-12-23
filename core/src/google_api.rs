use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::google_auth::{self, AuthError};
use crate::models::{AppCache, FailedOp, OfflineOp, Project, TaskItem, WriteResult};
use crate::storage;

const TASKS_BASE_URL: &str = "https://tasks.googleapis.com/tasks/v1";
const UNTITLED_FALLBACK: &str = "(Tanpa judul)";
const MAX_PAGES: usize = 50;
const COMPLETED_AUTO_DELETE_DAYS: i64 = 7;
const MAX_PROJECT_TITLE_CHARS: usize = 100;

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static SYNC_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
static OFFLINE_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

fn sync_lock() -> &'static tokio::sync::Mutex<()> {
    SYNC_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

async fn acquire_sync_file_lock(dir: &Path) -> Result<std::fs::File, String> {
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || storage::acquire_file_lock(&dir, "sync.lock"))
        .await
        .map_err(|e| format!("Sync lock task failed: {e}"))?
}

fn next_offline_id(prefix: &str) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = OFFLINE_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{millis}-{seq}")
}

fn next_offline_temp_id() -> String {
    next_offline_id("offline")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    AuthExpired(String),
    Network(String),
    NotFound(String),
    Rejected(String),
    Api { status: u16, message: String },
    Other(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuthExpired(msg) => write!(f, "AUTH_EXPIRED: {msg}"),
            Self::Network(msg) => write!(f, "NETWORK_ERROR: {msg}"),
            Self::NotFound(msg) => write!(f, "API_ERROR: {msg}"),
            Self::Rejected(msg) => write!(f, "REJECTED: {msg}"),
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

#[derive(Serialize)]
struct CreateTaskListPayload<'a> {
    title: &'a str,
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
    completed: Option<String>,
    deleted: Option<bool>,
    hidden: Option<bool>,
}

#[derive(Serialize)]
struct CreateTaskPayload<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<String>,
}

#[derive(Serialize)]
struct CompleteTaskPayload<'a> {
    status: &'a str,
}

#[derive(Serialize)]
struct UncompleteTaskPayload<'a> {
    status: &'a str,
    completed: Option<&'a str>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskPatch {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "crate::models::deserialize_double_option")]
    pub due: Option<Option<String>>,
}

#[derive(Debug, Serialize)]
struct UpdateTaskPayload<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<Option<String>>,
}

fn build_update_task_payload<'a>(
    title: Option<&'a str>,
    notes: Option<&'a str>,
    due: Option<Option<&'a str>>,
) -> UpdateTaskPayload<'a> {
    let formatted_due = due.map(|opt| {
        opt.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(format_google_due_date)
    });
    UpdateTaskPayload {
        title,
        notes,
        due: formatted_due,
    }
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
        StatusCode::BAD_REQUEST
        | StatusCode::FORBIDDEN
        | StatusCode::PAYLOAD_TOO_LARGE
        | StatusCode::UNPROCESSABLE_ENTITY => ApiError::Rejected(message),
        _ => ApiError::Api {
            status: status.as_u16(),
            message,
        },
    }
}

fn map_google_task_list(item: GoogleTaskList) -> Option<Project> {
    let id = non_empty_trimmed(item.id.as_deref())?;
    Some(Project {
        id,
        title: title_or_fallback(item.title.as_deref()),
    })
}

fn parse_task_lists_page(body: &str) -> Result<(Vec<Project>, Option<String>), ApiError> {
    let page: GoogleTaskListsResponse = serde_json::from_str(body)
        .map_err(|_| ApiError::Other("Respons daftar Task Lists Google tidak valid.".to_string()))?;

    let projects = page
        .items
        .into_iter()
        .filter_map(map_google_task_list)
        .collect();

    Ok((projects, non_empty_trimmed(page.next_page_token.as_deref())))
}

pub fn is_completed_older_than_days(
    completed_at: Option<&str>,
    now: DateTime<Utc>,
    days: i64,
) -> bool {
    let Some(raw) = completed_at.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(raw) else {
        return false;
    };
    now.signed_duration_since(parsed.with_timezone(&Utc)) > chrono::Duration::days(days)
}

fn map_google_task(project_id: &str, item: GoogleTask) -> Option<TaskItem> {
    if item.deleted == Some(true) {
        return None;
    }
    let completed = item.status.as_deref() == Some("completed");
    // Google Tasks marks cleared completed items as hidden=true; retain them for the Completed tab.
    if item.hidden == Some(true) && !completed {
        return None;
    }
    let id = non_empty_trimmed(item.id.as_deref())?;
    let completed_at = if completed {
        non_empty_trimmed(item.completed.as_deref())
    } else {
        None
    };
    Some(TaskItem {
        id,
        project_id: project_id.to_string(),
        title: title_or_fallback(item.title.as_deref()),
        notes: non_empty_trimmed(item.notes.as_deref()),
        due_date: extract_due_date(item.due.as_deref()),
        parent_id: non_empty_trimmed(item.parent.as_deref()),
        completed,
        completed_at,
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

fn task_list_url(project_id: &str) -> Result<Url, ApiError> {
    let mut url = Url::parse(&format!("{TASKS_BASE_URL}/users/@me/lists"))
        .map_err(|_| ApiError::Other("URL Task Lists Google tidak valid.".to_string()))?;
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|_| ApiError::Other("Gagal membangun URL Task List Google.".to_string()))?;
        segments.push(project_id);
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
            query.append_pair("showCompleted", "true");
            query.append_pair("showHidden", "true");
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

async fn fetch_all_google_data_remote(
    token: &str,
) -> Result<(Vec<Project>, Vec<TaskItem>), ApiError> {
    let projects = fetch_task_lists_remote(token).await?;
    let mut tasks = Vec::new();
    for project in &projects {
        let list_tasks = fetch_tasks_for_list_remote(token, &project.id).await?;
        tasks.extend(list_tasks);
    }
    Ok((projects, tasks))
}

pub(crate) async fn create_task_remote(
    token: &str,
    project_id: &str,
    title: &str,
    due_date: Option<&str>,
    notes: Option<&str>,
    parent_id: Option<&str>,
) -> Result<TaskItem, ApiError> {
    let mut url = tasks_list_url(project_id, None)?;
    if let Some(pid) = non_empty_trimmed(parent_id) {
        url.query_pairs_mut().append_pair("parent", &pid);
    }
    let normalized_notes = non_empty_trimmed(notes);
    let payload = CreateTaskPayload {
        title,
        notes: normalized_notes.as_deref(),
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

pub(crate) async fn uncomplete_task_remote(
    token: &str,
    project_id: &str,
    task_id: &str,
) -> Result<(), ApiError> {
    let url = tasks_list_url(project_id, Some(task_id))?;
    let payload = UncompleteTaskPayload {
        status: "needsAction",
        completed: None,
    };

    let response = http_client()
        .patch(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal mengembalikan tugas di Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons kembalikan tugas: {e}")))?;

    if status == StatusCode::NOT_FOUND {
        return Ok(());
    }
    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }
    Ok(())
}

pub(crate) async fn delete_task_remote(
    token: &str,
    project_id: &str,
    task_id: &str,
) -> Result<(), ApiError> {
    let url = tasks_list_url(project_id, Some(task_id))?;

    let response = http_client()
        .delete(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal menghapus tugas di Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons hapus tugas: {e}")))?;

    // Treat 404 as success: the task was already deleted on the server.
    if status == StatusCode::NOT_FOUND {
        return Ok(());
    }
    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }
    Ok(())
}

pub(crate) async fn create_task_list_remote(
    token: &str,
    title: &str,
) -> Result<Project, ApiError> {
    let url = Url::parse(&format!("{TASKS_BASE_URL}/users/@me/lists"))
        .map_err(|_| ApiError::Other("URL Task Lists Google tidak valid.".to_string()))?;
    let payload = CreateTaskListPayload { title };

    let response = http_client()
        .post(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membuat kategori di Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons kategori baru: {e}")))?;

    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }

    let created: GoogleTaskList = serde_json::from_str(&body)
        .map_err(|_| ApiError::Other("Respons kategori baru Google tidak valid.".to_string()))?;

    map_google_task_list(created)
        .ok_or_else(|| ApiError::Other("Respons kategori baru Google tidak memiliki ID.".to_string()))
}

pub(crate) async fn rename_task_list_remote(
    token: &str,
    project_id: &str,
    title: &str,
) -> Result<Project, ApiError> {
    let url = task_list_url(project_id)?;
    let payload = CreateTaskListPayload { title };

    let response = http_client()
        .patch(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal mengganti nama kategori di Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons ganti nama kategori: {e}")))?;

    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }

    let updated: GoogleTaskList = serde_json::from_str(&body)
        .map_err(|_| ApiError::Other("Respons ganti nama kategori Google tidak valid.".to_string()))?;

    map_google_task_list(updated)
        .ok_or_else(|| ApiError::Other("Respons ganti nama kategori Google tidak memiliki ID.".to_string()))
}

pub(crate) async fn delete_task_list_remote(
    token: &str,
    project_id: &str,
) -> Result<(), ApiError> {
    let url = task_list_url(project_id)?;

    let response = http_client()
        .delete(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal menghapus kategori di Google: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons hapus kategori: {e}")))?;

    // Treat 404 as success: the task list was already deleted on the server.
    if status == StatusCode::NOT_FOUND {
        return Ok(());
    }
    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }
    Ok(())
}

pub(crate) async fn update_task_remote(
    token: &str,
    project_id: &str,
    task_id: &str,
    title: Option<&str>,
    notes: Option<&str>,
    due: Option<Option<&str>>,
) -> Result<TaskItem, ApiError> {
    let url = tasks_list_url(project_id, Some(task_id))?;
    let payload = build_update_task_payload(title, notes, due);

    let response = http_client()
        .patch(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal memperbarui tugas di Google Tasks: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons pembaruan tugas: {e}")))?;

    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }

    let updated: GoogleTask = serde_json::from_str(&body)
        .map_err(|_| ApiError::Other("Respons pembaruan tugas Google tidak valid.".to_string()))?;

    map_google_task(project_id, updated)
        .ok_or_else(|| ApiError::Other("Respons pembaruan tugas Google tidak memiliki ID.".to_string()))
}

fn move_task_url(
    project_id: &str,
    task_id: &str,
    destination_project_id: Option<&str>,
    previous_task_id: Option<&str>,
) -> Result<Url, ApiError> {
    let mut url = tasks_list_url(project_id, Some(task_id))?;
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|_| ApiError::Other("Gagal membangun URL move Google Tasks.".to_string()))?;
        segments.push("move");
    }
    let dest = non_empty_trimmed(destination_project_id).filter(|d| d != project_id);
    let prev = non_empty_trimmed(previous_task_id);
    if dest.is_some() || prev.is_some() {
        let mut query = url.query_pairs_mut();
        if let Some(ref d) = dest {
            query.append_pair("destinationTasklist", d);
        }
        if let Some(ref p) = prev {
            query.append_pair("previous", p);
        }
    }
    Ok(url)
}

pub(crate) async fn move_task_remote(
    token: &str,
    project_id: &str,
    task_id: &str,
    destination_project_id: Option<&str>,
    previous_task_id: Option<&str>,
) -> Result<TaskItem, ApiError> {
    let dest = non_empty_trimmed(destination_project_id).filter(|d| d != project_id);
    let prev = non_empty_trimmed(previous_task_id);
    let url = move_task_url(project_id, task_id, dest.as_deref(), prev.as_deref())?;

    let response = http_client()
        .post(url)
        .bearer_auth(token)
        .header(reqwest::header::CONTENT_LENGTH, 0)
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal memindahkan tugas di Google Tasks: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ApiError::Network(format!("Gagal membaca respons pemindahan tugas: {e}")))?;

    if !status.is_success() {
        return Err(classify_http_error(status, &body));
    }

    let moved: GoogleTask = serde_json::from_str(&body)
        .map_err(|_| ApiError::Other("Respons pemindahan tugas Google tidak valid.".to_string()))?;
    let target_project_id = dest.as_deref().unwrap_or(project_id);

    map_google_task(target_project_id, moved)
        .ok_or_else(|| ApiError::Other("Respons pemindahan tugas Google tidak memiliki ID.".to_string()))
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

fn remap_task_id_across_cache(cache: &mut AppCache, old_id: &str, new_id: &str) {
    if old_id == new_id {
        return;
    }
    for task in &mut cache.tasks {
        if task.parent_id.as_deref() == Some(old_id) {
            task.parent_id = Some(new_id.to_string());
        }
    }
    storage::remap_local_ui_state_task_id(cache, old_id, new_id);
    let id_remap = HashMap::from([(old_id.to_string(), new_id.to_string())]);
    for queued in &mut cache.offline_queue {
        *queued = storage::remap_offline_op_ids(queued, &id_remap);
    }
}

async fn flush_offline_queue_with<F, Fut>(dir: &Path, mut execute: F) -> Result<(), ApiError>
where
    F: FnMut(OfflineOp) -> Fut,
    Fut: Future<Output = Result<Option<TaskItem>, ApiError>>,
{
    let mut id_remap: HashMap<String, String> = HashMap::new();

    loop {
        let next_op = {
            let cache = storage::load_cache_from_dir(dir).map_err(ApiError::Other)?;
            cache.offline_queue.first().cloned()
        };
        let Some(op) = next_op else {
            return Ok(());
        };

        let effective_op = storage::remap_offline_op_ids(&op, &id_remap);

        match execute(effective_op.clone()).await {
            Ok(returned_task) => {
                // Remove each flushed op immediately (and swap temp_id -> real Google ID) so a mid-flush failure never duplicates or orphans it.
                if let (OfflineOp::CreateTask { temp_id, .. }, Some(created)) =
                    (&op, returned_task.as_ref())
                {
                    id_remap.insert(temp_id.clone(), created.id.clone());
                } else if let (OfflineOp::MoveTask { task_id, .. }, Some(moved)) =
                    (&effective_op, returned_task.as_ref())
                {
                    if &moved.id != task_id {
                        id_remap.insert(task_id.clone(), moved.id.clone());
                    }
                }
                storage::update_cache_in_dir(dir, |cache| {
                    storage::remove_offline_op(&mut cache.offline_queue, &op);
                    match (&op, &effective_op, returned_task.clone()) {
                        (OfflineOp::CreateTask { temp_id, .. }, _, Some(created)) => {
                            let real_id = created.id.clone();
                            if let Some(existing) = cache.tasks.iter_mut().find(|t| t.id == *temp_id) {
                                // The local copy already holds the edits and tick queued behind this create.
                                existing.id = real_id.clone();
                            } else if !cache.tasks.iter().any(|t| t.id == real_id) {
                                cache.tasks.push(created);
                            }
                            remap_task_id_across_cache(cache, temp_id, &real_id);
                        }
                        (
                            _,
                            OfflineOp::MoveTask {
                                project_id,
                                task_id,
                                destination_project_id,
                                previous_task_id,
                                ..
                            },
                            maybe_moved,
                        ) => {
                            let final_id = if let Some(moved) = maybe_moved {
                                let new_id = moved.id.clone();
                                if &new_id != task_id {
                                    if let Some(existing) =
                                        cache.tasks.iter_mut().find(|t| t.id == *task_id)
                                    {
                                        *existing = moved;
                                    }
                                    remap_task_id_across_cache(cache, task_id, &new_id);
                                }
                                new_id
                            } else {
                                task_id.clone()
                            };
                            if let Some(dest) = destination_project_id {
                                storage::update_queued_ops_project_for_task(
                                    &mut cache.offline_queue,
                                    &final_id,
                                    project_id,
                                    dest,
                                );
                                storage::carry_over_card_layout_on_category_move(
                                    cache,
                                    project_id,
                                    dest,
                                    &final_id,
                                    &final_id,
                                );
                            }
                            storage::apply_move_task_to_cache(
                                &mut cache.tasks,
                                &final_id,
                                destination_project_id.as_deref(),
                                previous_task_id.as_deref(),
                            );
                        }
                        _ => {}
                    }
                })
                .map_err(ApiError::Other)?;
            }
            Err(ApiError::NotFound(_)) => {
                storage::update_cache_in_dir(dir, |cache| {
                    storage::remove_offline_op(&mut cache.offline_queue, &op);
                    match &effective_op {
                        OfflineOp::CreateTask { temp_id, .. } => {
                            storage::drop_queued_child_creates(&mut cache.offline_queue, temp_id);
                            storage::remove_task_and_children(&mut cache.tasks, temp_id);
                            storage::clear_previous_task_id_refs(&mut cache.offline_queue, temp_id);
                        }
                        OfflineOp::DeleteTask { task_id, .. } => {
                            storage::drop_queued_child_creates(&mut cache.offline_queue, task_id);
                            storage::clear_previous_task_id_refs(&mut cache.offline_queue, task_id);
                        }
                        OfflineOp::UpdateTask { task_id, .. } => {
                            storage::remove_task_and_children(&mut cache.tasks, task_id);
                            storage::clear_previous_task_id_refs(&mut cache.offline_queue, task_id);
                        }
                        OfflineOp::MoveTask { task_id, .. } => {
                            storage::drop_queued_child_creates(&mut cache.offline_queue, task_id);
                            storage::remove_task_and_children(&mut cache.tasks, task_id);
                            storage::clear_previous_task_id_refs(&mut cache.offline_queue, task_id);
                        }
                        _ => {}
                    }
                    storage::prune_local_ui_state(cache);
                })
                .map_err(ApiError::Other)?;
            }
            Err(ApiError::Rejected(reason)) => {
                // Move permanently rejected ops to failed_ops so subsequent queued ops keep flushing.
                let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
                storage::update_cache_in_dir(dir, |cache| {
                    storage::remove_offline_op(&mut cache.offline_queue, &op);
                    // later edits of a refused task fail with it: sent alone they would 404 and delete it here
                    let mut followers = Vec::new();
                    match effective_op {
                        OfflineOp::CreateTask { ref temp_id, .. } => {
                            storage::clear_previous_task_id_refs(&mut cache.offline_queue, temp_id);
                            cache.offline_queue.retain(|queued| {
                                let same = changes_task(queued, temp_id);
                                if same {
                                    followers.push(queued.clone());
                                }
                                !same
                            });
                        }
                        OfflineOp::MoveTask {
                            ref project_id,
                            ref task_id,
                            destination_project_id: Some(ref dest),
                            ..
                        } => {
                            // Cross-list move failed on the server, so revert queued follow-up project IDs back to the source list.
                            storage::update_queued_ops_project_for_task(
                                &mut cache.offline_queue,
                                task_id,
                                dest,
                                project_id,
                            );
                        }
                        _ => {}
                    }
                    cache.failed_ops.push(FailedOp {
                        op: effective_op,
                        reason: reason.clone(),
                        failed_at: failed_at.clone(),
                    });
                    cache.failed_ops.extend(followers.into_iter().map(|op| FailedOp {
                        op,
                        reason: reason.clone(),
                        failed_at: failed_at.clone(),
                    }));
                })
                .map_err(ApiError::Other)?;
            }
            Err(ApiError::AuthExpired(msg)) => {
                let _ = storage::update_cache_auth_expired_in_dir(dir, true);
                return Err(ApiError::AuthExpired(msg));
            }
            Err(err) => return Err(err),
        }
    }
}

async fn prune_expired_completed_tasks_with<F, Fut>(
    tasks: &mut Vec<TaskItem>,
    now: DateTime<Utc>,
    days: i64,
    mut delete_remote: F,
) where
    F: FnMut(String, String) -> Fut,
    Fut: Future<Output = Result<(), ApiError>>,
{
    let protected_parent_ids: std::collections::HashSet<String> = tasks
        .iter()
        .filter(|t| {
            !t.completed || !is_completed_older_than_days(t.completed_at.as_deref(), now, days)
        })
        .map(|t| t.id.clone())
        .collect();

    let expired: Vec<(String, String)> = tasks
        .iter()
        .filter(|t| {
            if !t.completed || !is_completed_older_than_days(t.completed_at.as_deref(), now, days) {
                return false;
            }
            // Keep completed subtasks while their parent is still active or within the retention window.
            match t.parent_id.as_deref() {
                Some(parent_id) => !protected_parent_ids.contains(parent_id),
                None => true,
            }
        })
        .map(|t| (t.project_id.clone(), t.id.clone()))
        .collect();

    for (project_id, task_id) in expired {
        if !tasks.iter().any(|t| t.id == task_id) {
            continue;
        }
        match delete_remote(project_id, task_id.clone()).await {
            Ok(()) => storage::remove_task_and_children(tasks, &task_id),
            Err(ApiError::Network(_) | ApiError::AuthExpired(_)) => break,
            Err(_) => {}
        }
    }
}

/// A queued change to an existing task with this id.
fn changes_task(op: &OfflineOp, id: &str) -> bool {
    match op {
        OfflineOp::CreateTask { .. } => false,
        OfflineOp::CompleteTask { task_id, .. }
        | OfflineOp::UncompleteTask { task_id, .. }
        | OfflineOp::DeleteTask { task_id, .. }
        | OfflineOp::UpdateTask { task_id, .. }
        | OfflineOp::MoveTask { task_id, .. } => task_id == id,
    }
}

const QUEUED_BEHIND: &str = "menunggu antrean";

// Until a queued move flushes, the server still has the task (and its subtasks) in the old list,
// so a direct write would 404 and be mistaken for "already gone".
// Before a queued create is sent, the server does not know the task at all.
// Behind any other queued op, a direct write would be overwritten when the queue flushes.
fn waits_for_queue(dir: &Path, task_id: &str) -> Result<bool, String> {
    let cache = storage::load_cache_from_dir(dir)?;
    let parent_id = cache
        .tasks
        .iter()
        .find(|t| t.id == task_id)
        .and_then(|t| t.parent_id.as_deref());
    Ok(cache.offline_queue.iter().any(|op| match op {
        OfflineOp::MoveTask { task_id: moved, .. } => {
            moved == task_id || Some(moved.as_str()) == parent_id
        }
        OfflineOp::CreateTask {
            temp_id: queued, ..
        }
        | OfflineOp::CompleteTask {
            task_id: queued, ..
        }
        | OfflineOp::UncompleteTask {
            task_id: queued, ..
        }
        | OfflineOp::UpdateTask {
            task_id: queued, ..
        }
        | OfflineOp::DeleteTask {
            task_id: queued, ..
        } => queued == task_id,
    }))
}

/// 429 and 5xx mean "try again later", so the write queues exactly as when offline.
fn queue_if_busy(err: ApiError) -> ApiError {
    match err {
        ApiError::Api {
            status: 429 | 500..=599,
            message,
        } => ApiError::Network(message),
        other => other,
    }
}

async fn complete_task_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    task_id: String,
    complete_remote: F,
) -> Result<WriteResult, String>
where
    F: FnOnce(String, String) -> Fut,
    Fut: Future<Output = Result<(), ApiError>>,
{
    // A queued create stays, and the tick waits behind it, so an undo can bring the task back.
    let current = storage::load_cache_from_dir(dir)?;
    if !storage::has_pending_offline_create(&current.offline_queue, &task_id) {
        if let Some(cache) = storage::cancel_offline_create_in_dir(dir, &task_id)? {
            return Ok(WriteResult {
                cache,
                queued_offline: false,
            });
        }
    }

    let completed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let remote = if waits_for_queue(dir, &task_id)? {
        Err(ApiError::Network(QUEUED_BEHIND.to_string()))
    } else {
        complete_remote(project_id.clone(), task_id.clone())
            .await
            .map_err(queue_if_busy)
    };
    match remote {
        Ok(()) => {
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::mark_task_completed(
                    &mut cache.tasks,
                    &task_id,
                    true,
                    Some(completed_at),
                );
                storage::prune_local_ui_state(cache);
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ApiError::Rejected(reason)) => {
            let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::mark_task_completed(
                    &mut cache.tasks,
                    &task_id,
                    true,
                    Some(completed_at),
                );
                storage::prune_local_ui_state(cache);
                cache.failed_ops.push(FailedOp {
                    op: OfflineOp::CompleteTask {
                        project_id,
                        task_id,
                    },
                    reason,
                    failed_at,
                });
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ref err @ (ApiError::Network(_) | ApiError::AuthExpired(_))) => {
            let is_network = matches!(err, ApiError::Network(_));
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if !is_network {
                    cache.auth_expired = true;
                }
                storage::enqueue_complete(&mut cache.offline_queue, project_id, task_id.clone());
                storage::mark_task_completed(
                    &mut cache.tasks,
                    &task_id,
                    true,
                    Some(completed_at),
                );
                storage::prune_local_ui_state(cache);
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: is_network,
            })
        }
        Err(err) => Err(err.to_string()),
    }
}

async fn uncomplete_task_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    task_id: String,
    uncomplete_remote: F,
) -> Result<WriteResult, String>
where
    F: FnOnce(String, String) -> Fut,
    Fut: Future<Output = Result<(), ApiError>>,
{
    let remote = if waits_for_queue(dir, &task_id)? {
        Err(ApiError::Network(QUEUED_BEHIND.to_string()))
    } else {
        uncomplete_remote(project_id.clone(), task_id.clone())
            .await
            .map_err(queue_if_busy)
    };
    match remote {
        Ok(()) => {
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::mark_task_completed(&mut cache.tasks, &task_id, false, None);
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ApiError::Rejected(reason)) => {
            let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::mark_task_completed(&mut cache.tasks, &task_id, false, None);
                cache.failed_ops.push(FailedOp {
                    op: OfflineOp::UncompleteTask {
                        project_id,
                        task_id,
                    },
                    reason,
                    failed_at,
                });
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ref err @ (ApiError::Network(_) | ApiError::AuthExpired(_))) => {
            let is_network = matches!(err, ApiError::Network(_));
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if !is_network {
                    cache.auth_expired = true;
                }
                storage::enqueue_uncomplete(&mut cache.offline_queue, project_id, task_id.clone());
                storage::mark_task_completed(&mut cache.tasks, &task_id, false, None);
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: is_network,
            })
        }
        Err(err) => Err(err.to_string()),
    }
}

async fn delete_task_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    task_id: String,
    delete_remote: F,
) -> Result<WriteResult, String>
where
    F: FnOnce(String, String) -> Fut,
    Fut: Future<Output = Result<(), ApiError>>,
{
    if let Some(cache) = storage::cancel_offline_create_in_dir(dir, &task_id)? {
        return Ok(WriteResult {
            cache,
            queued_offline: false,
        });
    }

    let remote = if waits_for_queue(dir, &task_id)? {
        Err(ApiError::Network(QUEUED_BEHIND.to_string()))
    } else {
        delete_remote(project_id.clone(), task_id.clone()).await
    };
    match remote {
        Ok(()) | Err(ApiError::NotFound(_)) => {
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::drop_queued_child_creates(&mut cache.offline_queue, &task_id);
                storage::remove_task_and_children(&mut cache.tasks, &task_id);
                storage::prune_local_ui_state(cache);
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ApiError::Rejected(reason)) => {
            let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::drop_queued_child_creates(&mut cache.offline_queue, &task_id);
                storage::remove_task_and_children(&mut cache.tasks, &task_id);
                storage::prune_local_ui_state(cache);
                cache.failed_ops.push(FailedOp {
                    op: OfflineOp::DeleteTask {
                        project_id,
                        task_id,
                    },
                    reason,
                    failed_at,
                });
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ref err @ (ApiError::Network(_) | ApiError::AuthExpired(_))) => {
            let is_network = matches!(err, ApiError::Network(_));
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if !is_network {
                    cache.auth_expired = true;
                }
                storage::enqueue_delete(&mut cache.offline_queue, project_id, task_id.clone());
                storage::remove_task_and_children(&mut cache.tasks, &task_id);
                storage::prune_local_ui_state(cache);
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: is_network,
            })
        }
        Err(err) => Err(err.to_string()),
    }
}

async fn sync_google_data_locked(dir: &Path, prune_completed: bool) -> Result<AppCache, String> {
    flush_offline_queue_with(dir, |op| async move {
        with_auth_retry(move |token| {
            let op = op.clone();
            async move {
                match op {
                    OfflineOp::CreateTask {
                        project_id,
                        title,
                        due_date,
                        notes,
                        parent_id,
                        ..
                    } => create_task_remote(
                        &token,
                        &project_id,
                        &title,
                        due_date.as_deref(),
                        notes.as_deref(),
                        parent_id.as_deref(),
                    )
                    .await
                    .map(Some),
                    OfflineOp::CompleteTask {
                        project_id,
                        task_id,
                    } => complete_task_remote(&token, &project_id, &task_id)
                        .await
                        .map(|()| None),
                    OfflineOp::UncompleteTask {
                        project_id,
                        task_id,
                    } => uncomplete_task_remote(&token, &project_id, &task_id)
                        .await
                        .map(|()| None),
                    OfflineOp::DeleteTask {
                        project_id,
                        task_id,
                    } => delete_task_remote(&token, &project_id, &task_id)
                        .await
                        .map(|()| None),
                    OfflineOp::UpdateTask {
                        project_id,
                        task_id,
                        title,
                        notes,
                        due,
                    } => update_task_remote(
                        &token,
                        &project_id,
                        &task_id,
                        title.as_deref(),
                        notes.as_deref(),
                        due.as_ref().map(|d| d.as_deref()),
                    )
                    .await
                    .map(|_| None),
                    OfflineOp::MoveTask {
                        project_id,
                        task_id,
                        destination_project_id,
                        previous_task_id,
                        ..
                    } => move_task_remote(
                        &token,
                        &project_id,
                        &task_id,
                        destination_project_id.as_deref(),
                        previous_task_id.as_deref(),
                    )
                    .await
                    .map(Some),
                }
            }
        })
        .await
    })
    .await
    .map_err(|e| e.to_string())?;

    let (projects, mut tasks) =
        with_auth_retry(|token| async move { fetch_all_google_data_remote(&token).await })
            .await
            .map_err(|e| e.to_string())?;

    let now = Utc::now();
    if prune_completed {
        prune_expired_completed_tasks_with(
            &mut tasks,
            now,
            COMPLETED_AUTO_DELETE_DAYS,
            |project_id, task_id| async move {
                with_auth_retry(move |token| {
                    let project_id = project_id.clone();
                    let task_id = task_id.clone();
                    async move { delete_task_remote(&token, &project_id, &task_id).await }
                })
                .await
            },
        )
        .await;
    }

    let synced_at = now.to_rfc3339_opts(SecondsFormat::Secs, true);
    storage::update_cache_in_dir(dir, |cache| {
        // Re-apply failed_ops and offline_queue on top of server state so unsynced local items stay visible.
        storage::apply_failed_ops(&mut tasks, &cache.failed_ops);
        storage::apply_pending_offline_ops(&mut tasks, &cache.offline_queue);
        cache.projects = projects;
        cache.tasks = tasks;
        storage::prune_local_ui_state(cache);
        cache.last_synced_at = Some(synced_at);
        cache.auth_expired = false;
    })
}

pub async fn sync_google_data(prune_completed: bool) -> Result<AppCache, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    sync_google_data_locked(&dir, prune_completed).await
}

async fn create_task_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    title: String,
    due_date: Option<String>,
    notes: Option<String>,
    parent_id: Option<String>,
    create_remote: F,
) -> Result<WriteResult, String>
where
    F: FnOnce(String, String, Option<String>, Option<String>, Option<String>) -> Fut,
    Fut: Future<Output = Result<TaskItem, ApiError>>,
{
    let trimmed_title = title.trim().to_string();
    if trimmed_title.is_empty() {
        let cache = storage::load_cache_from_dir(dir)?;
        return Ok(WriteResult {
            cache,
            queued_offline: false,
        });
    }

    let normalized_due = non_empty_trimmed(due_date.as_deref());
    let normalized_notes = non_empty_trimmed(notes.as_deref());
    let normalized_parent = non_empty_trimmed(parent_id.as_deref());

    // Queue subtasks under an unsynced offline/failed parent locally so FIFO flush can remap parent_id.
    if let Some(ref pid) = normalized_parent {
        let current = storage::load_cache_from_dir(dir)?;
        if storage::has_unsynced_offline_create(&current, pid) {
            let temp_id = next_offline_temp_id();
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::enqueue_create(
                    &mut cache.offline_queue,
                    temp_id.clone(),
                    project_id.clone(),
                    trimmed_title.clone(),
                    normalized_due.clone(),
                    normalized_notes.clone(),
                    normalized_parent.clone(),
                );
                cache.tasks.push(TaskItem {
                    id: temp_id,
                    project_id: project_id.clone(),
                    title: trimmed_title,
                    notes: normalized_notes,
                    due_date: normalized_due,
                    parent_id: normalized_parent,
                    completed: false,
                    completed_at: None,
                });
                cache.last_used_project_id = Some(project_id.clone());
                cache.expanded_projects.insert(project_id, true);
            })?;
            return Ok(WriteResult {
                cache,
                queued_offline: true,
            });
        }
    }

    let remote = create_remote(
        project_id.clone(),
        trimmed_title.clone(),
        normalized_due.clone(),
        normalized_notes.clone(),
        normalized_parent.clone(),
    )
    .await;

    match remote {
        Ok(created) => {
            let cache = storage::update_cache_in_dir(dir, |cache| {
                cache.tasks.push(created);
                cache.last_used_project_id = Some(project_id.clone());
                cache.expanded_projects.insert(project_id, true);
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ApiError::Rejected(reason)) => {
            let temp_id = next_offline_temp_id();
            let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            let cache = storage::update_cache_in_dir(dir, |cache| {
                cache.failed_ops.push(FailedOp {
                    op: OfflineOp::CreateTask {
                        temp_id: temp_id.clone(),
                        project_id: project_id.clone(),
                        title: trimmed_title.clone(),
                        due_date: normalized_due.clone(),
                        notes: normalized_notes.clone(),
                        parent_id: normalized_parent.clone(),
                    },
                    reason,
                    failed_at,
                });
                cache.tasks.push(TaskItem {
                    id: temp_id,
                    project_id: project_id.clone(),
                    title: trimmed_title,
                    notes: normalized_notes,
                    due_date: normalized_due,
                    parent_id: normalized_parent,
                    completed: false,
                    completed_at: None,
                });
                cache.last_used_project_id = Some(project_id.clone());
                cache.expanded_projects.insert(project_id, true);
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ref err @ (ApiError::Network(_) | ApiError::AuthExpired(_))) => {
            let is_network = matches!(err, ApiError::Network(_));
            let temp_id = next_offline_temp_id();
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if !is_network {
                    cache.auth_expired = true;
                }
                storage::enqueue_create(
                    &mut cache.offline_queue,
                    temp_id.clone(),
                    project_id.clone(),
                    trimmed_title.clone(),
                    normalized_due.clone(),
                    normalized_notes.clone(),
                    normalized_parent.clone(),
                );
                cache.tasks.push(TaskItem {
                    id: temp_id,
                    project_id: project_id.clone(),
                    title: trimmed_title,
                    notes: normalized_notes,
                    due_date: normalized_due,
                    parent_id: normalized_parent,
                    completed: false,
                    completed_at: None,
                });
                cache.last_used_project_id = Some(project_id.clone());
                cache.expanded_projects.insert(project_id, true);
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: is_network,
            })
        }
        Err(err) => Err(err.to_string()),
    }
}

pub async fn create_task(
    project_id: String,
    title: String,
    due_date: Option<String>,
    notes: Option<String>,
    parent_id: Option<String>,
) -> Result<WriteResult, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    create_task_in_dir_with(
        &dir,
        project_id,
        title,
        due_date,
        notes,
        parent_id,
        |pid, t, d, n, p| async move {
            with_auth_retry(move |token| {
                let pid = pid.clone();
                let t = t.clone();
                let d = d.clone();
                let n = n.clone();
                let p = p.clone();
                async move {
                    create_task_remote(
                        &token,
                        &pid,
                        &t,
                        d.as_deref(),
                        n.as_deref(),
                        p.as_deref(),
                    )
                    .await
                }
            })
            .await
        },
    )
    .await
}

async fn update_task_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    task_id: String,
    patch: UpdateTaskPatch,
    update_remote: F,
) -> Result<WriteResult, String>
where
    F: FnOnce(
        String,
        String,
        Option<String>,
        Option<String>,
        Option<Option<String>>,
    ) -> Fut,
    Fut: Future<Output = Result<TaskItem, ApiError>>,
{
    let normalized_title = match patch.title {
        Some(t) => {
            let trimmed = t.trim().to_string();
            if trimmed.is_empty() {
                return Err("Judul tugas tidak boleh kosong.".to_string());
            }
            Some(trimmed)
        }
        None => None,
    };
    let normalized_notes = patch.notes.map(|n| n.trim().to_string());
    let normalized_due = patch.due.map(|opt| non_empty_trimmed(opt.as_deref()));

    if normalized_title.is_none() && normalized_notes.is_none() && normalized_due.is_none() {
        let cache = storage::load_cache_from_dir(dir)?;
        return Ok(WriteResult {
            cache,
            queued_offline: false,
        });
    }

    // Keep edits on unsynced offline-* tasks local so Google API never receives a temp ID.
    let current = storage::load_cache_from_dir(dir)?;
    if storage::has_failed_offline_create(&current.failed_ops, &task_id) {
        let cache = storage::update_cache_in_dir(dir, |cache| {
            storage::patch_failed_offline_create(
                &mut cache.failed_ops,
                &task_id,
                &normalized_title,
                &normalized_notes,
                &normalized_due,
            );
            storage::apply_task_update(
                &mut cache.tasks,
                &task_id,
                &normalized_title,
                &normalized_notes,
                &normalized_due,
            );
        })?;
        return Ok(WriteResult {
            cache,
            queued_offline: false,
        });
    }
    if storage::has_pending_offline_create(&current.offline_queue, &task_id) {
        let cache = storage::update_cache_in_dir(dir, |cache| {
            storage::apply_task_update(
                &mut cache.tasks,
                &task_id,
                &normalized_title,
                &normalized_notes,
                &normalized_due,
            );
            storage::enqueue_update(
                &mut cache.offline_queue,
                project_id,
                task_id,
                normalized_title,
                normalized_notes,
                normalized_due,
            );
        })?;
        return Ok(WriteResult {
            cache,
            queued_offline: true,
        });
    }

    let remote = if waits_for_queue(dir, &task_id)? {
        Err(ApiError::Network(QUEUED_BEHIND.to_string()))
    } else {
        update_remote(
            project_id.clone(),
            task_id.clone(),
            normalized_title.clone(),
            normalized_notes.clone(),
            normalized_due.clone(),
        )
        .await
        .map_err(queue_if_busy)
    };
    match remote {
        Ok(updated) => {
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if let Some(existing) = cache.tasks.iter_mut().find(|t| t.id == task_id) {
                    *existing = updated;
                } else {
                    cache.tasks.push(updated);
                }
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ApiError::NotFound(_)) => {
            let _ = storage::update_cache_in_dir(dir, |cache| {
                storage::drop_queued_child_creates(&mut cache.offline_queue, &task_id);
                storage::remove_task_and_children(&mut cache.tasks, &task_id);
                storage::prune_local_ui_state(cache);
                cache.auth_expired = false;
            })?;
            Err("NOT_FOUND: Item sudah dihapus di Google Tasks.".to_string())
        }
        Err(ApiError::Rejected(reason)) => {
            let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            let cache = storage::update_cache_in_dir(dir, |cache| {
                storage::apply_task_update(
                    &mut cache.tasks,
                    &task_id,
                    &normalized_title,
                    &normalized_notes,
                    &normalized_due,
                );
                cache.failed_ops.push(FailedOp {
                    op: OfflineOp::UpdateTask {
                        project_id,
                        task_id,
                        title: normalized_title,
                        notes: normalized_notes,
                        due: normalized_due,
                    },
                    reason,
                    failed_at,
                });
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ref err @ (ApiError::Network(_) | ApiError::AuthExpired(_))) => {
            let is_network = matches!(err, ApiError::Network(_));
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if !is_network {
                    cache.auth_expired = true;
                }
                storage::apply_task_update(
                    &mut cache.tasks,
                    &task_id,
                    &normalized_title,
                    &normalized_notes,
                    &normalized_due,
                );
                storage::enqueue_update(
                    &mut cache.offline_queue,
                    project_id,
                    task_id,
                    normalized_title,
                    normalized_notes,
                    normalized_due,
                );
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: is_network,
            })
        }
        Err(err) => Err(err.to_string()),
    }
}

pub async fn update_task(
    project_id: String,
    task_id: String,
    patch: UpdateTaskPatch,
) -> Result<WriteResult, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    update_task_in_dir_with(
        &dir,
        project_id,
        task_id,
        patch,
        |pid, tid, title, notes, due| async move {
            with_auth_retry(move |token| {
                let pid = pid.clone();
                let tid = tid.clone();
                let title = title.clone();
                let notes = notes.clone();
                let due = due.clone();
                async move {
                    update_task_remote(
                        &token,
                        &pid,
                        &tid,
                        title.as_deref(),
                        notes.as_deref(),
                        due.as_ref().map(|d| d.as_deref()),
                    )
                    .await
                }
            })
            .await
        },
    )
    .await
}

fn has_pending_create_or_move(queue: &[OfflineOp], task_id: &str) -> bool {
    queue.iter().any(|op| {
        matches!(
            op,
            OfflineOp::CreateTask { temp_id, .. } if temp_id == task_id
        ) || matches!(
            op,
            OfflineOp::MoveTask { task_id: existing, .. } if existing == task_id
        )
    })
}

async fn move_task_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    task_id: String,
    destination_project_id: Option<String>,
    previous_task_id: Option<String>,
    move_remote: F,
) -> Result<WriteResult, String>
where
    F: FnOnce(String, String, Option<String>, Option<String>) -> Fut,
    Fut: Future<Output = Result<TaskItem, ApiError>>,
{
    let dest = non_empty_trimmed(destination_project_id.as_deref()).filter(|d| d != &project_id);
    let prev = non_empty_trimmed(previous_task_id.as_deref());

    if prev.as_deref() == Some(task_id.as_str()) {
        return Err("Tidak dapat memindahkan tugas setelah dirinya sendiri.".to_string());
    }

    let current = storage::load_cache_from_dir(dir)?;
    if storage::has_failed_offline_create(&current.failed_ops, &task_id) {
        let cache = storage::update_cache_in_dir(dir, |cache| {
            if let Some(ref next_proj) = dest {
                for item in &mut cache.failed_ops {
                    if let OfflineOp::CreateTask {
                        temp_id,
                        project_id: op_pid,
                        ..
                    } = &mut item.op
                    {
                        if temp_id == &task_id {
                            *op_pid = next_proj.clone();
                        }
                    }
                }
                storage::update_queued_ops_project_for_task(
                    &mut cache.offline_queue,
                    &task_id,
                    &project_id,
                    next_proj,
                );
                storage::carry_over_card_layout_on_category_move(
                    cache,
                    &project_id,
                    next_proj,
                    &task_id,
                    &task_id,
                );
            }
            storage::apply_move_task_to_cache(
                &mut cache.tasks,
                &task_id,
                dest.as_deref(),
                prev.as_deref(),
            );
        })?;
        return Ok(WriteResult {
            cache,
            queued_offline: false,
        });
    }

    let prev_pending_offline = prev
        .as_deref()
        .is_some_and(|p| has_pending_create_or_move(&current.offline_queue, p));
    if has_pending_create_or_move(&current.offline_queue, &task_id) || prev_pending_offline {
        let op_id = next_offline_id("move");
        let cache = storage::update_cache_in_dir(dir, |cache| {
            storage::enqueue_move(
                &mut cache.offline_queue,
                op_id,
                project_id.clone(),
                task_id.clone(),
                dest.clone(),
                prev.clone(),
            );
            if let Some(ref next_proj) = dest {
                storage::carry_over_card_layout_on_category_move(
                    cache,
                    &project_id,
                    next_proj,
                    &task_id,
                    &task_id,
                );
            }
            storage::apply_move_task_to_cache(
                &mut cache.tasks,
                &task_id,
                dest.as_deref(),
                prev.as_deref(),
            );
        })?;
        return Ok(WriteResult {
            cache,
            queued_offline: true,
        });
    }

    // Never send a failed offline-* temp ID in `previous` if the moved task itself is remote.
    let remote_prev = match prev.as_deref() {
        Some(p) if storage::has_failed_offline_create(&current.failed_ops, p) => {
            let target_project = dest.as_deref().unwrap_or(&project_id);
            let all_ids: std::collections::HashSet<&str> =
                current.tasks.iter().map(|t| t.id.as_str()).collect();
            let p_pos = current.tasks.iter().position(|t| t.id == p).unwrap_or(0);
            current.tasks[..p_pos]
                .iter()
                .rev()
                .find(|t| {
                    !t.completed
                        && t.project_id == target_project
                        && t.id != task_id
                        && t.parent_id
                            .as_deref()
                            .is_none_or(|pid| !all_ids.contains(pid))
                        && !storage::has_unsynced_offline_create(&current, &t.id)
                })
                .map(|t| t.id.clone())
        }
        other => other.map(str::to_string),
    };

    match move_remote(
        project_id.clone(),
        task_id.clone(),
        dest.clone(),
        remote_prev,
    )
    .await
    {
        Ok(moved) => {
            let cache = storage::update_cache_in_dir(dir, |cache| {
                // an edit or tick still queued is newer than what Google just answered
                let unsent = cache
                    .tasks
                    .iter()
                    .find(|t| t.id == task_id)
                    .filter(|_| cache.offline_queue.iter().any(|op| changes_task(op, &task_id)))
                    .cloned();
                let final_id = if moved.id != task_id {
                    let new_id = moved.id.clone();
                    if let Some(existing) = cache.tasks.iter_mut().find(|t| t.id == task_id) {
                        *existing = moved;
                    }
                    remap_task_id_across_cache(cache, &task_id, &new_id);
                    new_id
                } else {
                    if let Some(existing) = cache.tasks.iter_mut().find(|t| t.id == task_id) {
                        existing.title = moved.title;
                        existing.notes = moved.notes;
                        existing.due_date = moved.due_date;
                        existing.parent_id = moved.parent_id;
                        existing.completed = moved.completed;
                        existing.completed_at = moved.completed_at;
                    }
                    task_id.clone()
                };
                if let Some(local) = unsent {
                    if let Some(t) = cache.tasks.iter_mut().find(|t| t.id == final_id) {
                        (t.title, t.notes, t.due_date) = (local.title, local.notes, local.due_date);
                        (t.completed, t.completed_at) = (local.completed, local.completed_at);
                    }
                }
                if let Some(ref next_proj) = dest {
                    storage::update_queued_ops_project_for_task(
                        &mut cache.offline_queue,
                        &final_id,
                        &project_id,
                        next_proj,
                    );
                    storage::carry_over_card_layout_on_category_move(
                        cache,
                        &project_id,
                        next_proj,
                        &final_id,
                        &final_id,
                    );
                }
                storage::apply_move_task_to_cache(
                    &mut cache.tasks,
                    &final_id,
                    dest.as_deref(),
                    prev.as_deref(),
                );
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ApiError::NotFound(_)) => {
            let _ = storage::update_cache_in_dir(dir, |cache| {
                storage::drop_queued_child_creates(&mut cache.offline_queue, &task_id);
                storage::remove_task_and_children(&mut cache.tasks, &task_id);
                storage::clear_previous_task_id_refs(&mut cache.offline_queue, &task_id);
                storage::prune_local_ui_state(cache);
                cache.auth_expired = false;
            })?;
            Err("NOT_FOUND: Item sudah dihapus di Google Tasks.".to_string())
        }
        Err(ApiError::Rejected(reason)) => {
            let failed_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            let op_id = next_offline_id("move");
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if let Some(ref next_proj) = dest {
                    storage::carry_over_card_layout_on_category_move(
                        cache,
                        &project_id,
                        next_proj,
                        &task_id,
                        &task_id,
                    );
                }
                storage::apply_move_task_to_cache(
                    &mut cache.tasks,
                    &task_id,
                    dest.as_deref(),
                    prev.as_deref(),
                );
                cache.failed_ops.push(FailedOp {
                    op: OfflineOp::MoveTask {
                        id: op_id,
                        project_id,
                        task_id,
                        destination_project_id: dest,
                        previous_task_id: prev,
                    },
                    reason,
                    failed_at,
                });
                cache.auth_expired = false;
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: false,
            })
        }
        Err(ref err @ (ApiError::Network(_) | ApiError::AuthExpired(_))) => {
            let is_network = matches!(err, ApiError::Network(_));
            let op_id = next_offline_id("move");
            let cache = storage::update_cache_in_dir(dir, |cache| {
                if !is_network {
                    cache.auth_expired = true;
                }
                if let Some(ref next_proj) = dest {
                    storage::carry_over_card_layout_on_category_move(
                        cache,
                        &project_id,
                        next_proj,
                        &task_id,
                        &task_id,
                    );
                }
                storage::enqueue_move(
                    &mut cache.offline_queue,
                    op_id,
                    project_id,
                    task_id.clone(),
                    dest.clone(),
                    prev.clone(),
                );
                storage::apply_move_task_to_cache(
                    &mut cache.tasks,
                    &task_id,
                    dest.as_deref(),
                    prev.as_deref(),
                );
            })?;
            Ok(WriteResult {
                cache,
                queued_offline: is_network,
            })
        }
        Err(err) => Err(err.to_string()),
    }
}

pub async fn move_task(
    project_id: String,
    task_id: String,
    destination_project_id: Option<String>,
    previous_task_id: Option<String>,
) -> Result<WriteResult, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    move_task_in_dir_with(
        &dir,
        project_id,
        task_id,
        destination_project_id,
        previous_task_id,
        |pid, tid, dest, prev| async move {
            with_auth_retry(move |token| {
                let pid = pid.clone();
                let tid = tid.clone();
                let dest = dest.clone();
                let prev = prev.clone();
                async move {
                    move_task_remote(&token, &pid, &tid, dest.as_deref(), prev.as_deref()).await
                }
            })
            .await
        },
    )
    .await
}

pub async fn complete_task(project_id: String, task_id: String) -> Result<WriteResult, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    complete_task_in_dir_with(&dir, project_id, task_id, |pid, tid| async move {
        with_auth_retry(move |token| {
            let pid = pid.clone();
            let tid = tid.clone();
            async move { complete_task_remote(&token, &pid, &tid).await }
        })
        .await
    })
    .await
}

pub async fn uncomplete_task(project_id: String, task_id: String) -> Result<WriteResult, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    uncomplete_task_in_dir_with(&dir, project_id, task_id, |pid, tid| async move {
        with_auth_retry(move |token| {
            let pid = pid.clone();
            let tid = tid.clone();
            async move { uncomplete_task_remote(&token, &pid, &tid).await }
        })
        .await
    })
    .await
}

pub async fn delete_task(project_id: String, task_id: String) -> Result<WriteResult, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    delete_task_in_dir_with(&dir, project_id, task_id, |pid, tid| async move {
        with_auth_retry(move |token| {
            let pid = pid.clone();
            let tid = tid.clone();
            async move { delete_task_remote(&token, &pid, &tid).await }
        })
        .await
    })
    .await
}

async fn create_project_in_dir_with<F, Fut>(
    dir: &Path,
    title: &str,
    create_remote: F,
) -> Result<AppCache, String>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<Project, ApiError>>,
{
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("Nama kategori tidak boleh kosong.".to_string());
    }
    if trimmed.chars().count() > MAX_PROJECT_TITLE_CHARS {
        return Err(format!(
            "Nama kategori maksimal {MAX_PROJECT_TITLE_CHARS} karakter."
        ));
    }
    let project = create_remote(trimmed.to_string())
        .await
        .map_err(|err| err.to_string())?;
    storage::add_project_to_cache_in_dir(dir, project)
}

pub async fn create_project(title: String) -> Result<AppCache, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    create_project_in_dir_with(&dir, &title, |trimmed_title| async move {
        with_auth_retry(move |token| {
            let trimmed_title = trimmed_title.clone();
            async move { create_task_list_remote(&token, &trimmed_title).await }
        })
        .await
    })
    .await
}

async fn rename_project_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    title: &str,
    rename_remote: F,
) -> Result<AppCache, String>
where
    F: FnOnce(String, String) -> Fut,
    Fut: Future<Output = Result<Project, ApiError>>,
{
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("Nama kategori tidak boleh kosong.".to_string());
    }
    if trimmed.chars().count() > MAX_PROJECT_TITLE_CHARS {
        return Err(format!(
            "Nama kategori maksimal {MAX_PROJECT_TITLE_CHARS} karakter."
        ));
    }
    let updated = rename_remote(project_id.clone(), trimmed.to_string())
        .await
        .map_err(|err| err.to_string())?;
    storage::update_cache_in_dir(dir, |cache| {
        if let Some(existing) = cache.projects.iter_mut().find(|p| p.id == project_id) {
            existing.title = updated.title;
        } else {
            cache.projects.push(updated);
        }
        cache.auth_expired = false;
    })
}

pub async fn rename_project(project_id: String, title: String) -> Result<AppCache, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    rename_project_in_dir_with(&dir, project_id, &title, |pid, trimmed_title| async move {
        with_auth_retry(move |token| {
            let pid = pid.clone();
            let trimmed_title = trimmed_title.clone();
            async move { rename_task_list_remote(&token, &pid, &trimmed_title).await }
        })
        .await
    })
    .await
}

async fn delete_project_in_dir_with<F, Fut>(
    dir: &Path,
    project_id: String,
    delete_remote: F,
) -> Result<AppCache, String>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<(), ApiError>>,
{
    match delete_remote(project_id.clone()).await {
        Ok(()) | Err(ApiError::NotFound(_)) => {
            storage::remove_project_from_cache_in_dir(dir, &project_id)
        }
        Err(ApiError::Rejected(_)) => {
            Err("Daftar utama Google tidak dapat dihapus atau permintaan ditolak.".to_string())
        }
        Err(err) => Err(err.to_string()),
    }
}

pub async fn delete_project(project_id: String) -> Result<AppCache, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    delete_project_in_dir_with(&dir, project_id, |pid| async move {
        with_auth_retry(move |token| {
            let pid = pid.clone();
            async move { delete_task_list_remote(&token, &pid).await }
        })
        .await
    })
    .await
}

#[cfg(test)]
async fn retry_failed_ops_in_dir_with<F, Fut>(dir: &Path, execute: F) -> Result<AppCache, String>
where
    F: FnMut(OfflineOp) -> Fut,
    Fut: Future<Output = Result<Option<TaskItem>, ApiError>>,
{
    storage::requeue_failed_ops_in_dir(dir)?;
    flush_offline_queue_with(dir, execute)
        .await
        .map_err(|e| e.to_string())?;
    storage::load_cache_from_dir(dir)
}

pub async fn retry_failed_ops() -> Result<AppCache, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    storage::requeue_failed_ops_in_dir(&dir)?;
    sync_google_data_locked(&dir, true).await
}

pub async fn discard_failed_ops() -> Result<AppCache, String> {
    let _sync_guard = sync_lock().lock().await;
    let dir = storage::app_data_dir()?;
    let _file_lock = acquire_sync_file_lock(&dir).await?;
    storage::discard_failed_ops_in_dir(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn parse_tasks_maps_subtasks_completed_and_filters_deleted() {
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
                    "status": "completed",
                    "completed": "2026-11-27T08:00:00.000Z",
                    "hidden": true
                },
                {
                    "id": "t-hidden-active",
                    "title": "Tersembunyi",
                    "status": "needsAction",
                    "hidden": true
                },
                {
                    "id": "t-del",
                    "title": "Terhapus",
                    "status": "completed",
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
                    completed_at: None,
                },
                TaskItem {
                    id: "t-1a".to_string(),
                    project_id: "list-1".to_string(),
                    title: UNTITLED_FALLBACK.to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: Some("t-1".to_string()),
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "t-done".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Sudah selesai".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: true,
                    completed_at: Some("2026-11-27T08:00:00.000Z".to_string()),
                },
            ]
        );
    }

    #[test]
    fn is_completed_older_than_days_checks_cutoff_and_invalid_values() {
        let now = DateTime::parse_from_rfc3339("2026-11-29T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        // Strictly older than 7 days -> true
        assert!(is_completed_older_than_days(
            Some("2026-11-22T11:59:59Z"),
            now,
            7
        ));
        assert!(is_completed_older_than_days(
            Some("2026-11-20T00:00:00.000Z"),
            now,
            7
        ));

        // Exactly 7 days or newer -> false
        assert!(!is_completed_older_than_days(
            Some("2026-11-22T12:00:00Z"),
            now,
            7
        ));
        assert!(!is_completed_older_than_days(
            Some("2026-11-28T12:00:00Z"),
            now,
            7
        ));

        // Missing, empty, or invalid timestamps -> false (never auto-delete)
        assert!(!is_completed_older_than_days(None, now, 7));
        assert!(!is_completed_older_than_days(Some(""), now, 7));
        assert!(!is_completed_older_than_days(Some("   "), now, 7));
        assert!(!is_completed_older_than_days(Some("not-a-date"), now, 7));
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

    fn block_on<F: std::future::Future>(fut: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build tokio runtime")
            .block_on(fut)
    }

    fn make_temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "see_task_reminder_api_test_{label}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn flush_offline_queue_executes_in_fifo_order_and_clears_ops() {
        let dir = make_temp_dir("fifo_order");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-1".to_string(),
            "list-1".to_string(),
            "Buat model 3D".to_string(),
            Some("2026-11-28".to_string()),
            None,
            None,
        );
        storage::enqueue_complete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "remote-42".to_string(),
        );
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut executed = Vec::new();
        let result = block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op);
            async { Ok(None) }
        }));

        assert!(result.is_ok());
        assert_eq!(executed.len(), 2);
        assert!(matches!(executed[0], OfflineOp::CreateTask { .. }));
        assert!(matches!(executed[1], OfflineOp::CompleteTask { .. }));

        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.offline_queue.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_stops_on_mid_flush_network_error_preserving_remaining_fifo() {
        let dir = make_temp_dir("mid_flush_network");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-1".to_string(),
            "list-1".to_string(),
            "Op pertama".to_string(),
            None,
            None,
            None,
        );
        cache.tasks.push(TaskItem {
            id: "offline-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Op pertama".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::enqueue_complete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "remote-2".to_string(),
        );
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-3".to_string(),
            "list-2".to_string(),
            "Op ketiga".to_string(),
            None,
            None,
            None,
        );
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut call_count = 0usize;
        let result = block_on(flush_offline_queue_with(&dir, |_op| {
            call_count += 1;
            let current = call_count;
            async move {
                if current == 2 {
                    Err(ApiError::Network("timeout".to_string()))
                } else {
                    Ok(Some(TaskItem {
                        id: "google-real-1".to_string(),
                        project_id: "list-1".to_string(),
                        title: "Op pertama".to_string(),
                        notes: None,
                        due_date: None,
                        parent_id: None,
                        completed: false,
                        completed_at: None,
                    }))
                }
            }
        }));

        assert!(matches!(result, Err(ApiError::Network(_))));
        assert_eq!(call_count, 2);

        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert_eq!(after.tasks.len(), 1);
        assert_eq!(after.tasks[0].id, "google-real-1");
        assert_eq!(
            after.offline_queue,
            vec![
                OfflineOp::CompleteTask {
                    project_id: "list-1".to_string(),
                    task_id: "remote-2".to_string(),
                },
                OfflineOp::CreateTask {
                    temp_id: "offline-3".to_string(),
                    project_id: "list-2".to_string(),
                    title: "Op ketiga".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_skips_404_on_complete_and_deleted_list_on_create() {
        let dir = make_temp_dir("skip_404");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-deleted-list".to_string(),
            "missing-list".to_string(),
            "Tugas daftar terhapus".to_string(),
            None,
            None,
            None,
        );
        storage::enqueue_complete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "already-deleted-task".to_string(),
        );
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let result = block_on(flush_offline_queue_with(&dir, |_op| async {
            Err(ApiError::NotFound("Not Found".to_string()))
        }));

        assert!(result.is_ok());
        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.offline_queue.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_stops_on_auth_expired_and_preserves_queue() {
        let dir = make_temp_dir("auth_expired");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-1".to_string(),
            "list-1".to_string(),
            "Tetap tersimpan".to_string(),
            None,
            None,
            None,
        );
        storage::enqueue_complete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "remote-9".to_string(),
        );
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let result = block_on(flush_offline_queue_with(&dir, |_op| async {
            Err(ApiError::AuthExpired("token expired".to_string()))
        }));

        assert!(matches!(result, Err(ApiError::AuthExpired(_))));
        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.auth_expired);
        assert_eq!(after.offline_queue.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn completing_offline_created_task_before_sync_queues_behind_create_without_remote_call() {
        let dir = make_temp_dir("cancel_before_sync");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-77".to_string(),
            "list-1".to_string(),
            "Batal sebelum sinkron".to_string(),
            Some("2026-11-28".to_string()),
            None,
            None,
        );
        cache.tasks.push(TaskItem {
            id: "offline-77".to_string(),
            project_id: "list-1".to_string(),
            title: "Batal sebelum sinkron".to_string(),
            notes: None,
            due_date: Some("2026-11-28".to_string()),
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut remote_called = false;
        let result = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-77".to_string(),
            |_, _| {
                remote_called = true;
                async { Ok(()) }
            },
        ))
        .expect("complete offline-created task");

        assert!(!remote_called);
        assert!(result.queued_offline);
        assert_eq!(
            result.cache.offline_queue,
            vec![
                cache.offline_queue[0].clone(),
                OfflineOp::CompleteTask {
                    project_id: "list-1".to_string(),
                    task_id: "offline-77".to_string(),
                },
            ]
        );
        assert_eq!(result.cache.tasks.len(), 1);
        assert_eq!(result.cache.tasks[0].id, "offline-77");
        assert!(result.cache.tasks[0].completed);
        assert!(result.cache.tasks[0].completed_at.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_offline_created_task_before_sync_cancels_locally_without_remote_call() {
        let dir = make_temp_dir("delete_cancel_before_sync");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-88".to_string(),
            "list-1".to_string(),
            "Hapus sebelum sinkron".to_string(),
            Some("2026-11-28".to_string()),
            None,
            None,
        );
        cache.tasks.push(TaskItem {
            id: "offline-88".to_string(),
            project_id: "list-1".to_string(),
            title: "Hapus sebelum sinkron".to_string(),
            notes: None,
            due_date: Some("2026-11-28".to_string()),
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut remote_called = false;
        let result = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-88".to_string(),
            |_, _| {
                remote_called = true;
                async { Ok(()) }
            },
        ))
        .expect("delete offline-created task");

        assert!(!remote_called);
        assert!(!result.queued_offline);
        assert!(result.cache.offline_queue.is_empty());
        assert!(result.cache.tasks.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Creates a task through the real offline path and returns its temp id.
    fn create_offline_task(dir: &Path, title: &str, parent_id: Option<&str>) -> String {
        let res = block_on(create_task_in_dir_with(
            dir,
            "list-1".to_string(),
            title.to_string(),
            None,
            None,
            parent_id.map(str::to_string),
            |_, _, _, _, _| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect("create offline");
        res.cache.tasks.last().expect("offline task in cache").id.clone()
    }

    fn complete_op(task_id: &str) -> OfflineOp {
        OfflineOp::CompleteTask {
            project_id: "list-1".to_string(),
            task_id: task_id.to_string(),
        }
    }

    #[test]
    fn offline_create_complete_then_undo_keeps_task_and_queued_create() {
        let dir = make_temp_dir("offline_complete_undo");
        let id = create_offline_task(&dir, "Dibuat offline", None);
        let queue_before = storage::load_cache_from_dir(&dir).expect("load").offline_queue;
        assert_eq!(queue_before.len(), 1);

        let done = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id.clone(),
            |_, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("complete offline");
        assert!(done.queued_offline);
        let task = done
            .cache
            .tasks
            .iter()
            .find(|t| t.id == id)
            .expect("ticked task stays in the list");
        assert!(task.completed);
        assert!(task.completed_at.is_some());
        assert_eq!(
            done.cache.offline_queue,
            vec![queue_before[0].clone(), complete_op(&id)]
        );

        let undone = block_on(uncomplete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id.clone(),
            |_, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("undo offline");
        assert!(undone.queued_offline);
        let task = undone
            .cache
            .tasks
            .iter()
            .find(|t| t.id == id)
            .expect("undone task stays in the list");
        assert!(!task.completed);
        assert_eq!(task.completed_at, None);
        assert_eq!(undone.cache.offline_queue, queue_before);

        // Same state after the app is closed and opened again.
        assert_eq!(
            storage::load_cache_from_dir(&dir).expect("reload"),
            undone.cache
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repeated_tick_and_undo_on_offline_task_never_duplicates_ops() {
        let dir = make_temp_dir("offline_tick_repeat");
        let id = create_offline_task(&dir, "Judul lama", None);
        block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id.clone(),
            UpdateTaskPatch {
                title: Some("Judul baru".to_string()),
                notes: None,
                due: None,
            },
            |_, _, _, _, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("edit offline");
        let queue_before = storage::load_cache_from_dir(&dir).expect("load").offline_queue;
        assert_eq!(queue_before.len(), 2);

        for done in [true, true, false, false, true] {
            let res = if done {
                block_on(complete_task_in_dir_with(
                    &dir,
                    "list-1".to_string(),
                    id.clone(),
                    |_, _| async { panic!("Google must not receive a temp id") },
                ))
            } else {
                block_on(uncomplete_task_in_dir_with(
                    &dir,
                    "list-1".to_string(),
                    id.clone(),
                    |_, _| async { panic!("Google must not receive a temp id") },
                ))
            }
            .expect("toggle offline");

            let mut expected = queue_before.clone();
            if done {
                expected.push(complete_op(&id));
            }
            assert_eq!(res.cache.offline_queue, expected);
            assert_eq!(res.cache.tasks.len(), 1);
            assert_eq!(res.cache.tasks[0].title, "Judul baru");
            assert_eq!(res.cache.tasks[0].completed, done);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn completing_offline_parent_keeps_offline_subtask_and_flushes_in_order() {
        let dir = make_temp_dir("offline_parent_tick");
        let parent = create_offline_task(&dir, "Induk", None);
        let child = create_offline_task(&dir, "Anak", Some(&parent));

        let done = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            parent.clone(),
            |_, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("complete offline parent");
        assert_eq!(done.cache.tasks.len(), 2);
        assert_eq!(done.cache.offline_queue.len(), 3);
        assert_eq!(done.cache.offline_queue[2], complete_op(&parent));

        let mut executed = Vec::new();
        block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op.clone());
            let created = match op {
                OfflineOp::CreateTask {
                    temp_id,
                    project_id,
                    title,
                    parent_id,
                    ..
                } => Some(TaskItem {
                    title,
                    ..make_api_test_task(
                        &format!("real-{temp_id}"),
                        &project_id,
                        parent_id.as_deref(),
                    )
                }),
                _ => None,
            };
            async move { Ok(created) }
        }))
        .expect("flush");

        let real_parent = format!("real-{parent}");
        let real_child = format!("real-{child}");
        assert_eq!(executed.len(), 3);
        assert!(matches!(
            &executed[1],
            OfflineOp::CreateTask { temp_id, parent_id: Some(pid), .. }
                if temp_id == &child && pid == &real_parent
        ));
        assert_eq!(executed[2], complete_op(&real_parent));

        let after = storage::load_cache_from_dir(&dir).expect("reload");
        assert!(after.offline_queue.is_empty());
        let p = after.tasks.iter().find(|t| t.id == real_parent).expect("parent");
        assert!(p.completed);
        let c = after.tasks.iter().find(|t| t.id == real_child).expect("child");
        assert!(!c.completed);
        assert_eq!(c.parent_id.as_deref(), Some(real_parent.as_str()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_ticked_offline_task_cancels_create_and_complete() {
        let dir = make_temp_dir("offline_tick_delete");
        let id = create_offline_task(&dir, "Centang lalu hapus", None);
        block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id.clone(),
            |_, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("complete offline");

        let mut remote_called = false;
        let deleted = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id,
            |_, _| {
                remote_called = true;
                async { Ok(()) }
            },
        ))
        .expect("delete offline");
        assert!(!remote_called);
        assert!(!deleted.queued_offline);
        assert!(deleted.cache.offline_queue.is_empty());
        assert!(deleted.cache.tasks.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flushing_offline_create_moves_time_and_created_stamp_to_real_id() {
        let dir = make_temp_dir("flush_task_time");
        let id = create_offline_task(&dir, "Berjam", None);
        storage::set_task_time_in_dir(&dir, id.clone(), Some("14:30".to_string()))
            .expect("set time");
        storage::stamp_task_created_in_dir(&dir, "2026-12-23T10:00").expect("stamp");

        block_on(flush_offline_queue_with(&dir, |op| {
            let answer = match op {
                OfflineOp::CreateTask {
                    project_id, title, ..
                } => Some(TaskItem {
                    title,
                    ..make_api_test_task("real-1", &project_id, None)
                }),
                _ => None,
            };
            async move { Ok(answer) }
        }))
        .expect("flush");

        let after = storage::load_cache_from_dir(&dir).expect("reload");
        assert_eq!(after.task_times.get("real-1").map(String::as_str), Some("14:30"));
        assert_eq!(
            after.task_created.get("real-1").map(String::as_str),
            Some("2026-12-23T10:00")
        );
        assert!(!after.task_times.contains_key(&id));
        assert!(!after.task_created.contains_key(&id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_stopped_after_create_keeps_tick_and_edit_under_real_id() {
        let dir = make_temp_dir("flush_stop_after_create");
        let id = create_offline_task(&dir, "Judul lama", None);
        block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id.clone(),
            UpdateTaskPatch {
                title: Some("Judul baru".to_string()),
                notes: None,
                due: None,
            },
            |_, _, _, _, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("edit offline");
        block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id,
            |_, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("complete offline");

        // The create reaches Google, then Google turns busy.
        let result = block_on(flush_offline_queue_with(&dir, |op| {
            let answer = match op {
                OfflineOp::CreateTask {
                    project_id, title, ..
                } => Ok(Some(TaskItem {
                    title,
                    ..make_api_test_task("real-1", &project_id, None)
                })),
                _ => Err(ApiError::Api {
                    status: 429,
                    message: "busy".to_string(),
                }),
            };
            async move { answer }
        }));
        assert!(matches!(result, Err(ApiError::Api { status: 429, .. })));

        let expected_queue = vec![
            OfflineOp::UpdateTask {
                project_id: "list-1".to_string(),
                task_id: "real-1".to_string(),
                title: Some("Judul baru".to_string()),
                notes: None,
                due: None,
            },
            complete_op("real-1"),
        ];
        let mid = storage::load_cache_from_dir(&dir).expect("reload after stop");
        assert_eq!(mid.offline_queue, expected_queue);
        assert_eq!(mid.tasks.len(), 1);
        assert_eq!(mid.tasks[0].id, "real-1");
        assert_eq!(mid.tasks[0].title, "Judul baru");
        assert!(mid.tasks[0].completed);
        assert!(mid.tasks[0].completed_at.is_some());

        // A new flush, as after a restart: nothing is remembered in memory.
        let mut executed = Vec::new();
        block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op);
            async { Ok(None) }
        }))
        .expect("second flush");
        assert_eq!(executed, expected_queue);
        let after = storage::load_cache_from_dir(&dir).expect("reload");
        assert!(after.offline_queue.is_empty());
        assert!(after.tasks[0].completed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    const BUSY_STATUSES: [u16; 4] = [429, 500, 502, 503];

    fn busy(status: u16) -> ApiError {
        ApiError::Api {
            status,
            message: "Backend Error".to_string(),
        }
    }

    fn uncomplete_op(task_id: &str) -> OfflineOp {
        OfflineOp::UncompleteTask {
            project_id: "list-1".to_string(),
            task_id: task_id.to_string(),
        }
    }

    fn title_op(task_id: &str, title: &str) -> OfflineOp {
        OfflineOp::UpdateTask {
            project_id: "list-1".to_string(),
            task_id: task_id.to_string(),
            title: Some(title.to_string()),
            notes: None,
            due: None,
        }
    }

    #[test]
    fn complete_is_queued_when_google_is_busy() {
        for status in BUSY_STATUSES {
            let dir = make_temp_dir("busy_complete");
            let seed = AppCache {
                tasks: vec![
                    make_api_test_task("parent-1", "list-1", None),
                    make_api_test_task("sub-1", "list-1", Some("parent-1")),
                ],
                ..AppCache::default()
            };
            storage::save_cache_to_dir(&dir, &seed).expect("save seed");

            let res = block_on(complete_task_in_dir_with(
                &dir,
                "list-1".to_string(),
                "sub-1".to_string(),
                |_, _| async move { Err(busy(status)) },
            ))
            .unwrap_or_else(|e| panic!("HTTP {status} must queue the tick, got: {e}"));

            assert!(res.queued_offline);
            assert!(!res.cache.auth_expired);
            assert!(res.cache.failed_ops.is_empty());
            assert_eq!(res.cache.offline_queue, vec![complete_op("sub-1")]);
            assert!(!res.cache.tasks[0].completed, "parent stays open");
            assert!(res.cache.tasks[1].completed);
            assert!(res.cache.tasks[1].completed_at.is_some());
            assert_eq!(storage::load_cache_from_dir(&dir).expect("reload"), res.cache);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn uncomplete_is_queued_when_google_is_busy() {
        for status in BUSY_STATUSES {
            let dir = make_temp_dir("busy_uncomplete");
            let mut task = make_api_test_task("remote-1", "list-1", None);
            task.completed = true;
            task.completed_at = Some("2026-12-23T00:00:00Z".to_string());
            let seed = AppCache {
                tasks: vec![task],
                ..AppCache::default()
            };
            storage::save_cache_to_dir(&dir, &seed).expect("save seed");

            let res = block_on(uncomplete_task_in_dir_with(
                &dir,
                "list-1".to_string(),
                "remote-1".to_string(),
                |_, _| async move { Err(busy(status)) },
            ))
            .unwrap_or_else(|e| panic!("HTTP {status} must queue the undo, got: {e}"));

            assert!(res.queued_offline);
            assert!(!res.cache.auth_expired);
            assert!(res.cache.failed_ops.is_empty());
            assert_eq!(res.cache.offline_queue, vec![uncomplete_op("remote-1")]);
            assert!(!res.cache.tasks[0].completed);
            assert_eq!(res.cache.tasks[0].completed_at, None);
            assert_eq!(storage::load_cache_from_dir(&dir).expect("reload"), res.cache);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn edit_is_queued_when_google_is_busy() {
        for status in BUSY_STATUSES {
            let dir = make_temp_dir("busy_edit");
            let mut task = make_api_test_task("remote-1", "list-1", None);
            task.due_date = Some("2026-12-24".to_string());
            let seed = AppCache {
                tasks: vec![task],
                ..AppCache::default()
            };
            storage::save_cache_to_dir(&dir, &seed).expect("save seed");

            let res = block_on(update_task_in_dir_with(
                &dir,
                "list-1".to_string(),
                "remote-1".to_string(),
                UpdateTaskPatch {
                    title: Some("Judul baru".to_string()),
                    notes: Some("Catatan baru".to_string()),
                    due: Some(None),
                },
                |_, _, _, _, _| async move { Err(busy(status)) },
            ))
            .unwrap_or_else(|e| panic!("HTTP {status} must queue the edit, got: {e}"));

            assert!(res.queued_offline);
            assert!(!res.cache.auth_expired);
            assert!(res.cache.failed_ops.is_empty());
            assert_eq!(
                res.cache.offline_queue,
                vec![OfflineOp::UpdateTask {
                    project_id: "list-1".to_string(),
                    task_id: "remote-1".to_string(),
                    title: Some("Judul baru".to_string()),
                    notes: Some("Catatan baru".to_string()),
                    due: Some(None),
                }]
            );
            assert_eq!(res.cache.tasks[0].title, "Judul baru");
            assert_eq!(res.cache.tasks[0].notes.as_deref(), Some("Catatan baru"));
            assert_eq!(res.cache.tasks[0].due_date, None);
            assert_eq!(storage::load_cache_from_dir(&dir).expect("reload"), res.cache);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn undo_waits_behind_queued_tick_so_flush_cannot_tick_again() {
        let dir = make_temp_dir("undo_behind_tick");
        let mut task = make_api_test_task("remote-1", "list-1", None);
        task.completed = true;
        let seed = AppCache {
            tasks: vec![task],
            offline_queue: vec![complete_op("remote-1")],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let mut remote_called = false;
        let res = block_on(uncomplete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-1".to_string(),
            |_, _| {
                remote_called = true;
                async { Ok(()) }
            },
        ))
        .expect("undo");
        assert!(!remote_called, "undo must wait for the queued tick");
        assert!(res.queued_offline);
        assert_eq!(res.cache.offline_queue, vec![uncomplete_op("remote-1")]);

        let mut executed = Vec::new();
        block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op);
            async { Ok(None) }
        }))
        .expect("flush");
        assert_eq!(executed, vec![uncomplete_op("remote-1")]);
        let after = storage::load_cache_from_dir(&dir).expect("reload");
        assert!(after.offline_queue.is_empty());
        assert!(!after.tasks[0].completed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn edit_and_tick_wait_behind_queued_edit_in_order() {
        let dir = make_temp_dir("edit_behind_edit");
        let mut task = make_api_test_task("remote-1", "list-1", None);
        task.title = "Satu".to_string();
        let seed = AppCache {
            tasks: vec![task],
            offline_queue: vec![title_op("remote-1", "Satu")],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let mut remote_called = false;
        let edited = block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-1".to_string(),
            UpdateTaskPatch {
                title: Some("Dua".to_string()),
                notes: None,
                due: None,
            },
            |_, _, _, _, _| {
                remote_called = true;
                async { Ok(make_api_test_task("remote-1", "list-1", None)) }
            },
        ))
        .expect("second edit");
        assert!(!remote_called, "a newer edit must wait for the queued one");
        assert!(edited.queued_offline);
        assert_eq!(edited.cache.tasks[0].title, "Dua");

        let mut tick_called = false;
        let ticked = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-1".to_string(),
            |_, _| {
                tick_called = true;
                async { Ok(()) }
            },
        ))
        .expect("tick");
        assert!(!tick_called, "the tick must wait for the queued edits");
        let expected = vec![
            title_op("remote-1", "Satu"),
            title_op("remote-1", "Dua"),
            complete_op("remote-1"),
        ];
        assert_eq!(ticked.cache.offline_queue, expected);

        let mut executed = Vec::new();
        block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op);
            async { Ok(None) }
        }))
        .expect("flush");
        assert_eq!(executed, expected);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_replaces_queued_tick_instead_of_racing_it() {
        let dir = make_temp_dir("delete_behind_tick");
        let mut task = make_api_test_task("remote-1", "list-1", None);
        task.completed = true;
        let seed = AppCache {
            tasks: vec![task],
            offline_queue: vec![complete_op("remote-1")],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let mut remote_called = false;
        let res = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-1".to_string(),
            |_, _| {
                remote_called = true;
                async { Ok(()) }
            },
        ))
        .expect("delete");
        assert!(!remote_called);
        assert!(res.queued_offline);
        assert!(res.cache.tasks.is_empty());
        assert_eq!(
            res.cache.offline_queue,
            vec![OfflineOp::DeleteTask {
                project_id: "list-1".to_string(),
                task_id: "remote-1".to_string(),
            }]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Guard: passes before and after the fix.
    #[test]
    fn other_errors_and_other_tasks_do_not_use_the_queue() {
        let dir = make_temp_dir("busy_guard");
        let seed = AppCache {
            tasks: vec![
                make_api_test_task("remote-1", "list-1", None),
                make_api_test_task("remote-2", "list-1", None),
            ],
            offline_queue: vec![title_op("remote-1", "Antre")],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        // 409 is not "busy": it still fails and changes nothing.
        let err = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-2".to_string(),
            |_, _| async { Err(busy(409)) },
        ))
        .expect_err("409 must still fail");
        assert!(err.starts_with("API_ERROR: HTTP 409"));
        assert_eq!(storage::load_cache_from_dir(&dir).expect("reload"), seed);

        // A queued op for remote-1 does not hold back remote-2.
        let mut remote_called = false;
        let res = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-2".to_string(),
            |_, _| {
                remote_called = true;
                async { Ok(()) }
            },
        ))
        .expect("tick another task");
        assert!(remote_called);
        assert!(!res.queued_offline);
        assert_eq!(res.cache.offline_queue, seed.offline_queue);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_task_queues_offline_on_network_error() {
        let dir = make_temp_dir("delete_offline_network");
        let mut cache = AppCache::default();
        cache.tasks.push(TaskItem {
            id: "remote-55".to_string(),
            project_id: "list-1".to_string(),
            title: "Hapus saat offline".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let result = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-55".to_string(),
            |_, _| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect("queue delete offline");

        assert!(result.queued_offline);
        assert!(result.cache.tasks.is_empty());
        assert_eq!(
            result.cache.offline_queue,
            vec![OfflineOp::DeleteTask {
                project_id: "list-1".to_string(),
                task_id: "remote-55".to_string(),
            }]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_wait_behind_queued_move_instead_of_hitting_remote() {
        let dir = make_temp_dir("write_behind_move");
        let task = |id: &str, parent: Option<&str>| TaskItem {
            id: id.to_string(),
            project_id: "list-new".to_string(),
            title: id.to_string(),
            notes: None,
            due_date: None,
            parent_id: parent.map(str::to_string),
            completed: false,
            completed_at: None,
        };
        let mut cache = AppCache::default();
        cache.tasks = vec![task("moved", None), task("child", Some("moved"))];
        cache.offline_queue.push(OfflineOp::MoveTask {
            id: "move-1".to_string(),
            project_id: "list-old".to_string(),
            task_id: "moved".to_string(),
            destination_project_id: Some("list-new".to_string()),
            previous_task_id: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let child = block_on(complete_task_in_dir_with(
            &dir,
            "list-new".to_string(),
            "child".to_string(),
            |_, _| async { panic!("remote must not be called") },
        ))
        .expect("complete queues");
        assert!(child.queued_offline);
        assert_eq!(child.cache.offline_queue.len(), 2);

        let deleted = block_on(delete_task_in_dir_with(
            &dir,
            "list-new".to_string(),
            "moved".to_string(),
            |_, _| async { panic!("remote must not be called") },
        ))
        .expect("delete queues");
        // The move is dropped, so the delete must target the list the server still uses.
        assert!(deleted.cache.offline_queue.iter().any(|op| matches!(
            op,
            OfflineOp::DeleteTask { project_id, task_id }
                if project_id == "list-old" && task_id == "moved"
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_task_treats_not_found_as_success() {
        let dir = make_temp_dir("delete_not_found");
        let mut cache = AppCache::default();
        cache.auth_expired = true;
        cache.tasks.push(TaskItem {
            id: "sub-404".to_string(),
            project_id: "list-1".to_string(),
            title: "Subtask sudah terhapus di remote".to_string(),
            notes: None,
            due_date: None,
            parent_id: Some("parent-1".to_string()),
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let result = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "sub-404".to_string(),
            |_, _| async { Err(ApiError::NotFound("Not Found".to_string())) },
        ))
        .expect("404 delete should succeed");

        assert!(!result.queued_offline);
        assert!(!result.cache.auth_expired);
        assert!(result.cache.tasks.is_empty());
        assert!(result.cache.offline_queue.is_empty());
        assert!(result.cache.failed_ops.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_executes_delete_task_in_fifo_and_skips_404() {
        let dir = make_temp_dir("flush_delete_404");
        let mut cache = AppCache::default();
        storage::enqueue_delete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "remote-10".to_string(),
        );
        storage::enqueue_delete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "already-gone-404".to_string(),
        );
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut executed = Vec::new();
        let result = block_on(flush_offline_queue_with(&dir, |op| {
            let is_missing = matches!(
                &op,
                OfflineOp::DeleteTask { task_id, .. } if task_id == "already-gone-404"
            );
            executed.push(op);
            async move {
                if is_missing {
                    Err(ApiError::NotFound("Not Found".to_string()))
                } else {
                    Ok(None)
                }
            }
        }));

        assert!(result.is_ok());
        assert_eq!(executed.len(), 2);
        assert!(matches!(
            &executed[0],
            OfflineOp::DeleteTask { task_id, .. } if task_id == "remote-10"
        ));
        assert!(matches!(
            &executed[1],
            OfflineOp::DeleteTask { task_id, .. } if task_id == "already-gone-404"
        ));

        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.offline_queue.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_expired_completed_tasks_deletes_only_old_completed_items() {
        let now = DateTime::parse_from_rfc3339("2026-11-29T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut tasks = vec![
            TaskItem {
                id: "active-parent".to_string(),
                project_id: "list-1".to_string(),
                title: "Parent aktif".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
            TaskItem {
                id: "old-sub-of-active".to_string(),
                project_id: "list-1".to_string(),
                title: "Subtask selesai 10h lalu".to_string(),
                notes: None,
                due_date: None,
                parent_id: Some("active-parent".to_string()),
                completed: true,
                completed_at: Some("2026-11-19T00:00:00Z".to_string()),
            },
            TaskItem {
                id: "expired-done".to_string(),
                project_id: "list-1".to_string(),
                title: "Selesai 8h lalu".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: true,
                completed_at: Some("2026-11-21T11:59:59Z".to_string()),
            },
            TaskItem {
                id: "expired-done-child".to_string(),
                project_id: "list-1".to_string(),
                title: "Child dari expired".to_string(),
                notes: None,
                due_date: None,
                parent_id: Some("expired-done".to_string()),
                completed: true,
                completed_at: Some("2026-11-28T00:00:00Z".to_string()),
            },
            TaskItem {
                id: "recent-done".to_string(),
                project_id: "list-1".to_string(),
                title: "Selesai 6h lalu".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: true,
                completed_at: Some("2026-11-23T12:00:00Z".to_string()),
            },
            TaskItem {
                id: "invalid-ts-done".to_string(),
                project_id: "list-1".to_string(),
                title: "Tanpa timestamp".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: true,
                completed_at: None,
            },
        ];

        let mut deleted_ids = Vec::new();
        block_on(prune_expired_completed_tasks_with(
            &mut tasks,
            now,
            7,
            |_pid, tid| {
                deleted_ids.push(tid);
                async { Ok(()) }
            },
        ));

        assert_eq!(deleted_ids, vec!["expired-done"]);
        let remaining: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            remaining,
            vec![
                "active-parent",
                "old-sub-of-active",
                "recent-done",
                "invalid-ts-done",
            ]
        );
    }

    #[test]
    fn complete_uncomplete_and_delete_update_subtasks_in_cache() {
        let dir = make_temp_dir("subtask_ops");
        let mut cache = AppCache::default();
        cache.tasks.push(TaskItem {
            id: "parent-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Parent".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        cache.tasks.push(TaskItem {
            id: "sub-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Subtask 1".to_string(),
            notes: None,
            due_date: None,
            parent_id: Some("parent-1".to_string()),
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let res_complete = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "sub-1".to_string(),
            |_, _| async { Ok(()) },
        ))
        .expect("complete subtask");
        let sub = res_complete
            .cache
            .tasks
            .iter()
            .find(|t| t.id == "sub-1")
            .expect("subtask remains in cache");
        assert!(sub.completed);
        assert!(sub.completed_at.is_some());

        let res_uncomplete = block_on(uncomplete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "sub-1".to_string(),
            |_, _| async { Ok(()) },
        ))
        .expect("uncomplete subtask");
        let sub = res_uncomplete
            .cache
            .tasks
            .iter()
            .find(|t| t.id == "sub-1")
            .expect("subtask still in cache");
        assert!(!sub.completed);
        assert_eq!(sub.completed_at, None);

        let res_delete = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "sub-1".to_string(),
            |_, _| async { Ok(()) },
        ))
        .expect("delete subtask");
        let remaining: Vec<&str> = res_delete.cache.tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(remaining, vec!["parent-1"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_task_in_dir_with_notes_and_parent_id_online_and_offline() {
        let dir = make_temp_dir("create_notes_parent");

        let mut captured_args = None;
        let online_res = block_on(create_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "  Isolasi Zona B  ".to_string(),
            None,
            Some("  Cek ducting HEPA H14  ".to_string()),
            Some("parent-99".to_string()),
            |pid, title, due, notes, parent_id| {
                captured_args = Some((pid.clone(), title.clone(), due.clone(), notes.clone(), parent_id.clone()));
                async move {
                    Ok(TaskItem {
                        id: "remote-101".to_string(),
                        project_id: pid,
                        title,
                        notes,
                        due_date: due,
                        parent_id,
                        completed: false,
                        completed_at: None,
                    })
                }
            },
        ))
        .expect("online create with notes and parent");

        assert!(!online_res.queued_offline);
        assert_eq!(
            captured_args,
            Some((
                "list-1".to_string(),
                "Isolasi Zona B".to_string(),
                None,
                Some("Cek ducting HEPA H14".to_string()),
                Some("parent-99".to_string()),
            ))
        );
        assert_eq!(online_res.cache.tasks.len(), 1);
        assert_eq!(
            online_res.cache.tasks[0].notes.as_deref(),
            Some("Cek ducting HEPA H14")
        );
        assert_eq!(
            online_res.cache.tasks[0].parent_id.as_deref(),
            Some("parent-99")
        );

        let offline_res = block_on(create_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "Subtask offline".to_string(),
            None,
            Some("Detail lokal".to_string()),
            Some("remote-101".to_string()),
            |_, _, _, _, _| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect("offline create with notes and parent");

        assert!(offline_res.queued_offline);
        assert_eq!(offline_res.cache.offline_queue.len(), 1);
        match &offline_res.cache.offline_queue[0] {
            OfflineOp::CreateTask {
                temp_id,
                project_id,
                title,
                due_date,
                notes,
                parent_id,
            } => {
                assert!(temp_id.starts_with("offline-"));
                assert_eq!(project_id, "list-1");
                assert_eq!(title, "Subtask offline");
                assert_eq!(due_date, &None);
                assert_eq!(notes.as_deref(), Some("Detail lokal"));
                assert_eq!(parent_id.as_deref(), Some("remote-101"));
            }
            other => panic!("expected CreateTask, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_remaps_offline_parent_id_to_real_google_id() {
        let dir = make_temp_dir("remap_offline_parent");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-parent-1".to_string(),
            "list-1".to_string(),
            "Revisi denah lantai 2".to_string(),
            Some("2026-11-29".to_string()),
            None,
            None,
        );
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-child-1".to_string(),
            "list-1".to_string(),
            "Grid AS 1-4".to_string(),
            None,
            None,
            Some("offline-parent-1".to_string()),
        );
        cache.tasks.push(TaskItem {
            id: "offline-parent-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Revisi denah lantai 2".to_string(),
            notes: None,
            due_date: Some("2026-11-29".to_string()),
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        cache.tasks.push(TaskItem {
            id: "offline-child-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Grid AS 1-4".to_string(),
            notes: None,
            due_date: None,
            parent_id: Some("offline-parent-1".to_string()),
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut received_parent_ids = Vec::new();
        let result = block_on(flush_offline_queue_with(&dir, |op| {
            let captured = match op {
                OfflineOp::CreateTask {
                    temp_id,
                    project_id,
                    title,
                    due_date,
                    notes,
                    parent_id,
                } => {
                    received_parent_ids.push((temp_id.clone(), parent_id.clone()));
                    let real_id = if temp_id == "offline-parent-1" {
                        "google-parent-777".to_string()
                    } else {
                        "google-child-888".to_string()
                    };
                    Some(TaskItem {
                        id: real_id,
                        project_id,
                        title,
                        notes,
                        due_date,
                        parent_id,
                        completed: false,
                        completed_at: None,
                    })
                }
                _ => None,
            };
            async move { Ok(captured) }
        }));

        assert!(result.is_ok());
        assert_eq!(
            received_parent_ids,
            vec![
                ("offline-parent-1".to_string(), None),
                (
                    "offline-child-1".to_string(),
                    Some("google-parent-777".to_string()),
                ),
            ]
        );

        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.offline_queue.is_empty());
        assert_eq!(after.tasks.len(), 2);
        let child = after
            .tasks
            .iter()
            .find(|t| t.id == "google-child-888")
            .expect("remapped child in cache");
        assert_eq!(child.parent_id.as_deref(), Some("google-parent-777"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_parent_online_and_flush_404_drop_queued_offline_child_creates() {
        let dir = make_temp_dir("delete_parent_drops_child_queue");
        let mut cache = AppCache::default();
        cache.tasks.push(TaskItem {
            id: "remote-parent-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Parent remote".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        cache.tasks.push(TaskItem {
            id: "offline-child-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Child offline".to_string(),
            notes: None,
            due_date: None,
            parent_id: Some("remote-parent-1".to_string()),
            completed: false,
            completed_at: None,
        });
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-child-1".to_string(),
            "list-1".to_string(),
            "Child offline".to_string(),
            None,
            None,
            Some("remote-parent-1".to_string()),
        );
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let res = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-parent-1".to_string(),
            |_, _| async { Ok(()) },
        ))
        .expect("online parent delete");

        assert!(!res.queued_offline);
        assert!(res.cache.tasks.is_empty());
        assert!(res.cache.offline_queue.is_empty());

        // Also verify 404 on CreateTask during flush drops queued children of that failed parent.
        let mut flush_cache = AppCache::default();
        storage::enqueue_create(
            &mut flush_cache.offline_queue,
            "offline-parent-404".to_string(),
            "missing-list".to_string(),
            "Parent 404".to_string(),
            None,
            None,
            None,
        );
        storage::enqueue_create(
            &mut flush_cache.offline_queue,
            "offline-child-404".to_string(),
            "missing-list".to_string(),
            "Child 404".to_string(),
            None,
            None,
            Some("offline-parent-404".to_string()),
        );
        storage::save_cache_to_dir(&dir, &flush_cache).expect("save flush seed");

        let mut calls = 0usize;
        let flush_res = block_on(flush_offline_queue_with(&dir, |_op| {
            calls += 1;
            async { Err(ApiError::NotFound("Not Found".to_string())) }
        }));
        assert!(flush_res.is_ok());
        assert_eq!(calls, 1);
        let after_flush = storage::load_cache_from_dir(&dir).expect("reload after flush");
        assert!(after_flush.offline_queue.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_preserves_old_subtask_of_recently_completed_parent_and_breaks_on_network_error() {
        let now = DateTime::parse_from_rfc3339("2026-11-29T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut tasks = vec![
            TaskItem {
                id: "recent-parent".to_string(),
                project_id: "list-1".to_string(),
                title: "Parent selesai 2h lalu".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: true,
                completed_at: Some("2026-11-27T12:00:00Z".to_string()),
            },
            TaskItem {
                id: "old-sub-of-recent-parent".to_string(),
                project_id: "list-1".to_string(),
                title: "Subtask selesai 10h lalu".to_string(),
                notes: None,
                due_date: None,
                parent_id: Some("recent-parent".to_string()),
                completed: true,
                completed_at: Some("2026-11-19T00:00:00Z".to_string()),
            },
            TaskItem {
                id: "expired-1".to_string(),
                project_id: "list-1".to_string(),
                title: "Expired 1".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: true,
                completed_at: Some("2026-11-18T00:00:00Z".to_string()),
            },
            TaskItem {
                id: "expired-2".to_string(),
                project_id: "list-1".to_string(),
                title: "Expired 2".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: true,
                completed_at: Some("2026-11-17T00:00:00Z".to_string()),
            },
        ];

        let mut attempted = Vec::new();
        block_on(prune_expired_completed_tasks_with(
            &mut tasks,
            now,
            7,
            |_pid, tid| {
                attempted.push(tid);
                async { Err(ApiError::Network("offline".to_string())) }
            },
        ));

        // Stops on first Network error and never targets the protected subtask.
        assert_eq!(attempted, vec!["expired-1"]);
        assert!(tasks.iter().any(|t| t.id == "recent-parent"));
        assert!(tasks.iter().any(|t| t.id == "old-sub-of-recent-parent"));
        assert!(tasks.iter().any(|t| t.id == "expired-1"));
        assert!(tasks.iter().any(|t| t.id == "expired-2"));

        // When online, expired items are pruned while the old subtask of recent-parent stays.
        let mut deleted = Vec::new();
        block_on(prune_expired_completed_tasks_with(
            &mut tasks,
            now,
            7,
            |_pid, tid| {
                deleted.push(tid);
                async { Ok(()) }
            },
        ));
        assert_eq!(deleted, vec!["expired-1", "expired-2"]);
        let remaining: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(remaining, vec!["recent-parent", "old-sub-of-recent-parent"]);
    }

    #[test]
    fn create_subtask_under_offline_parent_queues_locally_without_remote_call() {
        let dir = make_temp_dir("subtask_under_offline_parent");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-parent-1".to_string(),
            "list-1".to_string(),
            "Parent offline".to_string(),
            Some("2026-11-29".to_string()),
            None,
            None,
        );
        cache.tasks.push(TaskItem {
            id: "offline-parent-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Parent offline".to_string(),
            notes: None,
            due_date: Some("2026-11-29".to_string()),
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut remote_called = false;
        let res = block_on(create_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "Subtask cepat".to_string(),
            None,
            None,
            Some("offline-parent-1".to_string()),
            |_, _, _, _, _| {
                remote_called = true;
                async { Err(ApiError::Other("should not be called".to_string())) }
            },
        ))
        .expect("queue subtask under offline parent");

        assert!(!remote_called);
        assert!(res.queued_offline);
        assert_eq!(res.cache.offline_queue.len(), 2);
        assert_eq!(res.cache.tasks.len(), 2);
        assert!(matches!(
            &res.cache.offline_queue[1],
            OfflineOp::CreateTask {
                title,
                parent_id: Some(pid),
                ..
            } if title == "Subtask cepat" && pid == "offline-parent-1"
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_task_payload_serializes_only_provided_fields_and_never_status() {
        let title_only = build_update_task_payload(Some("Judul baru"), None, None);
        let val: serde_json::Value =
            serde_json::to_value(&title_only).expect("serialize title-only patch");
        assert_eq!(val, serde_json::json!({ "title": "Judul baru" }));
        assert!(val.get("status").is_none());

        let clear_notes_and_due = build_update_task_payload(None, Some(""), Some(None));
        let val: serde_json::Value =
            serde_json::to_value(&clear_notes_and_due).expect("serialize clear patch");
        assert_eq!(val, serde_json::json!({ "notes": "", "due": null }));
        assert!(val.get("status").is_none());

        let snooze = build_update_task_payload(None, None, Some(Some("2026-12-07")));
        let val: serde_json::Value =
            serde_json::to_value(&snooze).expect("serialize snooze patch");
        assert_eq!(val, serde_json::json!({ "due": "2026-12-07T00:00:00.000Z" }));
        assert!(val.get("status").is_none());
    }

    #[test]
    fn flush_offline_queue_remaps_create_to_update_and_skips_update_404() {
        let dir = make_temp_dir("flush_update_remap_404");
        let cache = AppCache {
            tasks: vec![
                TaskItem {
                    id: "offline-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Draft".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "remote-gone".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Hilang".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
            ],
            offline_queue: vec![
                OfflineOp::CreateTask {
                    temp_id: "offline-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Draft".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::UpdateTask {
                    project_id: "list-1".to_string(),
                    task_id: "offline-1".to_string(),
                    title: Some("Draft final".to_string()),
                    notes: Some("Catatan baru".to_string()),
                    due: None,
                },
                OfflineOp::UpdateTask {
                    project_id: "list-1".to_string(),
                    task_id: "remote-gone".to_string(),
                    title: Some("Tidak ada".to_string()),
                    notes: None,
                    due: None,
                },
            ],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut executed: Vec<OfflineOp> = Vec::new();
        block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op.clone());
            async move {
                match op {
                    OfflineOp::CreateTask {
                        project_id, title, ..
                    } => Ok(Some(TaskItem {
                        id: "remote-1".to_string(),
                        project_id,
                        title,
                        notes: None,
                        due_date: None,
                        parent_id: None,
                        completed: false,
                        completed_at: None,
                    })),
                    OfflineOp::UpdateTask { task_id, .. } if task_id == "remote-gone" => {
                        Err(ApiError::NotFound("Not Found".to_string()))
                    }
                    OfflineOp::UpdateTask { .. } => Ok(None),
                    _ => Ok(None),
                }
            }
        }))
        .expect("flush should succeed and skip 404");

        assert_eq!(executed.len(), 3);
        assert!(matches!(
            &executed[1],
            OfflineOp::UpdateTask { task_id, title: Some(t), .. }
                if task_id == "remote-1" && t == "Draft final"
        ));

        let final_cache = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(final_cache.offline_queue.is_empty());
        assert!(!final_cache.tasks.iter().any(|t| t.id == "remote-gone"));
        assert!(final_cache.tasks.iter().any(|t| t.id == "remote-1"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_task_online_404_removes_locally_and_returns_not_found() {
        let dir = make_temp_dir("update_online_404");
        let cache = AppCache {
            tasks: vec![TaskItem {
                id: "remote-404".to_string(),
                project_id: "list-1".to_string(),
                title: "Sudah dihapus di HP".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let err = block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-404".to_string(),
            UpdateTaskPatch {
                title: Some("Edit terlambat".to_string()),
                notes: None,
                due: None,
            },
            |_, _, _, _, _| async { Err(ApiError::NotFound("Task not found".to_string())) },
        ))
        .expect_err("expected NOT_FOUND error");

        assert!(err.starts_with("NOT_FOUND:"));
        let reloaded = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(reloaded.tasks.is_empty());
        assert!(reloaded.offline_queue.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_task_offline_temp_id_and_network_error_queue_locally() {
        let dir = make_temp_dir("update_offline_queue");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-1".to_string(),
            "list-1".to_string(),
            "Draft offline".to_string(),
            None,
            None,
            None,
        );
        cache.tasks.push(TaskItem {
            id: "offline-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Draft offline".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        cache.tasks.push(TaskItem {
            id: "remote-1".to_string(),
            project_id: "list-1".to_string(),
            title: "Remote task".to_string(),
            notes: Some("Catatan".to_string()),
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut remote_called = false;
        let res_temp = block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-1".to_string(),
            UpdateTaskPatch {
                title: Some("Draft offline edit".to_string()),
                notes: None,
                due: Some(Some("2026-12-01".to_string())),
            },
            |_, _, _, _, _| {
                remote_called = true;
                async { Err(ApiError::Other("should not call remote".to_string())) }
            },
        ))
        .expect("offline temp update");

        assert!(!remote_called);
        assert!(res_temp.queued_offline);
        let t_off = res_temp.cache.tasks.iter().find(|t| t.id == "offline-1").unwrap();
        assert_eq!(t_off.title, "Draft offline edit");
        assert_eq!(t_off.due_date.as_deref(), Some("2026-12-01"));

        let res_net = block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-1".to_string(),
            UpdateTaskPatch {
                title: None,
                notes: Some(String::new()),
                due: None,
            },
            |_, _, _, _, _| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect("network fallback update");

        assert!(res_net.queued_offline);
        let t_rem = res_net.cache.tasks.iter().find(|t| t.id == "remote-1").unwrap();
        assert_eq!(t_rem.notes, None);
        assert_eq!(res_net.cache.offline_queue.len(), 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classify_http_error_separates_permanent_rejections_from_transient_and_auth() {
        for status in [
            StatusCode::BAD_REQUEST,
            StatusCode::FORBIDDEN,
            StatusCode::PAYLOAD_TOO_LARGE,
            StatusCode::UNPROCESSABLE_ENTITY,
        ] {
            let err = classify_http_error(status, r#"{"error":{"message":"Bad payload"}}"#);
            assert!(
                matches!(err, ApiError::Rejected(ref m) if m == "Bad payload"),
                "expected Rejected for {status}, got {err:?}"
            );
            assert!(err.to_string().starts_with("REJECTED: "));
        }

        assert!(matches!(
            classify_http_error(StatusCode::UNAUTHORIZED, "{}"),
            ApiError::AuthExpired(_)
        ));
        assert!(matches!(
            classify_http_error(StatusCode::NOT_FOUND, "{}"),
            ApiError::NotFound(_)
        ));
        assert!(matches!(
            classify_http_error(StatusCode::TOO_MANY_REQUESTS, "{}"),
            ApiError::Api { status: 429, .. }
        ));
        assert!(matches!(
            classify_http_error(StatusCode::INTERNAL_SERVER_ERROR, "{}"),
            ApiError::Api { status: 500, .. }
        ));
    }

    #[test]
    fn flush_offline_queue_moves_rejected_op_to_failed_ops_and_continues() {
        let dir = make_temp_dir("flush_rejected_continues");
        let mut cache = AppCache::default();
        storage::enqueue_create(
            &mut cache.offline_queue,
            "offline-bad".to_string(),
            "list-1".to_string(),
            "Terlalu panjang".to_string(),
            None,
            None,
            None,
        );
        storage::enqueue_complete(
            &mut cache.offline_queue,
            "list-1".to_string(),
            "remote-ok".to_string(),
        );
        cache.tasks.push(TaskItem {
            id: "offline-bad".to_string(),
            project_id: "list-1".to_string(),
            title: "Terlalu panjang".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let mut executed_count = 0;
        let result = block_on(flush_offline_queue_with(&dir, |op| {
            executed_count += 1;
            async move {
                match op {
                    OfflineOp::CreateTask { .. } => {
                        Err(ApiError::Rejected("Invalid value".to_string()))
                    }
                    OfflineOp::CompleteTask { .. } => Ok(None),
                    _ => unreachable!(),
                }
            }
        }));

        assert!(result.is_ok());
        assert_eq!(executed_count, 2);

        let after = storage::load_cache_from_dir(&dir).expect("reload cache");
        assert!(after.offline_queue.is_empty());
        assert_eq!(after.failed_ops.len(), 1);
        assert_eq!(after.failed_ops[0].reason, "Invalid value");
        assert!(!after.failed_ops[0].failed_at.is_empty());
        assert!(matches!(
            &after.failed_ops[0].op,
            OfflineOp::CreateTask { temp_id, .. } if temp_id == "offline-bad"
        ));
        assert!(after.tasks.iter().any(|t| t.id == "offline-bad"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn direct_online_rejected_create_and_update_persist_in_failed_ops_and_local_cache() {
        let dir = make_temp_dir("direct_rejected");
        let seed = AppCache {
            tasks: vec![TaskItem {
                id: "remote-1".to_string(),
                project_id: "list-1".to_string(),
                title: "Asli".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let created = block_on(create_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "Quick capture ditolak".to_string(),
            None,
            None,
            None,
            |_, _, _, _, _| async { Err(ApiError::Rejected("HTTP 400 invalid".to_string())) },
        ))
        .expect("rejected create returns local write result");

        assert!(!created.queued_offline);
        assert_eq!(created.cache.failed_ops.len(), 1);
        assert_eq!(created.cache.tasks.len(), 2);
        let failed_temp_id = match &created.cache.failed_ops[0].op {
            OfflineOp::CreateTask { temp_id, .. } => temp_id.clone(),
            other => panic!("expected CreateTask, got {other:?}"),
        };
        assert!(created.cache.tasks.iter().any(|t| t.id == failed_temp_id));

        let updated = block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "remote-1".to_string(),
            UpdateTaskPatch {
                title: Some("Edit ditolak".to_string()),
                notes: None,
                due: None,
            },
            |_, _, _, _, _| async { Err(ApiError::Rejected("HTTP 413 too large".to_string())) },
        ))
        .expect("rejected update returns local write result");

        assert!(!updated.queued_offline);
        assert_eq!(updated.cache.failed_ops.len(), 2);
        let edited = updated.cache.tasks.iter().find(|t| t.id == "remote-1").unwrap();
        assert_eq!(edited.title, "Edit ditolak");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retry_failed_ops_requeues_and_flushes_preserving_order() {
        let dir = make_temp_dir("retry_failed");
        let seed = AppCache {
            tasks: vec![TaskItem {
                id: "offline-retry-1".to_string(),
                project_id: "list-1".to_string(),
                title: "Coba lagi".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            failed_ops: vec![FailedOp {
                op: OfflineOp::CreateTask {
                    temp_id: "offline-retry-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Coba lagi".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                reason: "Temporary 422".to_string(),
                failed_at: "2026-11-30T03:00:00Z".to_string(),
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let after = block_on(retry_failed_ops_in_dir_with(&dir, |op| async move {
            match op {
                OfflineOp::CreateTask {
                    project_id, title, ..
                } => Ok(Some(TaskItem {
                    id: "real-99".to_string(),
                    project_id,
                    title,
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                })),
                _ => Ok(None),
            }
        }))
        .expect("retry succeeds");

        assert!(after.failed_ops.is_empty());
        assert!(after.offline_queue.is_empty());
        assert_eq!(after.tasks.len(), 1);
        assert_eq!(after.tasks[0].id, "real-99");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mutating_failed_create_task_stays_local_without_calling_google_api() {
        let dir = make_temp_dir("failed_create_mutations");
        let seed = AppCache {
            tasks: vec![TaskItem {
                id: "offline-fail-1".to_string(),
                project_id: "list-1".to_string(),
                title: "Judul awal".to_string(),
                notes: Some("Catatan awal".to_string()),
                due_date: Some("2026-11-30".to_string()),
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            failed_ops: vec![FailedOp {
                op: OfflineOp::CreateTask {
                    temp_id: "offline-fail-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Judul awal".to_string(),
                    due_date: Some("2026-11-30".to_string()),
                    notes: Some("Catatan awal".to_string()),
                    parent_id: None,
                },
                reason: "HTTP 400 invalid".to_string(),
                failed_at: "2026-11-30T03:00:00Z".to_string(),
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        // 1. Edit patches FailedOp::CreateTask in place without calling remote.
        let edited = block_on(update_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-fail-1".to_string(),
            UpdateTaskPatch {
                title: Some("Judul revisi".to_string()),
                notes: Some("Catatan revisi".to_string()),
                due: Some(Some("2026-12-01".to_string())),
            },
            |_, _, _, _, _| async { panic!("update_remote must not be called for failed CreateTask") },
        ))
        .expect("local edit succeeds");

        assert!(!edited.queued_offline);
        assert!(edited.cache.offline_queue.is_empty());
        assert_eq!(edited.cache.failed_ops.len(), 1);
        assert_eq!(
            edited.cache.failed_ops[0].op,
            OfflineOp::CreateTask {
                temp_id: "offline-fail-1".to_string(),
                project_id: "list-1".to_string(),
                title: "Judul revisi".to_string(),
                due_date: Some("2026-12-01".to_string()),
                notes: Some("Catatan revisi".to_string()),
                parent_id: None,
            }
        );
        let local_task = edited
            .cache
            .tasks
            .iter()
            .find(|t| t.id == "offline-fail-1")
            .unwrap();
        assert_eq!(local_task.title, "Judul revisi");
        assert_eq!(local_task.notes.as_deref(), Some("Catatan revisi"));
        assert_eq!(local_task.due_date.as_deref(), Some("2026-12-01"));

        // 2. Adding a subtask under the failed parent queues locally without calling remote.
        let sub_res = block_on(create_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "Subtask lokal".to_string(),
            None,
            None,
            Some("offline-fail-1".to_string()),
            |_, _, _, _, _| async { panic!("create_remote must not be called for failed parent") },
        ))
        .expect("local subtask succeeds");

        assert!(sub_res.queued_offline);
        assert_eq!(sub_res.cache.offline_queue.len(), 1);
        assert_eq!(sub_res.cache.tasks.len(), 2);
        assert!(matches!(
            &sub_res.cache.offline_queue[0],
            OfflineOp::CreateTask { parent_id: Some(pid), title, .. }
                if pid == "offline-fail-1" && title == "Subtask lokal"
        ));

        // 3. Completing cancels the failed CreateTask, drops queued child creates, and removes local tasks.
        let completed = block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-fail-1".to_string(),
            |_, _| async { panic!("complete_remote must not be called for failed CreateTask") },
        ))
        .expect("local complete cancels failed create");

        assert!(!completed.queued_offline);
        assert!(completed.cache.failed_ops.is_empty());
        assert!(completed.cache.offline_queue.is_empty());
        assert!(completed.cache.tasks.is_empty());

        // 4. Deleting a failed CreateTask also cancels it locally without calling remote.
        storage::save_cache_to_dir(&dir, &seed).expect("re-seed");
        let deleted = block_on(delete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-fail-1".to_string(),
            |_, _| async { panic!("delete_remote must not be called for failed CreateTask") },
        ))
        .expect("local delete cancels failed create");

        assert!(!deleted.queued_offline);
        assert!(deleted.cache.failed_ops.is_empty());
        assert!(deleted.cache.offline_queue.is_empty());
        assert!(deleted.cache.tasks.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_project_handles_success_not_found_rejected_and_network_error() {
        assert_eq!(
            task_list_url("list-1").expect("task list url").as_str(),
            "https://tasks.googleapis.com/tasks/v1/users/@me/lists/list-1"
        );

        let dir = make_temp_dir("delete_project");
        let mut colors = HashMap::new();
        colors.insert("list-1".to_string(), "coral".to_string());
        let seed = AppCache {
            projects: vec![
                Project {
                    id: "list-1".to_string(),
                    title: "Proyek Lama".to_string(),
                },
                Project {
                    id: "list-2".to_string(),
                    title: "Proyek Utama".to_string(),
                },
            ],
            tasks: vec![
                TaskItem {
                    id: "t-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Task 1".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "t-2".to_string(),
                    project_id: "list-2".to_string(),
                    title: "Task 2".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
            ],
            project_colors: colors,
            last_used_project_id: Some("list-1".to_string()),
            ..AppCache::default()
        };

        // 1. Success removes project, its tasks, color, and updates last_used_project_id.
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");
        let ok_cache = block_on(delete_project_in_dir_with(
            &dir,
            "list-1".to_string(),
            |_| async { Ok(()) },
        ))
        .expect("delete project succeeds");
        assert_eq!(ok_cache.projects.len(), 1);
        assert_eq!(ok_cache.projects[0].id, "list-2");
        assert_eq!(ok_cache.tasks.len(), 1);
        assert_eq!(ok_cache.tasks[0].id, "t-2");
        assert!(!ok_cache.project_colors.contains_key("list-1"));
        assert_eq!(ok_cache.last_used_project_id.as_deref(), Some("list-2"));

        // 2. 404 NotFound cleans up local cache cleanly.
        storage::save_cache_to_dir(&dir, &seed).expect("re-seed for 404");
        let not_found_cache = block_on(delete_project_in_dir_with(
            &dir,
            "list-1".to_string(),
            |_| async { Err(ApiError::NotFound("gone".to_string())) },
        ))
        .expect("404 cleans up cache");
        assert_eq!(not_found_cache.projects.len(), 1);
        assert_eq!(not_found_cache.projects[0].id, "list-2");

        // 3. Rejected returns clear Indonesian error and leaves cache untouched.
        storage::save_cache_to_dir(&dir, &seed).expect("re-seed for rejected");
        let rejected_err = block_on(delete_project_in_dir_with(
            &dir,
            "list-1".to_string(),
            |_| async { Err(ApiError::Rejected("Cannot delete default list".to_string())) },
        ))
        .expect_err("rejected must error");
        assert_eq!(
            rejected_err,
            "Daftar utama Google tidak dapat dihapus atau permintaan ditolak."
        );
        let untouched_after_reject = storage::load_cache_from_dir(&dir).expect("load cache");
        assert_eq!(untouched_after_reject, seed);

        // 4. Network error returns NETWORK_ERROR and leaves cache untouched (online-only).
        let net_err = block_on(delete_project_in_dir_with(
            &dir,
            "list-1".to_string(),
            |_| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect_err("network error must error");
        assert!(net_err.starts_with("NETWORK_ERROR:"));
        let untouched_after_net = storage::load_cache_from_dir(&dir).expect("load cache");
        assert_eq!(untouched_after_net, seed);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_project_validates_appends_and_preserves_cache_on_error() {
        let dir = make_temp_dir("create_project");
        let seed = AppCache {
            projects: vec![
                Project {
                    id: "list-1".to_string(),
                    title: "Kerja".to_string(),
                },
                Project {
                    id: "list-2".to_string(),
                    title: "Pribadi".to_string(),
                },
            ],
            auth_expired: true,
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        // 1. Empty / whitespace rejected without calling remote.
        let empty_err = block_on(create_project_in_dir_with(
            &dir,
            "   \t\n ",
            |_| async { panic!("remote must not be called for empty title") },
        ))
        .expect_err("empty title must fail");
        assert_eq!(empty_err, "Nama kategori tidak boleh kosong.");

        // 2. >100 chars (including multibyte emoji) rejected without calling remote.
        let too_long_emoji = "🔥".repeat(MAX_PROJECT_TITLE_CHARS + 1);
        let long_err = block_on(create_project_in_dir_with(
            &dir,
            &too_long_emoji,
            |_| async { panic!("remote must not be called when exceeding 100 chars") },
        ))
        .expect_err("101 chars must fail");
        assert!(long_err.contains("100"));

        // 3. Network error leaves cache unchanged and creates no OfflineOp.
        let net_err = block_on(create_project_in_dir_with(
            &dir,
            "Proyek Baru",
            |_| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect_err("network error must fail");
        assert!(net_err.starts_with("NETWORK_ERROR:"));
        let after_net = storage::load_cache_from_dir(&dir).expect("load cache");
        assert_eq!(after_net, seed);
        assert!(after_net.offline_queue.is_empty());

        // 4. Success trims input, accepts 100 multibyte chars, appends at end, and clears auth_expired.
        let exact_100_emoji = "🔥".repeat(MAX_PROJECT_TITLE_CHARS);
        let padded_title = format!("  {exact_100_emoji}  ");
        let ok_cache = block_on(create_project_in_dir_with(
            &dir,
            &padded_title,
            |sent_title| async move {
                assert_eq!(sent_title.chars().count(), MAX_PROJECT_TITLE_CHARS);
                Ok(Project {
                    id: "list-3".to_string(),
                    title: sent_title,
                })
            },
        ))
        .expect("100 chars must succeed");
        assert_eq!(ok_cache.projects.len(), 3);
        assert_eq!(ok_cache.projects[0].id, "list-1");
        assert_eq!(ok_cache.projects[1].id, "list-2");
        assert_eq!(ok_cache.projects[2].id, "list-3");
        assert!(!ok_cache.auth_expired);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn make_api_test_task(id: &str, project_id: &str, parent_id: Option<&str>) -> TaskItem {
        TaskItem {
            id: id.to_string(),
            project_id: project_id.to_string(),
            title: format!("Task {id}"),
            notes: None,
            due_date: None,
            parent_id: parent_id.map(str::to_string),
            completed: false,
            completed_at: None,
        }
    }

    #[test]
    fn move_task_url_builds_expected_path_and_query_params() {
        assert_eq!(
            move_task_url("list-1", "t-1", None, None).unwrap().as_str(),
            "https://tasks.googleapis.com/tasks/v1/lists/list-1/tasks/t-1/move"
        );
        assert_eq!(
            move_task_url("list-1", "t-1", Some("list-1"), Some("t-0"))
                .unwrap()
                .as_str(),
            "https://tasks.googleapis.com/tasks/v1/lists/list-1/tasks/t-1/move?previous=t-0"
        );
        assert_eq!(
            move_task_url("list-1", "t-1", Some("list-2"), Some("t-prev"))
                .unwrap()
                .as_str(),
            "https://tasks.googleapis.com/tasks/v1/lists/list-1/tasks/t-1/move?destinationTasklist=list-2&previous=t-prev"
        );
        assert_eq!(
            move_task_url("list-1", "t-1", Some("list-2"), None)
                .unwrap()
                .as_str(),
            "https://tasks.googleapis.com/tasks/v1/lists/list-1/tasks/t-1/move?destinationTasklist=list-2"
        );
    }

    #[test]
    fn move_task_in_dir_with_handles_online_offline_failed_404_and_rejected() {
        let dir = make_temp_dir("move_task_in_dir");
        let seed = AppCache {
            tasks: vec![
                make_api_test_task("r1", "list-1", None),
                make_api_test_task("r1-sub", "list-1", Some("r1")),
                make_api_test_task("r2", "list-1", None),
                make_api_test_task("r3", "list-2", None),
                make_api_test_task("offline-1", "list-1", None),
                make_api_test_task("offline-fail", "list-1", None),
            ],
            offline_queue: vec![OfflineOp::CreateTask {
                temp_id: "offline-1".to_string(),
                project_id: "list-1".to_string(),
                title: "Task offline-1".to_string(),
                due_date: None,
                notes: None,
                parent_id: None,
            }],
            failed_ops: vec![FailedOp {
                op: OfflineOp::CreateTask {
                    temp_id: "offline-fail".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Task offline-fail".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                reason: "400".to_string(),
                failed_at: "2026-12-01T00:00:00Z".to_string(),
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        // 1. Online cross-list move moves task + subtask to list-2 after r3.
        let mut captured = None;
        let online_res = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "r1".to_string(),
            Some("list-2".to_string()),
            Some("r3".to_string()),
            |pid, tid, dest, prev| {
                captured = Some((pid, tid.clone(), dest.clone(), prev));
                async move { Ok(make_api_test_task(&tid, dest.as_deref().unwrap_or("list-1"), None)) }
            },
        ))
        .expect("online cross-list move");
        assert!(!online_res.queued_offline);
        assert_eq!(
            captured,
            Some((
                "list-1".to_string(),
                "r1".to_string(),
                Some("list-2".to_string()),
                Some("r3".to_string()),
            ))
        );
        let r1_moved = online_res.cache.tasks.iter().find(|t| t.id == "r1").unwrap();
        let r1_sub_moved = online_res.cache.tasks.iter().find(|t| t.id == "r1-sub").unwrap();
        assert_eq!(r1_moved.project_id, "list-2");
        assert_eq!(r1_sub_moved.project_id, "list-2");

        // 2. Moving pending offline-1 stays local without remote call.
        let offline_move = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-1".to_string(),
            Some("list-2".to_string()),
            None,
            |_, _, _, _| async { panic!("must not call remote for pending offline task") },
        ))
        .expect("offline task move queued locally");
        assert!(offline_move.queued_offline);
        assert_eq!(offline_move.cache.offline_queue.len(), 2);
        assert_eq!(
            offline_move
                .cache
                .tasks
                .iter()
                .find(|t| t.id == "offline-1")
                .unwrap()
                .project_id,
            "list-2"
        );

        // 3. Moving failed offline-fail patches FailedOp::CreateTask.project_id locally without remote call.
        let failed_move = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "offline-fail".to_string(),
            Some("list-2".to_string()),
            None,
            |_, _, _, _| async { panic!("must not call remote for failed CreateTask") },
        ))
        .expect("failed create move stays local");
        assert!(!failed_move.queued_offline);
        assert!(matches!(
            &failed_move.cache.failed_ops[0].op,
            OfflineOp::CreateTask { temp_id, project_id, .. }
                if temp_id == "offline-fail" && project_id == "list-2"
        ));

        // 4. Remote task placed after pending offline-1 also queues locally instead of sending temp ID to Google.
        let prev_offline_res = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "r2".to_string(),
            Some("list-2".to_string()),
            Some("offline-1".to_string()),
            |_, _, _, _| async { panic!("must not send offline-* previous_task_id to Google") },
        ))
        .expect("move after offline task queues locally");
        assert!(prev_offline_res.queued_offline);
        assert_eq!(prev_offline_res.cache.offline_queue.len(), 3);

        // 5. Network error queues MoveTask and applies locally.
        let net_res = block_on(move_task_in_dir_with(
            &dir,
            "list-2".to_string(),
            "r3".to_string(),
            Some("list-1".to_string()),
            None,
            |_, _, _, _| async { Err(ApiError::Network("timeout".to_string())) },
        ))
        .expect("network fallback move");
        assert!(net_res.queued_offline);
        assert_eq!(
            net_res.cache.tasks.iter().find(|t| t.id == "r3").unwrap().project_id,
            "list-1"
        );

        // 6. Rejected move moves to failed_ops and keeps local move.
        let rej_res = block_on(move_task_in_dir_with(
            &dir,
            "list-2".to_string(),
            "r1".to_string(),
            Some("list-1".to_string()),
            None,
            |_, _, _, _| async { Err(ApiError::Rejected("Cannot move recurring task".to_string())) },
        ))
        .expect("rejected move records failed_op");
        assert!(!rej_res.queued_offline);
        assert!(rej_res.cache.failed_ops.iter().any(|f| matches!(
            &f.op,
            OfflineOp::MoveTask { task_id, destination_project_id, .. }
                if task_id == "r1" && destination_project_id.as_deref() == Some("list-1")
        )));

        // 7. 404 removes task locally and returns NOT_FOUND.
        let not_found_err = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "r1".to_string(),
            None,
            None,
            |_, _, _, _| async { Err(ApiError::NotFound("Task not found".to_string())) },
        ))
        .expect_err("expected NOT_FOUND");
        assert!(not_found_err.starts_with("NOT_FOUND:"));
        let reloaded = storage::load_cache_from_dir(&dir).expect("reload");
        assert!(!reloaded.tasks.iter().any(|t| t.id == "r1"));
        assert!(!reloaded.tasks.iter().any(|t| t.id == "r1-sub"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_handles_move_task_remapping_cross_list_404_and_rejected() {
        // Case A: CreateTask (offline-prev, offline-1) -> MoveTask (remaps both + cross-list) -> UpdateTask
        let dir_ok = make_temp_dir("flush_move_ok");
        let seed_ok = AppCache {
            tasks: vec![
                make_api_test_task("offline-prev", "list-2", None),
                make_api_test_task("offline-1", "list-2", None),
            ],
            offline_queue: vec![
                OfflineOp::CreateTask {
                    temp_id: "offline-prev".to_string(),
                    project_id: "list-2".to_string(),
                    title: "Prev".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::CreateTask {
                    temp_id: "offline-1".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Moved".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::MoveTask {
                    id: "m1".to_string(),
                    project_id: "list-1".to_string(),
                    task_id: "offline-1".to_string(),
                    destination_project_id: Some("list-2".to_string()),
                    previous_task_id: Some("offline-prev".to_string()),
                },
                // Even if an op still held the pre-move list-1 project_id, flushing MoveTask updates it to list-2.
                OfflineOp::UpdateTask {
                    project_id: "list-1".to_string(),
                    task_id: "offline-1".to_string(),
                    title: Some("Moved & Updated".to_string()),
                    notes: None,
                    due: None,
                },
            ],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir_ok, &seed_ok).expect("save seed_ok");

        let mut executed_ok: Vec<OfflineOp> = Vec::new();
        block_on(flush_offline_queue_with(&dir_ok, |op| {
            executed_ok.push(op.clone());
            async move {
                match op {
                    OfflineOp::CreateTask {
                        temp_id,
                        project_id,
                        title,
                        ..
                    } => {
                        let real_id = if temp_id == "offline-prev" {
                            "real-prev".to_string()
                        } else {
                            "real-1".to_string()
                        };
                        Ok(Some(TaskItem {
                            id: real_id,
                            project_id,
                            title,
                            notes: None,
                            due_date: None,
                            parent_id: None,
                            completed: false,
                            completed_at: None,
                        }))
                    }
                    OfflineOp::MoveTask {
                        task_id,
                        destination_project_id,
                        project_id,
                        ..
                    } => Ok(Some(make_api_test_task(
                        &task_id,
                        destination_project_id.as_deref().unwrap_or(&project_id),
                        None,
                    ))),
                    OfflineOp::UpdateTask { .. } => Ok(None),
                    other => panic!("unexpected op {other:?}"),
                }
            }
        }))
        .expect("flush ok");

        assert_eq!(executed_ok.len(), 4);
        assert_eq!(
            executed_ok[2],
            OfflineOp::MoveTask {
                id: "m1".to_string(),
                project_id: "list-1".to_string(),
                task_id: "real-1".to_string(),
                destination_project_id: Some("list-2".to_string()),
                previous_task_id: Some("real-prev".to_string()),
            }
        );
        assert_eq!(
            executed_ok[3],
            OfflineOp::UpdateTask {
                project_id: "list-2".to_string(),
                task_id: "real-1".to_string(),
                title: Some("Moved & Updated".to_string()),
                notes: None,
                due: None,
            }
        );
        let after_ok = storage::load_cache_from_dir(&dir_ok).expect("reload ok");
        assert!(after_ok.offline_queue.is_empty());
        assert_eq!(
            after_ok.tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["real-prev", "real-1"]
        );
        let _ = std::fs::remove_dir_all(&dir_ok);

        // Case B: 404 on MoveTask removes missing task and clears previous_task_id,
        // and Rejected cross-list MoveTask moves to failed_ops while reverting follow-up UpdateTask project_id to list-1.
        let dir_err = make_temp_dir("flush_move_404_rejected");
        let seed_err = AppCache {
            tasks: vec![
                make_api_test_task("gone-404", "list-1", None),
                make_api_test_task("rec-1", "list-2", None),
            ],
            offline_queue: vec![
                OfflineOp::MoveTask {
                    id: "m-404".to_string(),
                    project_id: "list-1".to_string(),
                    task_id: "gone-404".to_string(),
                    destination_project_id: None,
                    previous_task_id: None,
                },
                OfflineOp::MoveTask {
                    id: "m-rej".to_string(),
                    project_id: "list-1".to_string(),
                    task_id: "rec-1".to_string(),
                    destination_project_id: Some("list-2".to_string()),
                    previous_task_id: Some("gone-404".to_string()),
                },
                OfflineOp::UpdateTask {
                    project_id: "list-2".to_string(),
                    task_id: "rec-1".to_string(),
                    title: Some("Updated after rejected move".to_string()),
                    notes: None,
                    due: None,
                },
            ],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir_err, &seed_err).expect("save seed_err");

        let mut executed_err: Vec<OfflineOp> = Vec::new();
        block_on(flush_offline_queue_with(&dir_err, |op| {
            executed_err.push(op.clone());
            async move {
                match op {
                    OfflineOp::MoveTask { task_id, .. } if task_id == "gone-404" => {
                        Err(ApiError::NotFound("Not Found".to_string()))
                    }
                    OfflineOp::MoveTask { task_id, .. } if task_id == "rec-1" => {
                        Err(ApiError::Rejected("Recurring task cannot move".to_string()))
                    }
                    OfflineOp::UpdateTask { .. } => Ok(None),
                    other => panic!("unexpected op {other:?}"),
                }
            }
        }))
        .expect("flush err should continue");

        assert_eq!(executed_err.len(), 3);
        // Second MoveTask had its previous_task_id cleared when gone-404 returned 404.
        assert_eq!(
            executed_err[1],
            OfflineOp::MoveTask {
                id: "m-rej".to_string(),
                project_id: "list-1".to_string(),
                task_id: "rec-1".to_string(),
                destination_project_id: Some("list-2".to_string()),
                previous_task_id: None,
            }
        );
        // UpdateTask reverted back to list-1 so it succeeds against Google even though m-rej was rejected.
        assert_eq!(
            executed_err[2],
            OfflineOp::UpdateTask {
                project_id: "list-1".to_string(),
                task_id: "rec-1".to_string(),
                title: Some("Updated after rejected move".to_string()),
                notes: None,
                due: None,
            }
        );

        let after_err = storage::load_cache_from_dir(&dir_err).expect("reload err");
        assert!(after_err.offline_queue.is_empty());
        assert_eq!(after_err.failed_ops.len(), 1);
        assert!(!after_err.tasks.iter().any(|t| t.id == "gone-404"));
        let _ = std::fs::remove_dir_all(&dir_err);
    }

    #[test]
    fn move_task_cross_list_new_id_remaps_subtasks_stars_and_queued_ops() {
        let dir = make_temp_dir("move_new_id_remap");
        let seed = AppCache {
            tasks: vec![
                make_api_test_task("r1", "list-1", None),
                make_api_test_task("r1-sub", "list-1", Some("r1")),
                make_api_test_task("r2", "list-2", None),
            ],
            starred_task_ids: vec!["r1".to_string(), "r2".to_string()],
            offline_queue: vec![
                OfflineOp::UpdateTask {
                    project_id: "list-1".to_string(),
                    task_id: "r1".to_string(),
                    title: Some("Edited title".to_string()),
                    notes: None,
                    due: None,
                },
                OfflineOp::MoveTask {
                    id: "m-follow".to_string(),
                    project_id: "list-2".to_string(),
                    task_id: "r2".to_string(),
                    destination_project_id: None,
                    previous_task_id: Some("r1".to_string()),
                },
            ],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let res = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "r1".to_string(),
            Some("list-2".to_string()),
            None,
            |_, _, dest, _| async move {
                Ok(make_api_test_task(
                    "real-moved-1",
                    dest.as_deref().unwrap_or("list-2"),
                    None,
                ))
            },
        ))
        .expect("cross-list move with new ID");

        assert!(!res.queued_offline);
        assert!(!res.cache.tasks.iter().any(|t| t.id == "r1"));
        let moved = res
            .cache
            .tasks
            .iter()
            .find(|t| t.id == "real-moved-1")
            .expect("new task id present");
        assert_eq!(moved.project_id, "list-2");
        let sub = res
            .cache
            .tasks
            .iter()
            .find(|t| t.id == "r1-sub")
            .expect("subtask present");
        assert_eq!(sub.parent_id.as_deref(), Some("real-moved-1"));
        assert_eq!(sub.project_id, "list-2");
        assert_eq!(
            res.cache.starred_task_ids,
            vec!["real-moved-1".to_string(), "r2".to_string()]
        );
        assert_eq!(
            res.cache.offline_queue[0],
            OfflineOp::UpdateTask {
                project_id: "list-2".to_string(),
                task_id: "real-moved-1".to_string(),
                title: Some("Edited title".to_string()),
                notes: None,
                due: None,
            }
        );
        assert_eq!(
            res.cache.offline_queue[1],
            OfflineOp::MoveTask {
                id: "m-follow".to_string(),
                project_id: "list-2".to_string(),
                task_id: "r2".to_string(),
                destination_project_id: None,
                previous_task_id: Some("real-moved-1".to_string()),
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_task_queues_fifo_when_task_or_previous_has_pending_move() {
        let dir = make_temp_dir("move_pending_fifo");
        let seed = AppCache {
            tasks: vec![
                make_api_test_task("r1", "list-2", None),
                make_api_test_task("r2", "list-2", None),
            ],
            offline_queue: vec![OfflineOp::MoveTask {
                id: "m-1".to_string(),
                project_id: "list-1".to_string(),
                task_id: "r1".to_string(),
                destination_project_id: Some("list-2".to_string()),
                previous_task_id: None,
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        // Follow-up move/Undo for r1 stays queued FIFO behind pending MoveTask.
        let undo_res = block_on(move_task_in_dir_with(
            &dir,
            "list-2".to_string(),
            "r1".to_string(),
            Some("list-1".to_string()),
            None,
            |_, _, _, _| async { panic!("must queue behind pending MoveTask for task_id") },
        ))
        .expect("follow-up move queued");
        assert!(undo_res.queued_offline);
        assert_eq!(undo_res.cache.offline_queue.len(), 2);
        assert_eq!(
            undo_res
                .cache
                .tasks
                .iter()
                .find(|t| t.id == "r1")
                .unwrap()
                .project_id,
            "list-1"
        );

        // Moving r2 after r1 also stays queued FIFO behind pending MoveTask for previous_task_id.
        let prev_res = block_on(move_task_in_dir_with(
            &dir,
            "list-2".to_string(),
            "r2".to_string(),
            Some("list-1".to_string()),
            Some("r1".to_string()),
            |_, _, _, _| async { panic!("must queue behind pending MoveTask for previous_task_id") },
        ))
        .expect("follow-up move after pending-move task queued");
        assert!(prev_res.queued_offline);
        assert_eq!(prev_res.cache.offline_queue.len(), 3);
        assert!(matches!(
            &prev_res.cache.offline_queue[2],
            OfflineOp::MoveTask {
                task_id,
                destination_project_id,
                previous_task_id,
                ..
            } if task_id == "r2"
                && destination_project_id.as_deref() == Some("list-1")
                && previous_task_id.as_deref() == Some("r1")
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_offline_queue_rejected_create_clears_follow_up_move_previous_id() {
        let dir = make_temp_dir("flush_rejected_create_prev");
        let seed = AppCache {
            tasks: vec![
                make_api_test_task("offline-bad", "list-1", None),
                make_api_test_task("r2", "list-1", None),
            ],
            offline_queue: vec![
                OfflineOp::CreateTask {
                    temp_id: "offline-bad".to_string(),
                    project_id: "list-1".to_string(),
                    title: "Rejected create".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::MoveTask {
                    id: "m-after".to_string(),
                    project_id: "list-1".to_string(),
                    task_id: "r2".to_string(),
                    destination_project_id: None,
                    previous_task_id: Some("offline-bad".to_string()),
                },
            ],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        let mut executed = Vec::new();
        block_on(flush_offline_queue_with(&dir, |op| {
            executed.push(op.clone());
            async move {
                match op {
                    OfflineOp::CreateTask { .. } => {
                        Err(ApiError::Rejected("Invalid task".to_string()))
                    }
                    OfflineOp::MoveTask {
                        task_id,
                        project_id,
                        ..
                    } => Ok(Some(make_api_test_task(&task_id, &project_id, None))),
                    other => panic!("unexpected op {other:?}"),
                }
            }
        }))
        .expect("flush should continue past rejected create");

        assert_eq!(executed.len(), 2);
        assert_eq!(
            executed[1],
            OfflineOp::MoveTask {
                id: "m-after".to_string(),
                project_id: "list-1".to_string(),
                task_id: "r2".to_string(),
                destination_project_id: None,
                previous_task_id: None,
            }
        );
        let reloaded = storage::load_cache_from_dir(&dir).expect("reload");
        assert!(reloaded.offline_queue.is_empty());
        assert_eq!(reloaded.failed_ops.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_task_carries_over_card_layout_and_remaps_all_tab_state() {
        let dir = make_temp_dir("move_bento_carry_over");
        let seed = AppCache {
            projects: vec![
                Project {
                    id: "list-1".to_string(),
                    title: "List 1".to_string(),
                },
                Project {
                    id: "list-2".to_string(),
                    title: "List 2".to_string(),
                },
            ],
            tasks: vec![
                make_api_test_task("r1", "list-1", None),
                make_api_test_task("r2", "list-1", None),
            ],
            card_layouts: HashMap::from([
                (
                    "all".to_string(),
                    HashMap::from([
                        (
                            "r1".to_string(),
                            crate::models::CardLayout {
                                col_span: 2,
                                row_span: 2,
                            },
                        ),
                        (
                            "r2".to_string(),
                            crate::models::CardLayout {
                                col_span: 2,
                                row_span: 1,
                            },
                        ),
                    ]),
                ),
                (
                    "list-1".to_string(),
                    HashMap::from([
                        (
                            "r1".to_string(),
                            crate::models::CardLayout {
                                col_span: 1,
                                row_span: 2,
                            },
                        ),
                        (
                            "r2".to_string(),
                            crate::models::CardLayout {
                                col_span: 2,
                                row_span: 1,
                            },
                        ),
                    ]),
                ),
            ]),
            all_tab_order: vec!["r2".to_string(), "r1".to_string()],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");

        // Online cross-list move with new Google ID remaps all-tab layout/order and carries over list-1 -> list-2.
        let online_res = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "r1".to_string(),
            Some("list-2".to_string()),
            None,
            |_, _, dest, _| async move {
                Ok(make_api_test_task(
                    "real-r1",
                    dest.as_deref().unwrap_or("list-2"),
                    None,
                ))
            },
        ))
        .expect("online cross-list move");
        assert_eq!(
            online_res.cache.card_layouts["list-2"].get("real-r1"),
            Some(&crate::models::CardLayout {
                col_span: 1,
                row_span: 2
            })
        );
        assert!(!online_res.cache.card_layouts["list-1"].contains_key("r1"));
        assert!(!online_res.cache.card_layouts["list-1"].contains_key("real-r1"));
        assert_eq!(
            online_res.cache.card_layouts["all"].get("real-r1"),
            Some(&crate::models::CardLayout {
                col_span: 2,
                row_span: 2
            })
        );
        assert_eq!(online_res.cache.all_tab_order, vec!["r2", "real-r1"]);

        // Offline cross-list move carries over immediately and survives flush with ID remap.
        let offline_res = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "r2".to_string(),
            Some("list-2".to_string()),
            None,
            |_, _, _, _| async { Err(ApiError::Network("offline".to_string())) },
        ))
        .expect("offline cross-list move");
        assert!(offline_res.queued_offline);
        assert!(!offline_res.cache.card_layouts.contains_key("list-1"));
        assert_eq!(
            offline_res.cache.card_layouts["list-2"].get("r2"),
            Some(&crate::models::CardLayout {
                col_span: 2,
                row_span: 1
            })
        );

        block_on(flush_offline_queue_with(&dir, |op| async move {
            match op {
                OfflineOp::MoveTask {
                    destination_project_id,
                    ..
                } => Ok(Some(make_api_test_task(
                    "real-r2",
                    destination_project_id.as_deref().unwrap_or("list-2"),
                    None,
                ))),
                other => panic!("unexpected op {other:?}"),
            }
        }))
        .expect("flush offline move");

        let flushed = storage::load_cache_from_dir(&dir).expect("reload flushed");
        assert_eq!(
            flushed.card_layouts["list-2"].get("real-r2"),
            Some(&crate::models::CardLayout {
                col_span: 2,
                row_span: 1
            })
        );
        assert!(!flushed.card_layouts["list-2"].contains_key("r2"));
        assert_eq!(
            flushed.card_layouts["all"].get("real-r2"),
            Some(&crate::models::CardLayout {
                col_span: 2,
                row_span: 1
            })
        );
        assert_eq!(flushed.all_tab_order, vec!["real-r2", "real-r1"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_validates_title_and_updates_cache() {
        let dir = make_temp_dir("rename_project");
        let mut cache = AppCache::default();
        cache.projects.push(Project {
            id: "list-1".to_string(),
            title: "Lama".to_string(),
        });
        cache.auth_expired = true;
        storage::save_cache_to_dir(&dir, &cache).expect("save seed cache");

        let empty = block_on(rename_project_in_dir_with(&dir, "list-1".into(), "   ", |_, _| async {
            panic!("remote must not be called")
        }));
        assert!(empty.is_err());

        let too_long = "x".repeat(MAX_PROJECT_TITLE_CHARS + 1);
        let over = block_on(rename_project_in_dir_with(&dir, "list-1".into(), &too_long, |_, _| async {
            panic!("remote must not be called")
        }));
        assert!(over.is_err());

        let updated = block_on(rename_project_in_dir_with(&dir, "list-1".into(), "  Baru  ", |pid, title| async move {
            Ok(Project { id: pid, title })
        }))
        .expect("rename project");
        assert!(!updated.auth_expired);
        assert_eq!(updated.projects[0].title, "Baru");

        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn move_keeps_a_queued_tick() {
        let dir = make_temp_dir("move_behind_edit");
        let seed = AppCache {
            tasks: vec![TaskItem {
                completed: true,
                ..make_api_test_task("t1", "list-1", None)
            }],
            offline_queue: vec![OfflineOp::CompleteTask {
                project_id: "list-1".to_string(),
                task_id: "t1".to_string(),
            }],
            ..AppCache::default()
        };
        storage::save_cache_to_dir(&dir, &seed).expect("save seed");
        let res = block_on(move_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            "t1".to_string(),
            Some("list-2".to_string()),
            None,
            |_, _, _, _| async { Ok(make_api_test_task("t1", "list-2", None)) },
        ))
        .expect("move");
        assert!(res.cache.tasks[0].completed);
        assert_eq!(res.cache.tasks[0].project_id, "list-2");
    }

    #[test]
    fn rejected_create_takes_its_later_ops_to_failed() {
        let dir = make_temp_dir("rejected_create");
        let id = create_offline_task(&dir, "Judul", None);
        block_on(complete_task_in_dir_with(
            &dir,
            "list-1".to_string(),
            id.clone(),
            |_, _| async { panic!("Google must not receive a temp id") },
        ))
        .expect("complete offline");
        block_on(flush_offline_queue_with(&dir, |op| {
            let answer: Result<Option<TaskItem>, ApiError> = match op {
                OfflineOp::CreateTask { .. } => Err(ApiError::Rejected("ditolak".to_string())),
                _ => Err(ApiError::NotFound("tidak ada".to_string())),
            };
            async move { answer }
        }))
        .expect("flush");
        let cache = storage::load_cache_from_dir(&dir).expect("load");
        assert!(cache.tasks.iter().any(|t| t.id == id), "task was lost");
        assert_eq!(cache.failed_ops.len(), 2);
        assert!(cache.offline_queue.is_empty());
    }
}
