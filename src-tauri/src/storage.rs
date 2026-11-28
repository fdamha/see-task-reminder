use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::models::{AppCache, OfflineOp};

const APP_DIR_NAME: &str = "SeeTaskReminder";
const CACHE_FILE_NAME: &str = "cache.json";
const CACHE_TMP_FILE_NAME: &str = "cache.json.tmp";

static CACHE_WRITE_LOCK: Mutex<()> = Mutex::new(());

pub fn app_data_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("APPDATA")
        .ok_or_else(|| "APPDATA environment variable is not set".to_string())?;
    let dir = PathBuf::from(base).join(APP_DIR_NAME);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir)
}

pub fn load_cache_from_dir(dir: &Path) -> Result<AppCache, String> {
    let path = dir.join(CACHE_FILE_NAME);
    let contents = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(AppCache::default()),
        Err(e) => return Err(format!("Failed to read cache: {e}")),
    };
    match serde_json::from_str(&contents) {
        Ok(cache) => Ok(cache),
        Err(e) => {
            eprintln!("storage: corrupt cache.json, falling back to default: {e}");
            Ok(AppCache::default())
        }
    }
}

fn write_cache_unlocked(dir: &Path, cache: &AppCache) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create cache dir: {e}"))?;
    let json = serde_json::to_string_pretty(cache)
        .map_err(|e| format!("Failed to serialize cache: {e}"))?;

    // Write to a sibling temp file first so crashes never leave a half-written cache.json.
    let tmp_path = dir.join(CACHE_TMP_FILE_NAME);
    let target_path = dir.join(CACHE_FILE_NAME);
    fs::write(&tmp_path, json).map_err(|e| format!("Failed to write temp cache: {e}"))?;
    fs::rename(&tmp_path, &target_path).map_err(|e| format!("Failed to commit cache: {e}"))?;
    Ok(())
}

pub fn save_cache_to_dir(dir: &Path, cache: &AppCache) -> Result<(), String> {
    let _guard = CACHE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    write_cache_unlocked(dir, cache)
}

pub fn update_cache_in_dir<F>(dir: &Path, mutate: F) -> Result<AppCache, String>
where
    F: FnOnce(&mut AppCache),
{
    let _guard = CACHE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut cache = load_cache_from_dir(dir)?;
    mutate(&mut cache);
    write_cache_unlocked(dir, &cache)?;
    Ok(cache)
}

pub fn update_cache_auth_expired_in_dir(dir: &Path, expired: bool) -> Result<(), String> {
    update_cache_in_dir(dir, |cache| {
        cache.auth_expired = expired;
    })
    .map(|_| ())
}

// Phase 4 offline sync queue helpers (unit-tested in Phase 3.4).
#[allow(dead_code)]
pub fn enqueue_create(
    queue: &mut Vec<OfflineOp>,
    temp_id: String,
    project_id: String,
    title: String,
    due_date: Option<String>,
) {
    queue.push(OfflineOp::CreateTask {
        temp_id,
        project_id,
        title,
        due_date,
    });
}

#[allow(dead_code)]
pub fn enqueue_complete(queue: &mut Vec<OfflineOp>, project_id: String, task_id: String) {
    // If an offline-created task is completed before sync, cancel it instead of syncing both ops.
    if let Some(pos) = queue.iter().position(|op| {
        matches!(op, OfflineOp::CreateTask { temp_id, .. } if temp_id == &task_id)
    }) {
        queue.remove(pos);
        return;
    }

    let already_queued = queue.iter().any(|op| {
        matches!(op, OfflineOp::CompleteTask { task_id: existing, .. } if existing == &task_id)
    });
    if !already_queued {
        queue.push(OfflineOp::CompleteTask {
            project_id,
            task_id,
        });
    }
}

#[tauri::command]
pub fn load_cache() -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    load_cache_from_dir(&dir)
}

