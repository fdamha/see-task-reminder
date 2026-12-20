use std::collections::HashMap;

use see_core::google_api::UpdateTaskPatch;
use see_core::google_auth::AuthStatus;
use see_core::models::{AppCache, CardLayout, WriteResult};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub fn get_data_dir() -> Result<String, String> {
    see_core::storage::get_data_dir()
}

#[tauri::command]
pub fn load_cache() -> Result<AppCache, String> {
    see_core::storage::load_cache()
}

#[tauri::command]
pub fn save_cache(cache: AppCache) -> Result<(), String> {
    see_core::storage::save_cache(cache)
}

#[tauri::command]
pub fn set_project_color(project_id: String, color: Option<String>) -> Result<AppCache, String> {
    see_core::storage::set_project_color(project_id, color)
}

#[tauri::command]
pub fn set_starred_task_ids(task_ids: Vec<String>) -> Result<AppCache, String> {
    see_core::storage::set_starred_task_ids(task_ids)
}

#[tauri::command]
pub fn set_card_layout(
    tab_key: String,
    task_id: String,
    layout: Option<CardLayout>,
) -> Result<AppCache, String> {
    see_core::storage::set_card_layout(tab_key, task_id, layout)
}

#[tauri::command]
pub fn set_bento_layout_state(
    tab_key: Option<String>,
    card_layouts: Option<HashMap<String, CardLayout>>,
    all_tab_order: Option<Vec<String>>,
) -> Result<AppCache, String> {
    see_core::storage::set_bento_layout_state(tab_key, card_layouts, all_tab_order)
}

#[tauri::command]
pub async fn google_login(app: tauri::AppHandle) -> Result<AuthStatus, String> {
    see_core::google_auth::google_login(|url| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub fn get_auth_status() -> Result<AuthStatus, String> {
    see_core::google_auth::get_auth_status()
}

#[tauri::command]
pub async fn sync_google_data() -> Result<AppCache, String> {
    see_core::google_api::sync_google_data(true).await
}

#[tauri::command]
pub async fn create_task(
    project_id: String,
    title: String,
    due_date: Option<String>,
    notes: Option<String>,
    parent_id: Option<String>,
) -> Result<WriteResult, String> {
    see_core::google_api::create_task(project_id, title, due_date, notes, parent_id).await
}

#[tauri::command]
pub async fn update_task(
    project_id: String,
    task_id: String,
    patch: UpdateTaskPatch,
) -> Result<WriteResult, String> {
    see_core::google_api::update_task(project_id, task_id, patch).await
}

#[tauri::command]
pub async fn move_task(
    project_id: String,
    task_id: String,
    destination_project_id: Option<String>,
    previous_task_id: Option<String>,
) -> Result<WriteResult, String> {
    see_core::google_api::move_task(project_id, task_id, destination_project_id, previous_task_id)
        .await
}

#[tauri::command]
pub async fn complete_task(project_id: String, task_id: String) -> Result<WriteResult, String> {
    see_core::google_api::complete_task(project_id, task_id).await
}

#[tauri::command]
pub async fn uncomplete_task(project_id: String, task_id: String) -> Result<WriteResult, String> {
    see_core::google_api::uncomplete_task(project_id, task_id).await
}

#[tauri::command]
pub async fn delete_task(project_id: String, task_id: String) -> Result<WriteResult, String> {
    see_core::google_api::delete_task(project_id, task_id).await
}

#[tauri::command]
pub async fn create_project(title: String) -> Result<AppCache, String> {
    see_core::google_api::create_project(title).await
}

#[tauri::command]
pub async fn delete_project(project_id: String) -> Result<AppCache, String> {
    see_core::google_api::delete_project(project_id).await
}

#[tauri::command]
pub async fn retry_failed_ops() -> Result<AppCache, String> {
    see_core::google_api::retry_failed_ops().await
}

#[tauri::command]
pub async fn discard_failed_ops() -> Result<AppCache, String> {
    see_core::google_api::discard_failed_ops().await
}
