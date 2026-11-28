use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::models::{AppCache, OfflineOp, TaskItem};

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

pub fn has_pending_offline_create(queue: &[OfflineOp], task_id: &str) -> bool {
    queue
        .iter()
        .any(|op| matches!(op, OfflineOp::CreateTask { temp_id, .. } if temp_id == task_id))
}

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

pub fn remove_offline_op(queue: &mut Vec<OfflineOp>, target: &OfflineOp) -> bool {
    if let Some(pos) = queue.iter().position(|op| op == target) {
        queue.remove(pos);
        true
    } else {
        false
    }
}

pub fn cancel_offline_create_in_dir(
    dir: &Path,
    project_id: &str,
    task_id: &str,
) -> Result<Option<AppCache>, String> {
    let _guard = CACHE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut cache = load_cache_from_dir(dir)?;
    if !has_pending_offline_create(&cache.offline_queue, task_id) {
        return Ok(None);
    }
    enqueue_complete(
        &mut cache.offline_queue,
        project_id.to_string(),
        task_id.to_string(),
    );
    cache.tasks.retain(|t| t.id != task_id);
    write_cache_unlocked(dir, &cache)?;
    Ok(Some(cache))
}

pub fn apply_pending_offline_ops(tasks: &mut Vec<TaskItem>, queue: &[OfflineOp]) {
    for op in queue {
        match op {
            OfflineOp::CreateTask {
                temp_id,
                project_id,
                title,
                due_date,
            } => {
                if !tasks.iter().any(|t| t.id == *temp_id) {
                    tasks.push(TaskItem {
                        id: temp_id.clone(),
                        project_id: project_id.clone(),
                        title: title.clone(),
                        notes: None,
                        due_date: due_date.clone(),
                        parent_id: None,
                        completed: false,
                    });
                }
            }
            OfflineOp::CompleteTask { task_id, .. } => {
                tasks.retain(|t| t.id != *task_id);
            }
        }
    }
}

pub fn set_project_expanded_in_dir(
    dir: &Path,
    project_id: String,
    expanded: bool,
) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        cache.expanded_projects.insert(project_id, expanded);
    })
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

#[tauri::command]
pub fn set_project_expanded(project_id: String, expanded: bool) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_project_expanded_in_dir(&dir, project_id, expanded)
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

    #[test]
    fn cancel_offline_create_in_dir_removes_queue_entry_and_local_task() {
        let dir = make_temp_dir("cancel_offline_create");
        let mut cache = AppCache::default();
        enqueue_create(
            &mut cache.offline_queue,
            "offline-1".to_string(),
            "p1".to_string(),
            "Draft offline".to_string(),
            Some("2026-11-28".to_string()),
        );
        enqueue_complete(&mut cache.offline_queue, "p1".to_string(), "remote-2".to_string());
        cache.tasks.push(TaskItem {
            id: "offline-1".to_string(),
            project_id: "p1".to_string(),
            title: "Draft offline".to_string(),
            notes: None,
            due_date: Some("2026-11-28".to_string()),
            parent_id: None,
            completed: false,
        });
        cache.tasks.push(TaskItem {
            id: "remote-1".to_string(),
            project_id: "p1".to_string(),
            title: "Existing".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
        });
        save_cache_to_dir(&dir, &cache).expect("save seed cache");

        assert!(has_pending_offline_create(&cache.offline_queue, "offline-1"));
        assert!(!has_pending_offline_create(&cache.offline_queue, "remote-1"));

        let untouched =
            cancel_offline_create_in_dir(&dir, "p1", "remote-1").expect("non-offline check");
        assert!(untouched.is_none());

        let updated = cancel_offline_create_in_dir(&dir, "p1", "offline-1")
            .expect("cancel offline create")
            .expect("should cancel");
        assert!(!has_pending_offline_create(&updated.offline_queue, "offline-1"));
        assert_eq!(
            updated.offline_queue,
            vec![OfflineOp::CompleteTask {
                project_id: "p1".to_string(),
                task_id: "remote-2".to_string(),
            }]
        );
        assert_eq!(updated.tasks.len(), 1);
        assert_eq!(updated.tasks[0].id, "remote-1");

        let persisted = load_cache_from_dir(&dir).expect("reload cache");
        assert_eq!(persisted, updated);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn removing_flushed_head_op_preserves_remaining_fifo_order() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "offline-1".to_string(),
            "p1".to_string(),
            "First".to_string(),
            None,
        );
        enqueue_complete(&mut queue, "p1".to_string(), "remote-2".to_string());
        enqueue_create(
            &mut queue,
            "offline-3".to_string(),
            "p2".to_string(),
            "Third".to_string(),
            Some("2026-11-29".to_string()),
        );

        let head = queue[0].clone();
        assert!(remove_offline_op(&mut queue, &head));
        assert_eq!(
            queue,
            vec![
                OfflineOp::CompleteTask {
                    project_id: "p1".to_string(),
                    task_id: "remote-2".to_string(),
                },
                OfflineOp::CreateTask {
                    temp_id: "offline-3".to_string(),
                    project_id: "p2".to_string(),
                    title: "Third".to_string(),
                    due_date: Some("2026-11-29".to_string()),
                },
            ]
        );
    }

    #[test]
    fn set_project_expanded_preserves_tasks_and_offline_queue() {
        let dir = make_temp_dir("set_project_expanded");
        let seed = AppCache {
            tasks: vec![TaskItem {
                id: "remote-1".to_string(),
                project_id: "p1".to_string(),
                title: "Keep me".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
            }],
            offline_queue: vec![OfflineOp::CompleteTask {
                project_id: "p1".to_string(),
                task_id: "remote-9".to_string(),
            }],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed cache");

        let updated =
            set_project_expanded_in_dir(&dir, "p1".to_string(), false).expect("toggle expanded");
        assert_eq!(updated.expanded_projects.get("p1"), Some(&false));
        assert_eq!(updated.tasks, seed.tasks);
        assert_eq!(updated.offline_queue, seed.offline_queue);

        let _ = fs::remove_dir_all(&dir);
    }
}