#[tauri::command]
pub fn save_cache(cache: AppCache) -> Result<(), String> {
    let dir = app_data_dir()?;
    save_cache_to_dir(&dir, &cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CalendarEvent, Project, TaskItem};
    use std::collections::HashMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "see_task_reminder_test_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn atomic_save_load_and_overwrite_roundtrip() {
        let dir = make_temp_dir("roundtrip");
        let mut expanded = HashMap::new();
        expanded.insert("p1".to_string(), true);

        let initial = AppCache {
            projects: vec![Project {
                id: "p1".to_string(),
                title: "Pekerjaan CAD".to_string(),
            }],
            tasks: vec![TaskItem {
                id: "t1".to_string(),
                project_id: "p1".to_string(),
                title: "Revisi denah lantai 2".to_string(),
                notes: Some("Cek elevasi tangga".to_string()),
                due_date: Some("2026-11-28".to_string()),
                parent_id: None,
                completed: false,
            }],
            calendar_events: vec![CalendarEvent {
                id: "e1".to_string(),
                title: "Review desain".to_string(),
                start_time: "10:00".to_string(),
                end_time: "11:00".to_string(),
                all_day: false,
            }],
            expanded_projects: expanded,
            last_used_project_id: Some("p1".to_string()),
            last_synced_at: Some("2026-11-28T10:00:00Z".to_string()),
            offline_queue: vec![],
            auth_expired: false,
        };

        save_cache_to_dir(&dir, &initial).expect("initial save");
        assert!(!dir.join(CACHE_TMP_FILE_NAME).exists());
        assert_eq!(load_cache_from_dir(&dir).expect("load initial"), initial);

        let mut updated = initial.clone();
        updated.auth_expired = true;
        updated.tasks[0].completed = true;
        save_cache_to_dir(&dir, &updated).expect("overwrite save");
        assert!(!dir.join(CACHE_TMP_FILE_NAME).exists());
        assert_eq!(load_cache_from_dir(&dir).expect("load updated"), updated);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_and_corrupt_cache_fall_back_to_default() {
        let dir = make_temp_dir("fallback");
        assert_eq!(
            load_cache_from_dir(&dir).expect("missing cache returns default"),
            AppCache::default()
        );

        fs::write(dir.join(CACHE_FILE_NAME), "{ not valid json").expect("write corrupt file");
        assert_eq!(
            load_cache_from_dir(&dir).expect("corrupt cache returns default"),
            AppCache::default()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_not_found_io_error_propagates() {
        let dir = make_temp_dir("io_err");
        fs::create_dir(dir.join(CACHE_FILE_NAME)).expect("create blocking dir");
        assert!(load_cache_from_dir(&dir).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn offline_queue_preserves_fifo_order() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "temp-1".to_string(),
            "p1".to_string(),
            "Export STL".to_string(),
            Some("2026-11-28".to_string()),
        );
        enqueue_complete(&mut queue, "p1".to_string(), "remote-42".to_string());
        enqueue_complete(&mut queue, "p1".to_string(), "remote-42".to_string());

        assert_eq!(
            queue,
            vec![
                OfflineOp::CreateTask {
                    temp_id: "temp-1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Export STL".to_string(),
                    due_date: Some("2026-11-28".to_string()),
                },
                OfflineOp::CompleteTask {
                    project_id: "p1".to_string(),
                    task_id: "remote-42".to_string(),
                },
            ]
        );
    }

    #[test]
    fn completing_offline_created_task_cancels_create_entry() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "temp-99".to_string(),
            "p1".to_string(),
            "Cek dimensi baut".to_string(),
            Some("2026-11-28".to_string()),
        );
        enqueue_complete(&mut queue, "p2".to_string(), "remote-7".to_string());

        enqueue_complete(&mut queue, "p1".to_string(), "temp-99".to_string());

        assert_eq!(
            queue,
            vec![OfflineOp::CompleteTask {
                project_id: "p2".to_string(),
                task_id: "remote-7".to_string(),
            }]
        );
    }
}
