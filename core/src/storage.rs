use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::models::{AppCache, AppLink, CardLayout, FailedOp, OfflineOp, Project, TaskItem};

const APP_DIR_NAME: &str = "SeeTaskReminder";
const CACHE_FILE_NAME: &str = "cache.json";
const CACHE_TMP_FILE_NAME: &str = "cache.json.tmp";
const CACHE_LOCK_FILE_NAME: &str = "cache.lock";

static CACHE_WRITE_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn acquire_file_lock(dir: &Path, name: &str) -> Result<fs::File, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create lock dir: {e}"))?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(name))
        .map_err(|e| format!("Failed to open {name}: {e}"))?;
    file.lock()
        .map_err(|e| format!("Failed to lock {name}: {e}"))?;
    Ok(file)
}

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
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup_path = dir.join(format!("{CACHE_FILE_NAME}.corrupt-{ts}"));
            if let Err(copy_err) = fs::copy(&path, &backup_path) {
                eprintln!("storage: failed to back up corrupt cache.json: {copy_err}");
            }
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
    let _file_lock = acquire_file_lock(dir, CACHE_LOCK_FILE_NAME)?;
    write_cache_unlocked(dir, cache)
}

fn try_update_cache_in_dir<F>(dir: &Path, mutate: F) -> Result<AppCache, String>
where
    F: FnOnce(&mut AppCache) -> Result<(), String>,
{
    let _guard = CACHE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _file_lock = acquire_file_lock(dir, CACHE_LOCK_FILE_NAME)?;
    let mut cache = load_cache_from_dir(dir)?;
    mutate(&mut cache)?;
    write_cache_unlocked(dir, &cache)?;
    Ok(cache)
}

pub fn update_cache_in_dir<F>(dir: &Path, mutate: F) -> Result<AppCache, String>
where
    F: FnOnce(&mut AppCache),
{
    try_update_cache_in_dir(dir, |cache| {
        mutate(cache);
        Ok(())
    })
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
    notes: Option<String>,
    parent_id: Option<String>,
) {
    queue.push(OfflineOp::CreateTask {
        temp_id,
        project_id,
        title,
        due_date,
        notes,
        parent_id,
    });
}

pub fn has_pending_offline_create(queue: &[OfflineOp], task_id: &str) -> bool {
    queue
        .iter()
        .any(|op| matches!(op, OfflineOp::CreateTask { temp_id, .. } if temp_id == task_id))
}

pub fn has_failed_offline_create(failed_ops: &[FailedOp], task_id: &str) -> bool {
    failed_ops.iter().any(|item| {
        matches!(item.op, OfflineOp::CreateTask { ref temp_id, .. } if temp_id == task_id)
    })
}

pub fn has_unsynced_offline_create(cache: &AppCache, task_id: &str) -> bool {
    has_pending_offline_create(&cache.offline_queue, task_id)
        || has_failed_offline_create(&cache.failed_ops, task_id)
}

pub fn drop_queued_child_creates(queue: &mut Vec<OfflineOp>, parent_id: &str) {
    queue.retain(|op| {
        !matches!(
            op,
            OfflineOp::CreateTask { parent_id: Some(pid), .. } if pid == parent_id
        )
    });
}

fn is_op_referencing_task(op: &OfflineOp, task_id: &str) -> bool {
    matches!(
        op,
        OfflineOp::CreateTask { parent_id: Some(pid), .. } if pid == task_id
    ) || matches!(
        op,
        OfflineOp::CompleteTask { task_id: existing, .. }
            | OfflineOp::UncompleteTask { task_id: existing, .. }
            | OfflineOp::DeleteTask { task_id: existing, .. }
            | OfflineOp::UpdateTask { task_id: existing, .. }
            | OfflineOp::MoveTask { task_id: existing, .. }
            if existing == task_id
    )
}

fn clear_previous_task_id_ref(op: &mut OfflineOp, deleted_task_id: &str) {
    if let OfflineOp::MoveTask {
        previous_task_id, ..
    } = op
    {
        if previous_task_id.as_deref() == Some(deleted_task_id) {
            *previous_task_id = None;
        }
    }
}

pub fn clear_previous_task_id_refs(queue: &mut [OfflineOp], deleted_task_id: &str) {
    for op in queue.iter_mut() {
        clear_previous_task_id_ref(op, deleted_task_id);
    }
}

fn purge_task_refs_from_queue(queue: &mut Vec<OfflineOp>, task_id: &str) {
    queue.retain(|op| !is_op_referencing_task(op, task_id));
    clear_previous_task_id_refs(queue, task_id);
}

fn purge_task_refs_from_failed(failed_ops: &mut Vec<FailedOp>, task_id: &str) {
    failed_ops.retain(|item| !is_op_referencing_task(&item.op, task_id));
    for item in failed_ops.iter_mut() {
        clear_previous_task_id_ref(&mut item.op, task_id);
    }
}

pub fn update_queued_ops_project_for_task(
    queue: &mut [OfflineOp],
    target_task_id: &str,
    from_project_id: &str,
    to_project_id: &str,
) {
    if from_project_id == to_project_id {
        return;
    }
    for op in queue.iter_mut() {
        match op {
            OfflineOp::CreateTask {
                project_id,
                parent_id: Some(pid),
                ..
            } if pid == target_task_id && project_id == from_project_id => {
                *project_id = to_project_id.to_string();
            }
            OfflineOp::CompleteTask {
                project_id,
                task_id,
            }
            | OfflineOp::UncompleteTask {
                project_id,
                task_id,
            }
            | OfflineOp::DeleteTask {
                project_id,
                task_id,
            }
            | OfflineOp::UpdateTask {
                project_id,
                task_id,
                ..
            }
            | OfflineOp::MoveTask {
                project_id,
                task_id,
                ..
            } if task_id == target_task_id && project_id == from_project_id => {
                *project_id = to_project_id.to_string();
            }
            _ => {}
        }
    }
}

fn remove_pending_offline_create(queue: &mut Vec<OfflineOp>, task_id: &str) -> bool {
    if let Some(pos) = queue.iter().position(|op| {
        matches!(op, OfflineOp::CreateTask { temp_id, .. } if temp_id == task_id)
    }) {
        queue.remove(pos);
        // Drop offline subtasks and queued edits targeting this cancelled parent.
        purge_task_refs_from_queue(queue, task_id);
        true
    } else {
        false
    }
}

fn remove_failed_offline_create(failed_ops: &mut Vec<FailedOp>, task_id: &str) -> bool {
    if let Some(pos) = failed_ops.iter().position(|item| {
        matches!(item.op, OfflineOp::CreateTask { ref temp_id, .. } if temp_id == task_id)
    }) {
        failed_ops.remove(pos);
        purge_task_refs_from_failed(failed_ops, task_id);
        true
    } else {
        false
    }
}

pub fn patch_failed_offline_create(
    failed_ops: &mut [FailedOp],
    task_id: &str,
    title: &Option<String>,
    notes: &Option<String>,
    due: &Option<Option<String>>,
) -> bool {
    for item in failed_ops {
        if let OfflineOp::CreateTask {
            temp_id,
            title: op_title,
            notes: op_notes,
            due_date: op_due,
            ..
        } = &mut item.op
        {
            if temp_id == task_id {
                if let Some(new_title) = title {
                    let trimmed = new_title.trim();
                    if !trimmed.is_empty() {
                        *op_title = trimmed.to_string();
                    }
                }
                if let Some(new_notes) = notes {
                    let trimmed = new_notes.trim();
                    *op_notes = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                }
                if let Some(new_due) = due {
                    *op_due = new_due
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                }
                return true;
            }
        }
    }
    false
}

pub fn apply_task_update(
    tasks: &mut [TaskItem],
    task_id: &str,
    title: &Option<String>,
    notes: &Option<String>,
    due: &Option<Option<String>>,
) -> bool {
    if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
        if let Some(new_title) = title {
            let trimmed = new_title.trim();
            if !trimmed.is_empty() {
                task.title = trimmed.to_string();
            }
        }
        if let Some(new_notes) = notes {
            let trimmed = new_notes.trim();
            task.notes = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        if let Some(new_due) = due {
            task.due_date = new_due
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        true
    } else {
        false
    }
}

pub fn enqueue_update(
    queue: &mut Vec<OfflineOp>,
    project_id: String,
    task_id: String,
    title: Option<String>,
    notes: Option<String>,
    due: Option<Option<String>>,
) {
    queue.push(OfflineOp::UpdateTask {
        project_id,
        task_id,
        title,
        notes,
        due,
    });
}

pub fn enqueue_move(
    queue: &mut Vec<OfflineOp>,
    id: String,
    project_id: String,
    task_id: String,
    destination_project_id: Option<String>,
    previous_task_id: Option<String>,
) {
    let dest = destination_project_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != &project_id);
    let prev = previous_task_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    queue.push(OfflineOp::MoveTask {
        id,
        project_id,
        task_id,
        destination_project_id: dest,
        previous_task_id: prev,
    });
}

pub fn apply_move_task_to_cache(
    tasks: &mut Vec<TaskItem>,
    task_id: &str,
    destination_project_id: Option<&str>,
    previous_task_id: Option<&str>,
) -> bool {
    let Some(source_idx) = tasks.iter().position(|t| t.id == task_id) else {
        return false;
    };
    let source_project_id = tasks[source_idx].project_id.clone();
    let target_project_id = destination_project_id
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != source_project_id.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| source_project_id.clone());

    let mut moved_ids = std::collections::HashSet::new();
    moved_ids.insert(task_id.to_string());
    loop {
        let mut added = false;
        for t in tasks.iter() {
            if let Some(ref pid) = t.parent_id {
                if moved_ids.contains(pid) && moved_ids.insert(t.id.clone()) {
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }

    let mut moved_block = Vec::new();
    let mut remaining = Vec::with_capacity(tasks.len());
    for mut task in tasks.drain(..) {
        if moved_ids.contains(&task.id) {
            if task.id == task_id {
                task.parent_id = None;
            }
            task.project_id = target_project_id.clone();
            moved_block.push(task);
        } else {
            remaining.push(task);
        }
    }

    let prev_id = previous_task_id
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != task_id);

    let insert_idx = if let Some(prev) = prev_id {
        if let Some(prev_idx) = remaining
            .iter()
            .position(|t| t.id == prev && t.project_id == target_project_id)
        {
            let mut idx = prev_idx + 1;
            while idx < remaining.len() && remaining[idx].parent_id.as_deref() == Some(prev) {
                idx += 1;
            }
            idx
        } else {
            remaining
                .iter()
                .position(|t| t.project_id == target_project_id)
                .unwrap_or(remaining.len())
        }
    } else {
        remaining
            .iter()
            .position(|t| t.project_id == target_project_id)
            .unwrap_or(remaining.len())
    };

    remaining.splice(insert_idx..insert_idx, moved_block);
    *tasks = remaining;
    true
}

pub fn remap_offline_op_ids(op: &OfflineOp, id_remap: &HashMap<String, String>) -> OfflineOp {
    match op.clone() {
        OfflineOp::CreateTask {
            temp_id,
            project_id,
            title,
            due_date,
            notes,
            parent_id,
        } => OfflineOp::CreateTask {
            temp_id,
            project_id,
            title,
            due_date,
            notes,
            parent_id: parent_id.map(|pid| id_remap.get(&pid).cloned().unwrap_or(pid)),
        },
        OfflineOp::CompleteTask {
            project_id,
            task_id,
        } => OfflineOp::CompleteTask {
            project_id,
            task_id: id_remap.get(&task_id).cloned().unwrap_or(task_id),
        },
        OfflineOp::UncompleteTask {
            project_id,
            task_id,
        } => OfflineOp::UncompleteTask {
            project_id,
            task_id: id_remap.get(&task_id).cloned().unwrap_or(task_id),
        },
        OfflineOp::DeleteTask {
            project_id,
            task_id,
        } => OfflineOp::DeleteTask {
            project_id,
            task_id: id_remap.get(&task_id).cloned().unwrap_or(task_id),
        },
        OfflineOp::UpdateTask {
            project_id,
            task_id,
            title,
            notes,
            due,
        } => OfflineOp::UpdateTask {
            project_id,
            task_id: id_remap.get(&task_id).cloned().unwrap_or(task_id),
            title,
            notes,
            due,
        },
        OfflineOp::MoveTask {
            id,
            project_id,
            task_id,
            destination_project_id,
            previous_task_id,
        } => OfflineOp::MoveTask {
            id,
            project_id,
            task_id: id_remap.get(&task_id).cloned().unwrap_or(task_id),
            destination_project_id,
            previous_task_id: previous_task_id
                .map(|pid| id_remap.get(&pid).cloned().unwrap_or(pid)),
        },
    }
}

pub fn mark_task_completed(
    tasks: &mut [TaskItem],
    task_id: &str,
    completed: bool,
    completed_at: Option<String>,
) -> bool {
    if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
        task.completed = completed;
        task.completed_at = if completed {
            completed_at.or_else(|| task.completed_at.clone())
        } else {
            None
        };
        true
    } else {
        false
    }
}

pub fn remove_task_and_children(tasks: &mut Vec<TaskItem>, task_id: &str) {
    tasks.retain(|t| t.id != task_id && t.parent_id.as_deref() != Some(task_id));
}

pub fn enqueue_complete(queue: &mut Vec<OfflineOp>, project_id: String, task_id: String) {
    queue.retain(|op| {
        !matches!(op, OfflineOp::UncompleteTask { task_id: existing, .. } if existing == &task_id)
    });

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

pub fn enqueue_uncomplete(queue: &mut Vec<OfflineOp>, project_id: String, task_id: String) {
    queue.retain(|op| {
        !matches!(op, OfflineOp::CompleteTask { task_id: existing, .. } if existing == &task_id)
    });

    // The server never saw the tick: dropping it is the whole undo.
    if has_pending_offline_create(queue, &task_id) {
        return;
    }

    let already_queued = queue.iter().any(|op| {
        matches!(op, OfflineOp::UncompleteTask { task_id: existing, .. } if existing == &task_id)
    });
    if !already_queued {
        queue.push(OfflineOp::UncompleteTask {
            project_id,
            task_id,
        });
    }
}

pub fn enqueue_delete(queue: &mut Vec<OfflineOp>, project_id: String, task_id: String) {
    // If an offline-created task is deleted before sync, cancel it instead of syncing both ops.
    if remove_pending_offline_create(queue, &task_id) {
        return;
    }

    // Preserve the pre-move server list ID if a queued cross-list MoveTask is about to be dropped.
    let server_project_id = queue
        .iter()
        .find_map(|op| match op {
            OfflineOp::MoveTask {
                project_id: op_pid,
                task_id: existing,
                ..
            }
            | OfflineOp::UpdateTask {
                project_id: op_pid,
                task_id: existing,
                ..
            }
            | OfflineOp::CompleteTask {
                project_id: op_pid,
                task_id: existing,
            }
            | OfflineOp::UncompleteTask {
                project_id: op_pid,
                task_id: existing,
            }
            | OfflineOp::DeleteTask {
                project_id: op_pid,
                task_id: existing,
            } if existing == &task_id => Some(op_pid.clone()),
            _ => None,
        })
        .unwrap_or(project_id);

    drop_queued_child_creates(queue, &task_id);
    queue.retain(|op| {
        !matches!(
            op,
            OfflineOp::CompleteTask { task_id: existing, .. }
                | OfflineOp::UncompleteTask { task_id: existing, .. }
                | OfflineOp::UpdateTask { task_id: existing, .. }
                | OfflineOp::MoveTask { task_id: existing, .. }
                if existing == &task_id
        )
    });
    clear_previous_task_id_refs(queue, &task_id);

    let already_queued = queue.iter().any(|op| {
        matches!(op, OfflineOp::DeleteTask { task_id: existing, .. } if existing == &task_id)
    });
    if !already_queued {
        queue.push(OfflineOp::DeleteTask {
            project_id: server_project_id,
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
    task_id: &str,
) -> Result<Option<AppCache>, String> {
    let _guard = CACHE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _file_lock = acquire_file_lock(dir, CACHE_LOCK_FILE_NAME)?;
    let mut cache = load_cache_from_dir(dir)?;
    let removed_queue = remove_pending_offline_create(&mut cache.offline_queue, task_id);
    let removed_failed = remove_failed_offline_create(&mut cache.failed_ops, task_id);
    if !removed_queue && !removed_failed {
        return Ok(None);
    }
    if !removed_queue {
        purge_task_refs_from_queue(&mut cache.offline_queue, task_id);
    }
    if !removed_failed {
        purge_task_refs_from_failed(&mut cache.failed_ops, task_id);
    }
    remove_task_and_children(&mut cache.tasks, task_id);
    prune_local_ui_state(&mut cache);
    write_cache_unlocked(dir, &cache)?;
    Ok(Some(cache))
}

fn apply_offline_op(tasks: &mut Vec<TaskItem>, op: &OfflineOp) {
    match op {
        OfflineOp::CreateTask {
            temp_id,
            project_id,
            title,
            due_date,
            notes,
            parent_id,
        } => {
            if !tasks.iter().any(|t| t.id == *temp_id) {
                tasks.push(TaskItem {
                    id: temp_id.clone(),
                    project_id: project_id.clone(),
                    title: title.clone(),
                    notes: notes.clone(),
                    due_date: due_date.clone(),
                    parent_id: parent_id.clone(),
                    completed: false,
                    completed_at: None,
                });
            }
        }
        OfflineOp::CompleteTask { task_id, .. } => {
            mark_task_completed(tasks, task_id, true, None);
        }
        OfflineOp::UncompleteTask { task_id, .. } => {
            mark_task_completed(tasks, task_id, false, None);
        }
        OfflineOp::DeleteTask { task_id, .. } => {
            remove_task_and_children(tasks, task_id);
        }
        OfflineOp::UpdateTask {
            task_id,
            title,
            notes,
            due,
            ..
        } => {
            apply_task_update(tasks, task_id, title, notes, due);
        }
        OfflineOp::MoveTask {
            task_id,
            destination_project_id,
            previous_task_id,
            ..
        } => {
            apply_move_task_to_cache(
                tasks,
                task_id,
                destination_project_id.as_deref(),
                previous_task_id.as_deref(),
            );
        }
    }
}

pub fn apply_pending_offline_ops(tasks: &mut Vec<TaskItem>, queue: &[OfflineOp]) {
    for op in queue {
        apply_offline_op(tasks, op);
    }
}

pub fn apply_failed_ops(tasks: &mut Vec<TaskItem>, failed_ops: &[FailedOp]) {
    for item in failed_ops {
        apply_offline_op(tasks, &item.op);
    }
}

pub fn requeue_failed_ops_in_dir(dir: &Path) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        let retried: Vec<OfflineOp> = cache.failed_ops.drain(..).map(|f| f.op).collect();
        if !retried.is_empty() {
            let mut next_queue = retried;
            next_queue.append(&mut cache.offline_queue);
            cache.offline_queue = next_queue;
        }
    })
}

pub fn discard_failed_ops_in_dir(dir: &Path) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        let discarded: Vec<FailedOp> = cache.failed_ops.drain(..).collect();
        for item in discarded {
            if let OfflineOp::CreateTask { temp_id, .. } = item.op {
                purge_task_refs_from_queue(&mut cache.offline_queue, &temp_id);
                remove_task_and_children(&mut cache.tasks, &temp_id);
            }
        }
        prune_local_ui_state(cache);
    })
}

const VALID_PROJECT_COLORS: &[&str] = &["blue", "sage", "amber", "coral", "plum", "teal"];

fn is_valid_project_color(value: &str) -> bool {
    VALID_PROJECT_COLORS.contains(&value)
}

pub fn set_project_color_in_dir(
    dir: &Path,
    project_id: String,
    color: Option<String>,
) -> Result<AppCache, String> {
    let normalized = match color.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(value) => {
            if !is_valid_project_color(value) {
                return Err(format!("Invalid project color: {value}"));
            }
            Some(value.to_string())
        }
    };

    update_cache_in_dir(dir, |cache| match normalized {
        Some(value) => {
            cache.project_colors.insert(project_id, value);
        }
        None => {
            cache.project_colors.remove(&project_id);
        }
    })
}

fn op_references_project(op: &OfflineOp, project_id: &str) -> bool {
    match op {
        OfflineOp::MoveTask {
            project_id: src,
            destination_project_id,
            ..
        } => src == project_id || destination_project_id.as_deref() == Some(project_id),
        OfflineOp::CreateTask { project_id: pid, .. }
        | OfflineOp::CompleteTask { project_id: pid, .. }
        | OfflineOp::UncompleteTask { project_id: pid, .. }
        | OfflineOp::DeleteTask { project_id: pid, .. }
        | OfflineOp::UpdateTask { project_id: pid, .. } => pid == project_id,
    }
}

pub fn add_project_to_cache_in_dir(dir: &Path, project: Project) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        if let Some(existing) = cache.projects.iter_mut().find(|p| p.id == project.id) {
            existing.title = project.title;
        } else {
            // Append at the end so existing fallback index-based colors do not shift.
            cache.projects.push(project);
        }
        cache.auth_expired = false;
    })
}

pub fn remove_project_from_cache_in_dir(
    dir: &Path,
    project_id: &str,
) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        cache.projects.retain(|p| p.id != project_id);
        cache.tasks.retain(|t| t.project_id != project_id);
        cache.project_colors.remove(project_id);
        cache.expanded_projects.remove(project_id);
        cache.card_layouts.remove(project_id);
        cache
            .offline_queue
            .retain(|op| !op_references_project(op, project_id));
        cache
            .failed_ops
            .retain(|item| !op_references_project(&item.op, project_id));
        if cache.last_used_project_id.as_deref() == Some(project_id) {
            cache.last_used_project_id = cache.projects.first().map(|p| p.id.clone());
        }
        prune_local_ui_state(cache);
        cache.auth_expired = false;
    })
}

pub const MAX_STARRED_TASKS: usize = 3;

pub fn normalize_starred_task_ids(ids: Vec<String>) -> Vec<String> {
    let mut normalized: Vec<String> = Vec::new();
    for raw in ids {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !normalized.iter().any(|existing| existing == trimmed) {
            normalized.push(trimmed.to_string());
        }
    }
    if normalized.len() > MAX_STARRED_TASKS {
        let drop_count = normalized.len() - MAX_STARRED_TASKS;
        normalized.drain(..drop_count);
    }
    normalized
}

pub fn remap_starred_task_id(starred: &mut Vec<String>, temp_id: &str, real_id: &str) {
    let mut changed = false;
    for id in starred.iter_mut() {
        if id == temp_id {
            *id = real_id.to_string();
            changed = true;
        }
    }
    if changed {
        *starred = normalize_starred_task_ids(std::mem::take(starred));
    }
}

pub fn prune_starred_task_ids(starred: &mut Vec<String>, tasks: &[TaskItem]) {
    starred.retain(|id| tasks.iter().any(|t| t.id == *id && !t.completed));
}

pub fn clamp_card_layout(layout: CardLayout) -> CardLayout {
    CardLayout {
        col_span: layout.col_span.clamp(1, 2),
        row_span: layout.row_span.clamp(1, 2),
    }
}

fn is_top_level_task(task: &TaskItem, all_ids: &HashSet<&str>) -> bool {
    task.parent_id
        .as_deref()
        .is_none_or(|pid| !all_ids.contains(pid))
}

pub fn prune_local_ui_state(cache: &mut AppCache) {
    prune_starred_task_ids(&mut cache.starred_task_ids, &cache.tasks);

    let all_ids: HashSet<&str> = cache.tasks.iter().map(|t| t.id.as_str()).collect();
    let top_level_ids: HashSet<&str> = cache
        .tasks
        .iter()
        .filter(|t| is_top_level_task(t, &all_ids))
        .map(|t| t.id.as_str())
        .collect();
    let project_ids: HashSet<&str> = cache.projects.iter().map(|p| p.id.as_str()).collect();

    cache.card_layouts.retain(|tab_key, tab_map| {
        if tab_key != "all" && !project_ids.contains(tab_key.as_str()) {
            return false;
        }
        tab_map.retain(|task_id, _| top_level_ids.contains(task_id.as_str()));
        !tab_map.is_empty()
    });

    let mut seen = HashSet::new();
    cache
        .all_tab_order
        .retain(|id| top_level_ids.contains(id.as_str()) && seen.insert(id.clone()));

    prune_local_task_dates(cache);
}

/// Times and creation stamps exist nowhere else, so prune them more carefully than the rest:
/// never against an empty list, and not while a queued or failed op still names the task.
fn prune_local_task_dates(cache: &mut AppCache) {
    if cache.tasks.is_empty() {
        return;
    }
    let mut keep: HashSet<&str> = cache.tasks.iter().map(|t| t.id.as_str()).collect();
    let failed = cache.failed_ops.iter().map(|f| &f.op);
    for op in cache.offline_queue.iter().chain(failed) {
        keep.insert(match op {
            OfflineOp::CreateTask { temp_id, .. } => temp_id,
            OfflineOp::CompleteTask { task_id, .. }
            | OfflineOp::UncompleteTask { task_id, .. }
            | OfflineOp::DeleteTask { task_id, .. }
            | OfflineOp::UpdateTask { task_id, .. }
            | OfflineOp::MoveTask { task_id, .. } => task_id,
        });
    }
    cache.task_times.retain(|id, _| keep.contains(id.as_str()));
    cache.task_created.retain(|id, _| keep.contains(id.as_str()));
    cache.task_files.retain(|id, _| keep.contains(id.as_str()));
    cache.task_apps.retain(|id, _| keep.contains(id.as_str()));
    cache.task_folders.retain(|id, _| keep.contains(id.as_str()));
}

pub fn remap_local_ui_state_task_id(cache: &mut AppCache, old_id: &str, new_id: &str) {
    if old_id == new_id {
        return;
    }
    remap_starred_task_id(&mut cache.starred_task_ids, old_id, new_id);

    let maps = [&mut cache.task_times, &mut cache.task_created, &mut cache.task_files, &mut cache.task_folders];
    for map in maps {
        if let Some(value) = map.remove(old_id) {
            map.insert(new_id.to_string(), value);
        }
    }
    if let Some(app) = cache.task_apps.remove(old_id) {
        cache.task_apps.insert(new_id.to_string(), app);
    }

    for tab_map in cache.card_layouts.values_mut() {
        if let Some(layout) = tab_map.remove(old_id) {
            tab_map.entry(new_id.to_string()).or_insert(layout);
        }
    }

    let mut changed = false;
    for id in cache.all_tab_order.iter_mut() {
        if id == old_id {
            *id = new_id.to_string();
            changed = true;
        }
    }
    if changed {
        let mut seen = HashSet::new();
        cache.all_tab_order.retain(|id| seen.insert(id.clone()));
    }
}

pub fn carry_over_card_layout_on_category_move(
    cache: &mut AppCache,
    old_project_id: &str,
    new_project_id: &str,
    old_task_id: &str,
    new_task_id: &str,
) {
    if old_project_id == new_project_id {
        return;
    }
    let moved_layout = if let Some(old_tab) = cache.card_layouts.get_mut(old_project_id) {
        let removed = old_tab.remove(old_task_id);
        if old_tab.is_empty() {
            cache.card_layouts.remove(old_project_id);
        }
        removed
    } else {
        None
    };
    if let Some(layout) = moved_layout {
        cache
            .card_layouts
            .entry(new_project_id.to_string())
            .or_default()
            .entry(new_task_id.to_string())
            .or_insert(layout);
    }
}

fn is_valid_tab_key(cache: &AppCache, tab_key: &str) -> bool {
    !tab_key.is_empty() && (tab_key == "all" || cache.projects.iter().any(|p| p.id == tab_key))
}

pub fn set_card_layout_in_dir(
    dir: &Path,
    tab_key: String,
    task_id: String,
    layout: Option<CardLayout>,
) -> Result<AppCache, String> {
    let tab_key = tab_key.trim().to_string();
    let task_id = task_id.trim().to_string();
    try_update_cache_in_dir(dir, |cache| {
        if !is_valid_tab_key(cache, &tab_key) {
            return Err(format!("Invalid layout tab key: {tab_key}"));
        }
        if task_id.is_empty() {
            return Err("Invalid or non-top-level task for layout: ".to_string());
        }
        let Some(task) = cache.tasks.iter().find(|t| t.id == task_id) else {
            return Ok(());
        };
        let all_ids: HashSet<&str> = cache.tasks.iter().map(|t| t.id.as_str()).collect();
        if !is_top_level_task(task, &all_ids) {
            return Err(format!(
                "Invalid or non-top-level task for layout: {task_id}"
            ));
        }

        match layout {
            Some(next) => {
                cache
                    .card_layouts
                    .entry(tab_key)
                    .or_default()
                    .insert(task_id, clamp_card_layout(next));
            }
            None => {
                if let Some(tab_map) = cache.card_layouts.get_mut(&tab_key) {
                    tab_map.remove(&task_id);
                    if tab_map.is_empty() {
                        cache.card_layouts.remove(&tab_key);
                    }
                }
            }
        }
        Ok(())
    })
}

pub fn set_bento_layout_state_in_dir(
    dir: &Path,
    tab_key: Option<String>,
    card_layouts: Option<HashMap<String, CardLayout>>,
    all_tab_order: Option<Vec<String>>,
) -> Result<AppCache, String> {
    try_update_cache_in_dir(dir, |cache| {
        if let Some(layouts_map) = card_layouts {
            let key = tab_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "tabKey is required when updating cardLayouts".to_string())?
                .to_string();
            if !is_valid_tab_key(cache, &key) {
                return Err(format!("Invalid layout tab key: {key}"));
            }
            if layouts_map.is_empty() {
                cache.card_layouts.remove(&key);
            } else {
                let clamped: HashMap<String, CardLayout> = layouts_map
                    .into_iter()
                    .map(|(tid, layout)| (tid, clamp_card_layout(layout)))
                    .collect();
                cache.card_layouts.insert(key, clamped);
            }
        }
        if let Some(order) = all_tab_order {
            cache.all_tab_order = order;
        }
        prune_local_ui_state(cache);
        Ok(())
    })
}

pub fn set_starred_task_ids_in_dir(
    dir: &Path,
    task_ids: Vec<String>,
) -> Result<AppCache, String> {
    let normalized = normalize_starred_task_ids(task_ids);
    update_cache_in_dir(dir, |cache| {
        cache.starred_task_ids = normalized;
    })
}

fn is_valid_task_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 5
        && bytes[2] == b':'
        && [0, 1, 3, 4].iter().all(|&i| bytes[i].is_ascii_digit())
        && &value[..2] <= "23"
        && &value[3..] <= "59"
}

pub fn set_task_time_in_dir(
    dir: &Path,
    task_id: String,
    time: Option<String>,
) -> Result<AppCache, String> {
    if let Some(value) = time.as_deref() {
        if !is_valid_task_time(value) {
            return Err(format!("Invalid task time: {value}"));
        }
    }
    update_cache_in_dir(dir, |cache| match time {
        Some(value) => {
            cache.task_times.insert(task_id, value);
        }
        None => {
            cache.task_times.remove(&task_id);
        }
    })
}

pub fn set_task_file_in_dir(dir: &Path, task_id: String, file: String) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        cache.task_files.insert(task_id, file);
    })
}

pub fn set_task_folder_in_dir(dir: &Path, task_id: String, folder: String) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        cache.task_folders.insert(task_id, folder);
    })
}

pub fn set_task_app_in_dir(dir: &Path, task_id: String, app: AppLink) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        cache.task_apps.insert(task_id, app);
    })
}

pub fn clear_task_links_in_dir(dir: &Path, task_id: &str) -> Result<AppCache, String> {
    update_cache_in_dir(dir, |cache| {
        cache.task_files.remove(task_id);
        cache.task_apps.remove(task_id);
        cache.task_folders.remove(task_id);
    })
}

/// Gives every task without a creation stamp the value `now`. Ok(None) means nothing was written.
pub fn stamp_task_created_in_dir(dir: &Path, now: &str) -> Result<Option<AppCache>, String> {
    let _guard = CACHE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _file_lock = acquire_file_lock(dir, CACHE_LOCK_FILE_NAME)?;
    let mut cache = load_cache_from_dir(dir)?;
    let missing: Vec<String> = cache
        .tasks
        .iter()
        .filter(|t| !cache.task_created.contains_key(&t.id))
        .map(|t| t.id.clone())
        .collect();
    if missing.is_empty() {
        return Ok(None);
    }
    for id in missing {
        cache.task_created.insert(id, now.to_string());
    }
    write_cache_unlocked(dir, &cache)?;
    Ok(Some(cache))
}

pub fn clamp_notch_y_ratio(ratio: f64) -> f64 {
    if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

pub fn set_notch_y_ratio_in_dir(dir: &Path, ratio: f64) -> Result<AppCache, String> {
    let clamped = clamp_notch_y_ratio(ratio);
    update_cache_in_dir(dir, |cache| {
        cache.notch_y_ratio = Some(clamped);
    })
}

pub fn load_notch_y_ratio() -> f64 {
    app_data_dir()
        .and_then(|dir| load_cache_from_dir(&dir))
        .ok()
        .and_then(|cache| cache.notch_y_ratio)
        .map(clamp_notch_y_ratio)
        .unwrap_or(0.5)
}

pub fn save_notch_y_ratio(ratio: f64) -> Result<f64, String> {
    let clamped = clamp_notch_y_ratio(ratio);
    let dir = app_data_dir()?;
    set_notch_y_ratio_in_dir(&dir, clamped)?;
    Ok(clamped)
}

pub fn set_theme_mode_in_dir(dir: &Path, mode: &str) -> Result<AppCache, String> {
    let valid = crate::models::validate_theme_mode(mode)?;
    update_cache_in_dir(dir, |cache| {
        cache.theme_mode = valid.to_string();
    })
}

pub fn load_theme_mode() -> String {
    app_data_dir()
        .and_then(|dir| load_cache_from_dir(&dir))
        .map(|cache| crate::models::normalize_theme_mode(Some(&cache.theme_mode)).to_string())
        .unwrap_or_else(|_| crate::models::DEFAULT_THEME_MODE.to_string())
}

pub fn save_theme_mode(mode: &str) -> Result<&'static str, String> {
    let valid = crate::models::validate_theme_mode(mode)?;
    let dir = app_data_dir()?;
    set_theme_mode_in_dir(&dir, valid)?;
    Ok(valid)
}

pub fn resolve_data_dir_reveal_path(dir: &Path) -> PathBuf {
    let cache_file = dir.join(CACHE_FILE_NAME);
    if cache_file.exists() {
        cache_file
    } else {
        dir.to_path_buf()
    }
}

pub fn get_data_dir() -> Result<String, String> {
    let dir = app_data_dir()?;
    Ok(resolve_data_dir_reveal_path(&dir)
        .to_string_lossy()
        .into_owned())
}

pub fn load_cache() -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    load_cache_from_dir(&dir)
}

pub fn save_cache(cache: AppCache) -> Result<(), String> {
    let dir = app_data_dir()?;
    save_cache_to_dir(&dir, &cache)
}

pub fn set_project_color(project_id: String, color: Option<String>) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_project_color_in_dir(&dir, project_id, color)
}

pub fn set_starred_task_ids(task_ids: Vec<String>) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_starred_task_ids_in_dir(&dir, task_ids)
}

pub fn set_task_time(task_id: String, time: Option<String>) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_task_time_in_dir(&dir, task_id, time)
}

pub fn set_task_file(task_id: String, file: String) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_task_file_in_dir(&dir, task_id, file)
}

pub fn set_task_folder(task_id: String, folder: String) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_task_folder_in_dir(&dir, task_id, folder)
}

pub fn set_task_app(task_id: String, app: AppLink) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_task_app_in_dir(&dir, task_id, app)
}

pub fn clear_task_links(task_id: String) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    clear_task_links_in_dir(&dir, &task_id)
}

pub fn stamp_task_created(now: &str) -> Result<Option<AppCache>, String> {
    let dir = app_data_dir()?;
    stamp_task_created_in_dir(&dir, now)
}

pub fn set_card_layout(
    tab_key: String,
    task_id: String,
    layout: Option<CardLayout>,
) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_card_layout_in_dir(&dir, tab_key, task_id, layout)
}

pub fn set_bento_layout_state(
    tab_key: Option<String>,
    card_layouts: Option<HashMap<String, CardLayout>>,
    all_tab_order: Option<Vec<String>>,
) -> Result<AppCache, String> {
    let dir = app_data_dir()?;
    set_bento_layout_state_in_dir(&dir, tab_key, card_layouts, all_tab_order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Project, TaskItem};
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
                completed_at: None,
            }],
            expanded_projects: expanded,
            project_colors: HashMap::new(),
            last_used_project_id: Some("p1".to_string()),
            last_synced_at: Some("2026-11-28T10:00:00Z".to_string()),
            offline_queue: vec![],
            failed_ops: vec![],
            auth_expired: false,
            notch_y_ratio: None,
            starred_task_ids: vec![],
            task_times: HashMap::from([("t1".to_string(), "09:30".to_string())]),
            task_created: HashMap::from([("t1".to_string(), "2026-11-28T08:00".to_string())]),
            task_files: HashMap::from([("t1".to_string(), "Waduk Sari".to_string())]),
            task_folders: HashMap::from([("t1".to_string(), r"D:\RS TUV".to_string())]),
            task_apps: HashMap::from([(
                "t1".to_string(),
                AppLink {
                    key: "whatsapp.root.exe".to_string(),
                    name: "WhatsApp".to_string(),
                },
            )]),
            card_layouts: HashMap::new(),
            all_tab_order: vec![],
            theme_mode: crate::models::DEFAULT_THEME_MODE.to_string(),
            extra: Default::default(),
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
            None,
            None,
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
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::CompleteTask {
                    project_id: "p1".to_string(),
                    task_id: "remote-42".to_string(),
                },
            ]
        );
    }

    #[test]
    fn completing_offline_created_task_keeps_create_before_complete() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "temp-99".to_string(),
            "p1".to_string(),
            "Cek dimensi baut".to_string(),
            Some("2026-11-28".to_string()),
            None,
            None,
        );
        enqueue_complete(&mut queue, "p2".to_string(), "remote-7".to_string());

        enqueue_complete(&mut queue, "p1".to_string(), "temp-99".to_string());

        assert_eq!(
            queue,
            vec![
                OfflineOp::CreateTask {
                    temp_id: "temp-99".to_string(),
                    project_id: "p1".to_string(),
                    title: "Cek dimensi baut".to_string(),
                    due_date: Some("2026-11-28".to_string()),
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::CompleteTask {
                    project_id: "p2".to_string(),
                    task_id: "remote-7".to_string(),
                },
                OfflineOp::CompleteTask {
                    project_id: "p1".to_string(),
                    task_id: "temp-99".to_string(),
                },
            ]
        );
    }

    #[test]
    fn deleting_completed_offline_created_task_drops_create_and_complete() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "temp-77".to_string(),
            "p1".to_string(),
            "Dicentang lalu dihapus".to_string(),
            None,
            None,
            None,
        );
        enqueue_complete(&mut queue, "p1".to_string(), "temp-77".to_string());
        enqueue_delete(&mut queue, "p1".to_string(), "temp-77".to_string());
        assert_eq!(queue, vec![]);
    }

    #[test]
    fn deleting_offline_created_task_cancels_create_entry() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "temp-88".to_string(),
            "p1".to_string(),
            "Sketsa sementara".to_string(),
            Some("2026-11-28".to_string()),
            None,
            None,
        );
        enqueue_complete(&mut queue, "p2".to_string(), "remote-7".to_string());

        enqueue_delete(&mut queue, "p1".to_string(), "temp-88".to_string());
        assert_eq!(
            queue,
            vec![OfflineOp::CompleteTask {
                project_id: "p2".to_string(),
                task_id: "remote-7".to_string(),
            }]
        );

        enqueue_delete(&mut queue, "p2".to_string(), "remote-7".to_string());
        enqueue_delete(&mut queue, "p2".to_string(), "remote-7".to_string());
        assert_eq!(
            queue,
            vec![OfflineOp::DeleteTask {
                project_id: "p2".to_string(),
                task_id: "remote-7".to_string(),
            }]
        );
    }

    #[test]
    fn apply_pending_offline_ops_handles_create_complete_uncomplete_and_delete() {
        let mut tasks = vec![
            TaskItem {
                id: "t-keep".to_string(),
                project_id: "p1".to_string(),
                title: "Tetap ada".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
            TaskItem {
                id: "t-complete".to_string(),
                project_id: "p1".to_string(),
                title: "Selesai offline".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
            TaskItem {
                id: "t-sub-1".to_string(),
                project_id: "p1".to_string(),
                title: "Subtask selesai".to_string(),
                notes: None,
                due_date: None,
                parent_id: Some("t-keep".to_string()),
                completed: true,
                completed_at: Some("2026-11-28T10:00:00Z".to_string()),
            },
            TaskItem {
                id: "t-delete".to_string(),
                project_id: "p1".to_string(),
                title: "Hapus offline".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            },
            TaskItem {
                id: "t-delete-sub".to_string(),
                project_id: "p1".to_string(),
                title: "Subtask ikut terhapus".to_string(),
                notes: None,
                due_date: None,
                parent_id: Some("t-delete".to_string()),
                completed: false,
                completed_at: None,
            },
        ];

        let queue = vec![
            OfflineOp::CreateTask {
                temp_id: "offline-1".to_string(),
                project_id: "p1".to_string(),
                title: "Baru offline".to_string(),
                due_date: Some("2026-11-28".to_string()),
                notes: Some("Catatan offline".to_string()),
                parent_id: None,
            },
            OfflineOp::CreateTask {
                temp_id: "offline-sub-1".to_string(),
                project_id: "p1".to_string(),
                title: "Subtask offline".to_string(),
                due_date: None,
                notes: None,
                parent_id: Some("offline-1".to_string()),
            },
            OfflineOp::CompleteTask {
                project_id: "p1".to_string(),
                task_id: "t-complete".to_string(),
            },
            OfflineOp::UncompleteTask {
                project_id: "p1".to_string(),
                task_id: "t-sub-1".to_string(),
            },
            OfflineOp::DeleteTask {
                project_id: "p1".to_string(),
                task_id: "t-delete".to_string(),
            },
        ];

        apply_pending_offline_ops(&mut tasks, &queue);
        let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["t-keep", "t-complete", "t-sub-1", "offline-1", "offline-sub-1"]
        );
        let created = tasks.iter().find(|t| t.id == "offline-1").unwrap();
        assert_eq!(created.notes.as_deref(), Some("Catatan offline"));
        let created_sub = tasks.iter().find(|t| t.id == "offline-sub-1").unwrap();
        assert_eq!(created_sub.parent_id.as_deref(), Some("offline-1"));
        assert!(tasks.iter().find(|t| t.id == "t-complete").unwrap().completed);
        let sub = tasks.iter().find(|t| t.id == "t-sub-1").unwrap();
        assert!(!sub.completed);
        assert_eq!(sub.completed_at, None);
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
            None,
            None,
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
            completed_at: None,
        });
        cache.tasks.push(TaskItem {
            id: "remote-1".to_string(),
            project_id: "p1".to_string(),
            title: "Existing".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        });
        save_cache_to_dir(&dir, &cache).expect("save seed cache");

        assert!(has_pending_offline_create(&cache.offline_queue, "offline-1"));
        assert!(!has_pending_offline_create(&cache.offline_queue, "remote-1"));

        let untouched =
            cancel_offline_create_in_dir(&dir, "remote-1").expect("non-offline check");
        assert!(untouched.is_none());

        let updated = cancel_offline_create_in_dir(&dir, "offline-1")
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
            None,
            None,
        );
        enqueue_complete(&mut queue, "p1".to_string(), "remote-2".to_string());
        enqueue_create(
            &mut queue,
            "offline-3".to_string(),
            "p2".to_string(),
            "Third".to_string(),
            Some("2026-11-29".to_string()),
            None,
            None,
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
                    notes: None,
                    parent_id: None,
                },
            ]
        );
    }

    #[test]
    fn deleting_remote_parent_drops_queued_offline_child_creates() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "offline-sub-1".to_string(),
            "p1".to_string(),
            "Subtask offline".to_string(),
            None,
            None,
            Some("remote-parent-1".to_string()),
        );
        enqueue_create(
            &mut queue,
            "offline-other".to_string(),
            "p1".to_string(),
            "Tugas lain".to_string(),
            None,
            None,
            None,
        );

        enqueue_delete(&mut queue, "p1".to_string(), "remote-parent-1".to_string());

        assert_eq!(
            queue,
            vec![
                OfflineOp::CreateTask {
                    temp_id: "offline-other".to_string(),
                    project_id: "p1".to_string(),
                    title: "Tugas lain".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::DeleteTask {
                    project_id: "p1".to_string(),
                    task_id: "remote-parent-1".to_string(),
                },
            ]
        );
    }

    #[test]
    fn set_project_color_sets_updates_clears_and_preserves_other_data() {
        let dir = make_temp_dir("set_project_color");
        let mut expanded = HashMap::new();
        expanded.insert("p1".to_string(), false);
        let seed = AppCache {
            tasks: vec![TaskItem {
                id: "remote-1".to_string(),
                project_id: "p1".to_string(),
                title: "Keep me".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            expanded_projects: expanded,
            offline_queue: vec![OfflineOp::CompleteTask {
                project_id: "p1".to_string(),
                task_id: "remote-9".to_string(),
            }],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed cache");

        let set_res =
            set_project_color_in_dir(&dir, "p1".to_string(), Some("blue".to_string()))
                .expect("set color");
        assert_eq!(set_res.project_colors.get("p1").map(String::as_str), Some("blue"));
        assert_eq!(set_res.tasks, seed.tasks);
        assert_eq!(set_res.offline_queue, seed.offline_queue);
        assert_eq!(set_res.expanded_projects, seed.expanded_projects);

        let updated_res =
            set_project_color_in_dir(&dir, "p1".to_string(), Some("amber".to_string()))
                .expect("update color");
        assert_eq!(
            updated_res.project_colors.get("p1").map(String::as_str),
            Some("amber")
        );

        for preset in ["blue", "sage", "amber", "coral", "plum", "teal"] {
            let res = set_project_color_in_dir(&dir, "p1".to_string(), Some(preset.to_string()))
                .expect("set valid preset color");
            assert_eq!(res.project_colors.get("p1").map(String::as_str), Some(preset));
        }

        for rejected in ["#4ea8de", "#fff", "bad color!", "unknown"] {
            let invalid =
                set_project_color_in_dir(&dir, "p1".to_string(), Some(rejected.to_string()));
            assert!(invalid.is_err(), "expected {rejected} to be rejected");
        }

        let cleared_none =
            set_project_color_in_dir(&dir, "p1".to_string(), None).expect("clear with None");
        assert!(!cleared_none.project_colors.contains_key("p1"));
        assert_eq!(cleared_none.tasks, seed.tasks);
        assert_eq!(cleared_none.offline_queue, seed.offline_queue);

        set_project_color_in_dir(&dir, "p1".to_string(), Some("teal".to_string()))
            .expect("set teal");
        let cleared_empty =
            set_project_color_in_dir(&dir, "p1".to_string(), Some("   ".to_string()))
                .expect("clear with empty string");
        assert!(!cleared_empty.project_colors.contains_key("p1"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_cache_without_project_colors_loads_with_empty_map() {
        let dir = make_temp_dir("legacy_project_colors");
        let legacy_json = r#"{
            "projects": [{ "id": "p1", "title": "Utama" }],
            "tasks": [],
            "calendarEvents": [],
            "expandedProjects": { "p1": true },
            "lastUsedProjectId": "p1",
            "lastSyncedAt": "2026-11-28T10:00:00Z",
            "offlineQueue": [],
            "authExpired": false
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), legacy_json).expect("write legacy cache");

        let loaded = load_cache_from_dir(&dir).expect("load legacy cache");
        assert!(loaded.project_colors.is_empty());
        assert_eq!(loaded.projects.len(), 1);
        assert_eq!(loaded.projects[0].id, "p1");
        assert_eq!(loaded.expanded_projects.get("p1"), Some(&true));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_offline_create_task_without_notes_or_parent_loads_cleanly() {
        let dir = make_temp_dir("legacy_offline_create");
        let legacy_json = r#"{
            "projects": [],
            "tasks": [],
            "calendarEvents": [],
            "expandedProjects": {},
            "offlineQueue": [
                {
                    "type": "createTask",
                    "tempId": "offline-legacy-1",
                    "projectId": "p1",
                    "title": "Tugas lama",
                    "dueDate": "2026-11-28"
                }
            ],
            "authExpired": false
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), legacy_json).expect("write legacy cache");

        let loaded = load_cache_from_dir(&dir).expect("load legacy cache");
        assert_eq!(
            loaded.offline_queue,
            vec![OfflineOp::CreateTask {
                temp_id: "offline-legacy-1".to_string(),
                project_id: "p1".to_string(),
                title: "Tugas lama".to_string(),
                due_date: Some("2026-11-28".to_string()),
                notes: None,
                parent_id: None,
            }]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_task_offline_op_roundtrip_distinguishes_absent_null_and_value_due() {
        let dir = make_temp_dir("update_task_roundtrip");
        let cache = AppCache {
            offline_queue: vec![
                OfflineOp::UpdateTask {
                    project_id: "p1".to_string(),
                    task_id: "t1".to_string(),
                    title: Some("Judul baru".to_string()),
                    notes: None,
                    due: None,
                },
                OfflineOp::UpdateTask {
                    project_id: "p1".to_string(),
                    task_id: "t2".to_string(),
                    title: None,
                    notes: Some(String::new()),
                    due: Some(None),
                },
                OfflineOp::UpdateTask {
                    project_id: "p1".to_string(),
                    task_id: "t3".to_string(),
                    title: None,
                    notes: None,
                    due: Some(Some("2026-12-07".to_string())),
                },
            ],
            ..AppCache::default()
        };

        save_cache_to_dir(&dir, &cache).expect("save cache with update ops");
        let loaded = load_cache_from_dir(&dir).expect("reload cache");
        assert_eq!(loaded.offline_queue, cache.offline_queue);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remap_offline_op_ids_remaps_update_task_id() {
        let mut remap = HashMap::new();
        remap.insert("offline-1".to_string(), "remote-100".to_string());

        let op = OfflineOp::UpdateTask {
            project_id: "p1".to_string(),
            task_id: "offline-1".to_string(),
            title: Some("Edit offline".to_string()),
            notes: Some("Isi baru".to_string()),
            due: Some(Some("2026-12-01".to_string())),
        };
        let remapped = remap_offline_op_ids(&op, &remap);
        assert_eq!(
            remapped,
            OfflineOp::UpdateTask {
                project_id: "p1".to_string(),
                task_id: "remote-100".to_string(),
                title: Some("Edit offline".to_string()),
                notes: Some("Isi baru".to_string()),
                due: Some(Some("2026-12-01".to_string())),
            }
        );
    }

    #[test]
    fn enqueue_delete_and_cancel_offline_create_drop_queued_updates() {
        let mut queue = Vec::new();
        enqueue_create(
            &mut queue,
            "offline-1".to_string(),
            "p1".to_string(),
            "Draft".to_string(),
            None,
            None,
            None,
        );
        enqueue_update(
            &mut queue,
            "p1".to_string(),
            "offline-1".to_string(),
            Some("Draft revisi".to_string()),
            None,
            None,
        );
        enqueue_update(
            &mut queue,
            "p1".to_string(),
            "remote-2".to_string(),
            Some("Remote revisi".to_string()),
            None,
            None,
        );

        enqueue_delete(&mut queue, "p1".to_string(), "offline-1".to_string());
        assert_eq!(queue.len(), 1);
        assert!(matches!(
            &queue[0],
            OfflineOp::UpdateTask { task_id, .. } if task_id == "remote-2"
        ));

        enqueue_delete(&mut queue, "p1".to_string(), "remote-2".to_string());
        assert_eq!(
            queue,
            vec![OfflineOp::DeleteTask {
                project_id: "p1".to_string(),
                task_id: "remote-2".to_string(),
            }]
        );
    }

    #[test]
    fn apply_pending_offline_ops_applies_update_task_clearing_notes_and_due() {
        let mut tasks = vec![TaskItem {
            id: "t-1".to_string(),
            project_id: "p1".to_string(),
            title: "Catatan lama".to_string(),
            notes: Some("Isi catatan".to_string()),
            due_date: Some("2026-11-30".to_string()),
            parent_id: None,
            completed: false,
            completed_at: None,
        }];
        let queue = vec![
            OfflineOp::UpdateTask {
                project_id: "p1".to_string(),
                task_id: "t-1".to_string(),
                title: Some("Jadi To-Do".to_string()),
                notes: Some(String::new()),
                due: None,
            },
            OfflineOp::UpdateTask {
                project_id: "p1".to_string(),
                task_id: "t-1".to_string(),
                title: None,
                notes: None,
                due: Some(None),
            },
        ];

        apply_pending_offline_ops(&mut tasks, &queue);
        assert_eq!(tasks[0].title, "Jadi To-Do");
        assert_eq!(tasks[0].notes, None);
        assert_eq!(tasks[0].due_date, None);
    }

    #[test]
    fn legacy_cache_without_failed_ops_loads_cleanly() {
        let dir = make_temp_dir("legacy_failed_ops");
        let legacy_json = r#"{
            "projects": [{ "id": "p1", "title": "Utama" }],
            "tasks": [],
            "expandedProjects": {},
            "projectColors": {},
            "lastUsedProjectId": "p1",
            "lastSyncedAt": "2026-11-29T10:00:00Z",
            "offlineQueue": [],
            "authExpired": false
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), legacy_json).expect("write legacy cache");

        let loaded = load_cache_from_dir(&dir).expect("load legacy cache");
        assert!(loaded.failed_ops.is_empty());
        assert_eq!(loaded.projects.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_failed_ops_preserves_failed_create_and_update_on_synced_tasks() {
        let mut tasks = vec![TaskItem {
            id: "remote-1".to_string(),
            project_id: "p1".to_string(),
            title: "Server title".to_string(),
            notes: None,
            due_date: None,
            parent_id: None,
            completed: false,
            completed_at: None,
        }];
        let failed = vec![
            FailedOp {
                op: OfflineOp::CreateTask {
                    temp_id: "offline-bad-1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Gagal kirim".to_string(),
                    due_date: None,
                    notes: Some("Catatan lokal".to_string()),
                    parent_id: None,
                },
                reason: "Invalid value".to_string(),
                failed_at: "2026-11-30T03:00:00Z".to_string(),
            },
            FailedOp {
                op: OfflineOp::UpdateTask {
                    project_id: "p1".to_string(),
                    task_id: "remote-1".to_string(),
                    title: Some("Edit gagal".to_string()),
                    notes: None,
                    due: None,
                },
                reason: "Payload too large".to_string(),
                failed_at: "2026-11-30T03:01:00Z".to_string(),
            },
        ];

        apply_failed_ops(&mut tasks, &failed);
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].title, "Edit gagal");
        assert_eq!(tasks[1].id, "offline-bad-1");
        assert_eq!(tasks[1].notes.as_deref(), Some("Catatan lokal"));
    }

    #[test]
    fn requeue_and_discard_failed_ops_manage_queue_and_offline_tasks() {
        let dir = make_temp_dir("requeue_discard_failed");
        let seed = AppCache {
            tasks: vec![
                TaskItem {
                    id: "offline-fail-1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Gagal buat".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "remote-1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Edit gagal".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
            ],
            offline_queue: vec![OfflineOp::CompleteTask {
                project_id: "p1".to_string(),
                task_id: "remote-2".to_string(),
            }],
            failed_ops: vec![
                FailedOp {
                    op: OfflineOp::CreateTask {
                        temp_id: "offline-fail-1".to_string(),
                        project_id: "p1".to_string(),
                        title: "Gagal buat".to_string(),
                        due_date: None,
                        notes: None,
                        parent_id: None,
                    },
                    reason: "400".to_string(),
                    failed_at: "2026-11-30T03:00:00Z".to_string(),
                },
                FailedOp {
                    op: OfflineOp::UpdateTask {
                        project_id: "p1".to_string(),
                        task_id: "remote-1".to_string(),
                        title: Some("Edit gagal".to_string()),
                        notes: None,
                        due: None,
                    },
                    reason: "422".to_string(),
                    failed_at: "2026-11-30T03:01:00Z".to_string(),
                },
            ],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed");

        let requeued = requeue_failed_ops_in_dir(&dir).expect("requeue failed");
        assert!(requeued.failed_ops.is_empty());
        assert_eq!(requeued.offline_queue.len(), 3);
        assert!(matches!(
            &requeued.offline_queue[0],
            OfflineOp::CreateTask { temp_id, .. } if temp_id == "offline-fail-1"
        ));
        assert!(matches!(
            &requeued.offline_queue[1],
            OfflineOp::UpdateTask { task_id, .. } if task_id == "remote-1"
        ));
        assert!(matches!(
            &requeued.offline_queue[2],
            OfflineOp::CompleteTask { task_id, .. } if task_id == "remote-2"
        ));

        // Reset seed and verify discard removes failed_ops + offline-* local task, keeping remote-1.
        save_cache_to_dir(&dir, &seed).expect("save seed again");
        let discarded = discard_failed_ops_in_dir(&dir).expect("discard failed");
        assert!(discarded.failed_ops.is_empty());
        assert_eq!(discarded.tasks.len(), 1);
        assert_eq!(discarded.tasks[0].id, "remote-1");
        assert_eq!(discarded.offline_queue.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_notch_y_ratio_persists_clamped_value_and_legacy_cache_loads_none() {
        let dir = make_temp_dir("notch_y_ratio");
        let legacy_json = r#"{
            "projects": [{"id": "p1", "title": "Kerja"}],
            "tasks": [],
            "expandedProjects": {},
            "projectColors": {},
            "lastUsedProjectId": "p1",
            "lastSyncedAt": null,
            "offlineQueue": [],
            "failedOps": [],
            "authExpired": false
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), legacy_json).expect("write legacy cache");

        let loaded = load_cache_from_dir(&dir).expect("load legacy cache");
        assert_eq!(loaded.notch_y_ratio, None);

        let saved = set_notch_y_ratio_in_dir(&dir, 0.25).expect("save ratio");
        assert_eq!(saved.notch_y_ratio, Some(0.25));
        assert_eq!(saved.projects.len(), 1);
        assert_eq!(
            load_cache_from_dir(&dir).expect("reload ratio").notch_y_ratio,
            Some(0.25)
        );

        let clamped_low = set_notch_y_ratio_in_dir(&dir, -0.5).expect("clamp low");
        assert_eq!(clamped_low.notch_y_ratio, Some(0.0));

        let clamped_high = set_notch_y_ratio_in_dir(&dir, 1.8).expect("clamp high");
        assert_eq!(clamped_high.notch_y_ratio, Some(1.0));

        let clamped_nan = set_notch_y_ratio_in_dir(&dir, f64::NAN).expect("clamp nan");
        assert_eq!(clamped_nan.notch_y_ratio, Some(0.5));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_project_from_cache_cleans_all_project_references() {
        let dir = make_temp_dir("remove_project");
        let mut colors = HashMap::new();
        colors.insert("p1".to_string(), "blue".to_string());
        colors.insert("p2".to_string(), "sage".to_string());
        let mut expanded = HashMap::new();
        expanded.insert("p1".to_string(), true);
        expanded.insert("p2".to_string(), true);

        let seed = AppCache {
            projects: vec![
                Project {
                    id: "p1".to_string(),
                    title: "Hapus Ini".to_string(),
                },
                Project {
                    id: "p2".to_string(),
                    title: "Tetap Ada".to_string(),
                },
            ],
            tasks: vec![
                TaskItem {
                    id: "t1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Parent p1".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "t1a".to_string(),
                    project_id: "p1".to_string(),
                    title: "Subtask p1".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: Some("t1".to_string()),
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "t2".to_string(),
                    project_id: "p2".to_string(),
                    title: "Task p2".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
            ],
            expanded_projects: expanded,
            project_colors: colors,
            last_used_project_id: Some("p1".to_string()),
            offline_queue: vec![
                OfflineOp::CreateTask {
                    temp_id: "offline-1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Offline p1".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::CompleteTask {
                    project_id: "p2".to_string(),
                    task_id: "t2".to_string(),
                },
            ],
            failed_ops: vec![
                FailedOp {
                    op: OfflineOp::DeleteTask {
                        project_id: "p1".to_string(),
                        task_id: "t1".to_string(),
                    },
                    reason: "400".to_string(),
                    failed_at: "2026-11-30T04:00:00Z".to_string(),
                },
                FailedOp {
                    op: OfflineOp::UpdateTask {
                        project_id: "p2".to_string(),
                        task_id: "t2".to_string(),
                        title: Some("Update p2".to_string()),
                        notes: None,
                        due: None,
                    },
                    reason: "422".to_string(),
                    failed_at: "2026-11-30T04:01:00Z".to_string(),
                },
            ],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed");

        let updated = remove_project_from_cache_in_dir(&dir, "p1").expect("remove p1");
        assert_eq!(updated.projects.len(), 1);
        assert_eq!(updated.projects[0].id, "p2");
        assert_eq!(updated.tasks.len(), 1);
        assert_eq!(updated.tasks[0].id, "t2");
        assert!(!updated.project_colors.contains_key("p1"));
        assert_eq!(updated.project_colors.get("p2").map(String::as_str), Some("sage"));
        assert!(!updated.expanded_projects.contains_key("p1"));
        assert_eq!(updated.expanded_projects.get("p2"), Some(&true));
        assert_eq!(updated.offline_queue.len(), 1);
        assert!(matches!(
            &updated.offline_queue[0],
            OfflineOp::CompleteTask { project_id, .. } if project_id == "p2"
        ));
        assert_eq!(updated.failed_ops.len(), 1);
        assert!(matches!(
            &updated.failed_ops[0].op,
            OfflineOp::UpdateTask { project_id, .. } if project_id == "p2"
        ));
        assert_eq!(updated.last_used_project_id.as_deref(), Some("p2"));

        // Removing the last remaining project resets last_used_project_id to None.
        let empty = remove_project_from_cache_in_dir(&dir, "p2").expect("remove p2");
        assert!(empty.projects.is_empty());
        assert_eq!(empty.last_used_project_id, None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_data_dir_reveal_path_prefers_cache_file_when_present() {
        let dir = make_temp_dir("reveal_path");
        fs::create_dir_all(&dir).expect("create temp dir");
        assert_eq!(resolve_data_dir_reveal_path(&dir), dir);

        save_cache_to_dir(&dir, &AppCache::default()).expect("write cache");
        assert_eq!(
            resolve_data_dir_reveal_path(&dir),
            dir.join(CACHE_FILE_NAME)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_starred_task_ids_persists_dedups_and_caps_to_three() {
        let dir = make_temp_dir("starred_persist");
        let updated = set_starred_task_ids_in_dir(
            &dir,
            vec![
                " t1 ".to_string(),
                "".to_string(),
                "t2".to_string(),
                "t1".to_string(),
                "t3".to_string(),
                "t4".to_string(),
            ],
        )
        .expect("set starred ids");

        assert_eq!(updated.starred_task_ids, vec!["t2", "t3", "t4"]);

        let reloaded = load_cache_from_dir(&dir).expect("reload cache");
        assert_eq!(reloaded.starred_task_ids, vec!["t2", "t3", "t4"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remap_starred_task_id_swaps_temp_id_and_dedups() {
        let mut starred = vec![
            "t1".to_string(),
            "offline-1".to_string(),
            "t2".to_string(),
        ];
        remap_starred_task_id(&mut starred, "offline-1", "real-1");
        assert_eq!(starred, vec!["t1", "real-1", "t2"]);

        // If real_id already existed, remap deduplicates cleanly.
        let mut dup = vec!["real-1".to_string(), "offline-1".to_string()];
        remap_starred_task_id(&mut dup, "offline-1", "real-1");
        assert_eq!(dup, vec!["real-1"]);
    }

    #[test]
    fn prune_starred_task_ids_removes_completed_deleted_and_removed_project_tasks() {
        let dir = make_temp_dir("starred_prune");
        let seed = AppCache {
            projects: vec![
                Project {
                    id: "p1".to_string(),
                    title: "Kerja".to_string(),
                },
                Project {
                    id: "p2".to_string(),
                    title: "Pribadi".to_string(),
                },
            ],
            tasks: vec![
                TaskItem {
                    id: "t1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Aktif 1".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
                TaskItem {
                    id: "t2".to_string(),
                    project_id: "p1".to_string(),
                    title: "Selesai".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: true,
                    completed_at: Some("2026-12-01T00:00:00Z".to_string()),
                },
                TaskItem {
                    id: "t3".to_string(),
                    project_id: "p2".to_string(),
                    title: "Aktif 2".to_string(),
                    notes: None,
                    due_date: None,
                    parent_id: None,
                    completed: false,
                    completed_at: None,
                },
            ],
            starred_task_ids: vec![
                "t1".to_string(),
                "t2".to_string(),
                "missing".to_string(),
                "t3".to_string(),
            ],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed");

        let mut list = seed.starred_task_ids.clone();
        prune_starred_task_ids(&mut list, &seed.tasks);
        assert_eq!(list, vec!["t1", "t3"]);

        // Removing project p1 prunes t1 (and already-completed t2 / missing) while keeping t3.
        let after_project_del =
            remove_project_from_cache_in_dir(&dir, "p1").expect("remove project p1");
        assert_eq!(after_project_del.starred_task_ids, vec!["t3"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_offline_create_prunes_starred_task_id() {
        let dir = make_temp_dir("starred_cancel_offline");
        let seed = AppCache {
            tasks: vec![TaskItem {
                id: "offline-7".to_string(),
                project_id: "p1".to_string(),
                title: "Offline Star".to_string(),
                notes: None,
                due_date: None,
                parent_id: None,
                completed: false,
                completed_at: None,
            }],
            offline_queue: vec![OfflineOp::CreateTask {
                temp_id: "offline-7".to_string(),
                project_id: "p1".to_string(),
                title: "Offline Star".to_string(),
                due_date: None,
                notes: None,
                parent_id: None,
            }],
            starred_task_ids: vec!["offline-7".to_string()],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed");

        let updated = cancel_offline_create_in_dir(&dir, "offline-7")
            .expect("cancel offline create")
            .expect("cache updated");
        assert!(updated.starred_task_ids.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    fn make_test_task(id: &str, project_id: &str, parent_id: Option<&str>) -> TaskItem {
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
    fn move_task_offline_op_roundtrip_and_missing_id_deserialization() {
        let dir = make_temp_dir("move_task_roundtrip");
        let cache = AppCache {
            offline_queue: vec![
                OfflineOp::MoveTask {
                    id: "move-1".to_string(),
                    project_id: "p1".to_string(),
                    task_id: "t1".to_string(),
                    destination_project_id: Some("p2".to_string()),
                    previous_task_id: None,
                },
                OfflineOp::MoveTask {
                    id: "move-2".to_string(),
                    project_id: "p2".to_string(),
                    task_id: "t2".to_string(),
                    destination_project_id: None,
                    previous_task_id: Some("t1".to_string()),
                },
            ],
            ..AppCache::default()
        };

        save_cache_to_dir(&dir, &cache).expect("save cache with move ops");
        let loaded = load_cache_from_dir(&dir).expect("reload cache");
        assert_eq!(loaded.offline_queue, cache.offline_queue);

        let partial_json = r#"{
            "offlineQueue": [{
                "type": "moveTask",
                "projectId": "p1",
                "taskId": "t1",
                "destinationProjectId": "p2",
                "previousTaskId": "t0"
            }]
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), partial_json).expect("write partial json");
        let partial = load_cache_from_dir(&dir).expect("load partial move op");
        assert_eq!(
            partial.offline_queue,
            vec![OfflineOp::MoveTask {
                id: String::new(),
                project_id: "p1".to_string(),
                task_id: "t1".to_string(),
                destination_project_id: Some("p2".to_string()),
                previous_task_id: Some("t0".to_string()),
            }]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_pending_offline_ops_handles_same_list_reorder_and_cross_list_move() {
        let mut tasks = vec![
            make_test_task("p1-a", "p1", None),
            make_test_task("p1-a-sub", "p1", Some("p1-a")),
            make_test_task("p1-b", "p1", None),
            make_test_task("p1-c", "p1", None),
            make_test_task("p2-x", "p2", None),
            make_test_task("p2-y", "p2", None),
        ];

        let queue = vec![
            // Same-list reorder: move p1-c to the top of p1
            OfflineOp::MoveTask {
                id: "m1".to_string(),
                project_id: "p1".to_string(),
                task_id: "p1-c".to_string(),
                destination_project_id: None,
                previous_task_id: None,
            },
            // Cross-list move: move p1-a (with subtask p1-a-sub) to p2 after p2-x
            OfflineOp::MoveTask {
                id: "m2".to_string(),
                project_id: "p1".to_string(),
                task_id: "p1-a".to_string(),
                destination_project_id: Some("p2".to_string()),
                previous_task_id: Some("p2-x".to_string()),
            },
        ];

        apply_pending_offline_ops(&mut tasks, &queue);
        let summary: Vec<(&str, &str)> = tasks
            .iter()
            .map(|t| (t.id.as_str(), t.project_id.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("p1-c", "p1"),
                ("p1-b", "p1"),
                ("p2-x", "p2"),
                ("p1-a", "p2"),
                ("p1-a-sub", "p2"),
                ("p2-y", "p2"),
            ]
        );

        // Move into an empty project p3 and verify apply_failed_ops uses the same handler.
        let failed = vec![FailedOp {
            op: OfflineOp::MoveTask {
                id: "m3".to_string(),
                project_id: "p2".to_string(),
                task_id: "p2-y".to_string(),
                destination_project_id: Some("p3".to_string()),
                previous_task_id: None,
            },
            reason: "HTTP 400".to_string(),
            failed_at: "2026-12-01T00:00:00Z".to_string(),
        }];
        apply_failed_ops(&mut tasks, &failed);
        let moved_y = tasks.iter().find(|t| t.id == "p2-y").unwrap();
        assert_eq!(moved_y.project_id, "p3");
        assert_eq!(tasks.last().unwrap().id, "p2-y");
    }

    #[test]
    fn remap_offline_op_ids_remaps_both_task_id_and_previous_task_id_on_move_task() {
        let mut remap = HashMap::new();
        remap.insert("offline-1".to_string(), "real-1".to_string());
        remap.insert("offline-prev".to_string(), "real-prev".to_string());

        let op = OfflineOp::MoveTask {
            id: "move-1".to_string(),
            project_id: "p1".to_string(),
            task_id: "offline-1".to_string(),
            destination_project_id: Some("p2".to_string()),
            previous_task_id: Some("offline-prev".to_string()),
        };

        assert_eq!(
            remap_offline_op_ids(&op, &remap),
            OfflineOp::MoveTask {
                id: "move-1".to_string(),
                project_id: "p1".to_string(),
                task_id: "real-1".to_string(),
                destination_project_id: Some("p2".to_string()),
                previous_task_id: Some("real-prev".to_string()),
            }
        );
    }

    #[test]
    fn enqueue_delete_and_cancel_offline_create_clean_up_move_tasks_and_previous_refs() {
        let mut queue = Vec::new();
        enqueue_move(
            &mut queue,
            "m1".to_string(),
            "p1".to_string(),
            "remote-1".to_string(),
            Some("p2".to_string()),
            None,
        );
        enqueue_move(
            &mut queue,
            "m2".to_string(),
            "p2".to_string(),
            "remote-2".to_string(),
            None,
            Some("remote-1".to_string()),
        );

        // Deleting remote-1 drops its cross-list move, targets server project p1, and clears previous_task_id on remote-2.
        enqueue_delete(&mut queue, "p2".to_string(), "remote-1".to_string());
        assert_eq!(
            queue,
            vec![
                OfflineOp::MoveTask {
                    id: "m2".to_string(),
                    project_id: "p2".to_string(),
                    task_id: "remote-2".to_string(),
                    destination_project_id: None,
                    previous_task_id: None,
                },
                OfflineOp::DeleteTask {
                    project_id: "p1".to_string(),
                    task_id: "remote-1".to_string(),
                },
            ]
        );

        // Cancelling an offline-created task drops its MoveTask and clears previous_task_id refs on other MoveTasks.
        let dir = make_temp_dir("cancel_move_refs");
        let seed = AppCache {
            projects: vec![
                Project {
                    id: "p1".to_string(),
                    title: "Satu".to_string(),
                },
                Project {
                    id: "p2".to_string(),
                    title: "Dua".to_string(),
                },
            ],
            tasks: vec![
                make_test_task("offline-1", "p2", None),
                make_test_task("remote-2", "p2", None),
            ],
            offline_queue: vec![
                OfflineOp::CreateTask {
                    temp_id: "offline-1".to_string(),
                    project_id: "p1".to_string(),
                    title: "Draft".to_string(),
                    due_date: None,
                    notes: None,
                    parent_id: None,
                },
                OfflineOp::MoveTask {
                    id: "m-off".to_string(),
                    project_id: "p1".to_string(),
                    task_id: "offline-1".to_string(),
                    destination_project_id: Some("p2".to_string()),
                    previous_task_id: None,
                },
                OfflineOp::MoveTask {
                    id: "m-rem".to_string(),
                    project_id: "p2".to_string(),
                    task_id: "remote-2".to_string(),
                    destination_project_id: None,
                    previous_task_id: Some("offline-1".to_string()),
                },
            ],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed");

        let cancelled = cancel_offline_create_in_dir(&dir, "offline-1")
            .expect("cancel offline create")
            .expect("cache updated");
        assert_eq!(
            cancelled.offline_queue,
            vec![OfflineOp::MoveTask {
                id: "m-rem".to_string(),
                project_id: "p2".to_string(),
                task_id: "remote-2".to_string(),
                destination_project_id: None,
                previous_task_id: None,
            }]
        );

        // Removing project p2 also removes queued MoveTasks referencing p2 as source or destination.
        let mut proj_seed = cancelled.clone();
        proj_seed.offline_queue.push(OfflineOp::MoveTask {
            id: "m-to-p2".to_string(),
            project_id: "p1".to_string(),
            task_id: "remote-9".to_string(),
            destination_project_id: Some("p2".to_string()),
            previous_task_id: None,
        });
        save_cache_to_dir(&dir, &proj_seed).expect("save proj seed");
        let after_proj_del =
            remove_project_from_cache_in_dir(&dir, "p2").expect("remove project p2");
        assert!(after_proj_del.offline_queue.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn card_layouts_and_all_tab_order_backward_compatible_deserialization() {
        let dir = make_temp_dir("bento_compat");
        let legacy_json = r#"{
            "projects": [{ "id": "p1", "title": "Kerja" }],
            "tasks": [],
            "expandedProjects": {},
            "projectColors": {},
            "offlineQueue": [],
            "authExpired": false
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), legacy_json).expect("write legacy cache");

        let loaded = load_cache_from_dir(&dir).expect("load legacy cache");
        assert!(loaded.card_layouts.is_empty());
        assert!(loaded.all_tab_order.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_local_ui_state_preserves_completed_and_cleans_missing_subtasks_and_projects() {
        let dir = make_temp_dir("prune_local_ui_state");
        let mut t_done = make_test_task("t-done", "p1", None);
        t_done.completed = true;
        t_done.completed_at = Some("2026-12-01T00:00:00Z".to_string());

        let mut cache = AppCache {
            projects: vec![
                Project {
                    id: "p1".to_string(),
                    title: "Kerja".to_string(),
                },
                Project {
                    id: "p2".to_string(),
                    title: "Pribadi".to_string(),
                },
            ],
            tasks: vec![
                make_test_task("t1", "p1", None),
                make_test_task("t1-sub", "p1", Some("t1")),
                make_test_task("t-orphan", "p1", Some("missing-parent")),
                t_done,
                make_test_task("t2", "p2", None),
            ],
            starred_task_ids: vec!["t1".to_string(), "t-done".to_string(), "missing".to_string()],
            card_layouts: HashMap::from([
                (
                    "all".to_string(),
                    HashMap::from([
                        ("t1".to_string(), CardLayout { col_span: 2, row_span: 1 }),
                        ("t-done".to_string(), CardLayout { col_span: 1, row_span: 2 }),
                        ("t-orphan".to_string(), CardLayout { col_span: 2, row_span: 1 }),
                        ("t1-sub".to_string(), CardLayout { col_span: 2, row_span: 2 }),
                        ("missing".to_string(), CardLayout { col_span: 2, row_span: 1 }),
                    ]),
                ),
                (
                    "p1".to_string(),
                    HashMap::from([
                        ("t1".to_string(), CardLayout { col_span: 1, row_span: 2 }),
                        ("t-done".to_string(), CardLayout { col_span: 2, row_span: 2 }),
                    ]),
                ),
                (
                    "p2".to_string(),
                    HashMap::from([("missing-only".to_string(), CardLayout { col_span: 2, row_span: 1 })]),
                ),
                (
                    "deleted-proj".to_string(),
                    HashMap::from([("t2".to_string(), CardLayout { col_span: 2, row_span: 1 })]),
                ),
            ]),
            all_tab_order: vec![
                "t-done".to_string(),
                "missing".to_string(),
                "t1".to_string(),
                "t1-sub".to_string(),
                "t-orphan".to_string(),
                "t1".to_string(),
                "t2".to_string(),
            ],
            ..AppCache::default()
        };

        prune_local_ui_state(&mut cache);

        assert_eq!(cache.starred_task_ids, vec!["t1"]);
        assert_eq!(
            cache.all_tab_order,
            vec!["t-done", "t1", "t-orphan", "t2"]
        );
        assert_eq!(cache.card_layouts.len(), 2);
        assert!(cache.card_layouts["all"].contains_key("t1"));
        assert!(cache.card_layouts["all"].contains_key("t-done"));
        assert!(cache.card_layouts["all"].contains_key("t-orphan"));
        assert!(!cache.card_layouts["all"].contains_key("t1-sub"));
        assert!(!cache.card_layouts["all"].contains_key("missing"));
        assert!(cache.card_layouts["p1"].contains_key("t-done"));
        assert!(!cache.card_layouts.contains_key("p2"));
        assert!(!cache.card_layouts.contains_key("deleted-proj"));

        // Deleting project p1 via remove_project_from_cache_in_dir drops card_layouts["p1"] and p1 tasks.
        save_cache_to_dir(&dir, &cache).expect("save cache");
        let after_del = remove_project_from_cache_in_dir(&dir, "p1").expect("remove p1");
        assert!(!after_del.card_layouts.contains_key("p1"));
        assert_eq!(after_del.all_tab_order, vec!["t2"]);
        assert!(!after_del.card_layouts.contains_key("all"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remap_local_ui_state_task_id_updates_all_tabs_and_dedups_preserving_first() {
        let mut cache = AppCache {
            starred_task_ids: vec!["real-1".to_string(), "offline-1".to_string()],
            card_layouts: HashMap::from([
                (
                    "all".to_string(),
                    HashMap::from([
                        ("offline-1".to_string(), CardLayout { col_span: 2, row_span: 2 }),
                    ]),
                ),
                (
                    "p1".to_string(),
                    HashMap::from([
                        ("offline-1".to_string(), CardLayout { col_span: 1, row_span: 2 }),
                        ("real-1".to_string(), CardLayout { col_span: 2, row_span: 1 }),
                    ]),
                ),
            ]),
            all_tab_order: vec![
                "t0".to_string(),
                "real-1".to_string(),
                "offline-1".to_string(),
                "t2".to_string(),
            ],
            ..AppCache::default()
        };

        remap_local_ui_state_task_id(&mut cache, "offline-1", "real-1");

        assert_eq!(cache.starred_task_ids, vec!["real-1"]);
        assert_eq!(
            cache.card_layouts["all"].get("real-1"),
            Some(&CardLayout { col_span: 2, row_span: 2 })
        );
        assert!(!cache.card_layouts["all"].contains_key("offline-1"));
        // Existing real-1 layout wins over offline-1 when both exist.
        assert_eq!(
            cache.card_layouts["p1"].get("real-1"),
            Some(&CardLayout { col_span: 2, row_span: 1 })
        );
        assert!(!cache.card_layouts["p1"].contains_key("offline-1"));
        assert_eq!(cache.all_tab_order, vec!["t0", "real-1", "t2"]);
    }

    #[test]
    fn carry_over_card_layout_on_category_move_transfers_without_overwriting() {
        let mut cache = AppCache {
            card_layouts: HashMap::from([
                (
                    "all".to_string(),
                    HashMap::from([("t1".to_string(), CardLayout { col_span: 2, row_span: 1 })]),
                ),
                (
                    "p1".to_string(),
                    HashMap::from([("t1".to_string(), CardLayout { col_span: 1, row_span: 2 })]),
                ),
            ]),
            ..AppCache::default()
        };

        carry_over_card_layout_on_category_move(&mut cache, "p1", "p2", "t1", "t1-new");
        assert!(!cache.card_layouts.contains_key("p1"));
        assert_eq!(
            cache.card_layouts["p2"].get("t1-new"),
            Some(&CardLayout { col_span: 1, row_span: 2 })
        );
        assert_eq!(
            cache.card_layouts["all"].get("t1"),
            Some(&CardLayout { col_span: 2, row_span: 1 })
        );
    }

    #[test]
    fn set_card_layout_and_set_bento_layout_state_clamp_validate_and_reset() {
        let dir = make_temp_dir("bento_commands");
        let seed = AppCache {
            projects: vec![Project {
                id: "p1".to_string(),
                title: "Kerja".to_string(),
            }],
            tasks: vec![
                make_test_task("t1", "p1", None),
                make_test_task("t2", "p1", None),
                make_test_task("t1-sub", "p1", Some("t1")),
                make_test_task("t-orphan", "p1", Some("deleted-parent")),
            ],
            ..AppCache::default()
        };
        save_cache_to_dir(&dir, &seed).expect("save seed");

        // Validation errors on invalid tab_key, empty task_id, or non-orphan subtask.
        assert!(set_card_layout_in_dir(
            &dir,
            "unknown-proj".to_string(),
            "t1".to_string(),
            Some(CardLayout { col_span: 2, row_span: 1 }),
        )
        .is_err());
        assert!(set_card_layout_in_dir(
            &dir,
            "all".to_string(),
            "t1-sub".to_string(),
            Some(CardLayout { col_span: 2, row_span: 1 }),
        )
        .is_err());

        // Missing task_id is a no-op Ok (e.g. deleted or remapped during concurrent sync).
        let noop_missing = set_card_layout_in_dir(
            &dir,
            "all".to_string(),
            "deleted-during-sync".to_string(),
            Some(CardLayout { col_span: 2, row_span: 1 }),
        )
        .expect("missing task should no-op");
        assert!(!noop_missing.card_layouts.contains_key("all"));

        // Orphan subtasks behave as top-level cards for layout persistence.
        let orphan_updated = set_card_layout_in_dir(
            &dir,
            "all".to_string(),
            "t-orphan".to_string(),
            Some(CardLayout { col_span: 2, row_span: 1 }),
        )
        .expect("set orphan layout");
        assert_eq!(
            orphan_updated.card_layouts["all"].get("t-orphan"),
            Some(&CardLayout { col_span: 2, row_span: 1 })
        );
        set_card_layout_in_dir(&dir, "all".to_string(), "t-orphan".to_string(), None)
            .expect("clear orphan layout");

        // Clamps out-of-range spans to 1..=2.
        let updated = set_card_layout_in_dir(
            &dir,
            "all".to_string(),
            "t1".to_string(),
            Some(CardLayout { col_span: 5, row_span: 0 }),
        )
        .expect("set clamped layout");
        assert_eq!(
            updated.card_layouts["all"].get("t1"),
            Some(&CardLayout { col_span: 2, row_span: 1 })
        );

        // Removing layout via None drops empty tab map.
        let cleared_one = set_card_layout_in_dir(&dir, "all".to_string(), "t1".to_string(), None)
            .expect("clear layout");
        assert!(!cleared_one.card_layouts.contains_key("all"));

        // set_bento_layout_state updates order and per-tab map, then resets tab cleanly.
        let state_updated = set_bento_layout_state_in_dir(
            &dir,
            Some("all".to_string()),
            Some(HashMap::from([
                ("t1".to_string(), CardLayout { col_span: 9, row_span: 3 }),
                ("missing".to_string(), CardLayout { col_span: 1, row_span: 1 }),
            ])),
            Some(vec!["t2".to_string(), "t1".to_string(), "t2".to_string()]),
        )
        .expect("set bento state");
        assert_eq!(
            state_updated.card_layouts["all"].get("t1"),
            Some(&CardLayout { col_span: 2, row_span: 2 })
        );
        assert!(!state_updated.card_layouts["all"].contains_key("missing"));
        assert_eq!(state_updated.all_tab_order, vec!["t2", "t1"]);

        let reset_all = set_bento_layout_state_in_dir(
            &dir,
            Some("all".to_string()),
            Some(HashMap::new()),
            Some(vec![]),
        )
        .expect("reset all tab");
        assert!(!reset_all.card_layouts.contains_key("all"));
        assert!(reset_all.all_tab_order.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_cache_is_backed_up_before_returning_default() {
        let dir = make_temp_dir("corrupt_cache_backup");
        fs::create_dir_all(&dir).expect("create temp dir");
        fs::write(dir.join(CACHE_FILE_NAME), "{rusak").expect("write corrupt cache");

        let cache = load_cache_from_dir(&dir).expect("load corrupt cache");
        assert_eq!(cache, AppCache::default());

        let backup = fs::read_dir(&dir)
            .expect("read temp dir")
            .filter_map(|entry| entry.ok())
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("cache.json.corrupt-")
            })
            .expect("corrupt cache backup file should exist");
        assert_eq!(
            fs::read_to_string(backup.path()).expect("read backup"),
            "{rusak"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_theme_mode_validates_persists_and_legacy_cache_defaults_to_system() {
        let dir = make_temp_dir("theme_mode");
        let legacy_json = r#"{
            "projects": [{"id": "p1", "title": "Kerja"}],
            "tasks": [],
            "expandedProjects": {},
            "projectColors": {},
            "offlineQueue": [],
            "authExpired": false
        }"#;
        fs::write(dir.join(CACHE_FILE_NAME), legacy_json).expect("write legacy cache");

        let loaded = load_cache_from_dir(&dir).expect("load legacy cache");
        assert_eq!(loaded.theme_mode, "system");

        for mode in ["light", "dark", "system"] {
            let saved = set_theme_mode_in_dir(&dir, mode).expect("save valid theme mode");
            assert_eq!(saved.theme_mode, mode);
            assert_eq!(saved.projects.len(), 1);
            assert_eq!(
                load_cache_from_dir(&dir).expect("reload cache").theme_mode,
                mode
            );
        }

        set_theme_mode_in_dir(&dir, "dark").expect("set dark");
        for rejected in ["", "auto", "DARK", " light "] {
            assert!(set_theme_mode_in_dir(&dir, rejected).is_err());
        }
        assert_eq!(
            load_cache_from_dir(&dir)
                .expect("reload after rejected")
                .theme_mode,
            "dark"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_task_time_sets_clears_and_rejects_invalid_values() {
        let dir = make_temp_dir("task_time");
        for ok in ["00:00", "09:05", "23:59"] {
            let cache = set_task_time_in_dir(&dir, "t1".to_string(), Some(ok.to_string()))
                .expect("valid time");
            assert_eq!(cache.task_times["t1"], ok);
        }
        for bad in ["24:00", "12:60", "9:05", "09.05", "09:5", "ab:cd", "", " 09:05", "1é:00"] {
            assert!(
                set_task_time_in_dir(&dir, "t1".to_string(), Some(bad.to_string())).is_err(),
                "{bad:?} must be rejected"
            );
        }
        assert_eq!(load_cache_from_dir(&dir).expect("reload").task_times["t1"], "23:59");
        let cleared = set_task_time_in_dir(&dir, "t1".to_string(), None).expect("clear");
        assert!(cleared.task_times.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stamp_task_created_adds_only_missing_entries() {
        let dir = make_temp_dir("stamp_created");
        assert!(stamp_task_created_in_dir(&dir, "2026-12-23T10:00")
            .expect("empty cache")
            .is_none());
        assert!(!dir.join(CACHE_FILE_NAME).exists());

        let mut seed = AppCache {
            tasks: vec![make_test_task("t1", "p1", None), make_test_task("t2", "p1", None)],
            ..AppCache::default()
        };
        seed.task_created
            .insert("t1".to_string(), "2026-12-01T08:00".to_string());
        save_cache_to_dir(&dir, &seed).expect("save seed");

        let cache = stamp_task_created_in_dir(&dir, "2026-12-23T10:00")
            .expect("stamp")
            .expect("one missing");
        assert_eq!(cache.task_created["t1"], "2026-12-01T08:00");
        assert_eq!(cache.task_created["t2"], "2026-12-23T10:00");
        assert_eq!(load_cache_from_dir(&dir).expect("reload"), cache);
        assert!(stamp_task_created_in_dir(&dir, "2026-12-24T10:00")
            .expect("nothing left")
            .is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn task_times_prune_keeps_completed_subtasks_and_pending_ops_and_ignores_empty_list() {
        let mut done = make_test_task("done", "p1", None);
        done.completed = true;
        let ids = ["done", "sub", "deleting", "gone"];
        let map: HashMap<String, String> = ids
            .iter()
            .map(|id| (id.to_string(), "09:00".to_string()))
            .collect();
        let mut cache = AppCache {
            tasks: vec![done, make_test_task("sub", "p1", Some("done"))],
            offline_queue: vec![OfflineOp::DeleteTask {
                project_id: "p1".to_string(),
                task_id: "deleting".to_string(),
            }],
            task_times: map.clone(),
            task_created: map.clone(),
            task_files: map.clone(),
            ..AppCache::default()
        };
        prune_local_ui_state(&mut cache);
        for pruned in [&cache.task_times, &cache.task_created, &cache.task_files] {
            assert_eq!(pruned.len(), 3);
            assert!(!pruned.contains_key("gone"));
        }

        cache.tasks.clear();
        cache.offline_queue.clear();
        prune_local_ui_state(&mut cache);
        assert_eq!(cache.task_times.len(), 3);
        assert_eq!(cache.task_created.len(), 3);
    }

    #[test]
    fn legacy_cache_without_task_times_loads_with_empty_maps() {
        let dir = make_temp_dir("legacy_task_times");
        let mut value = serde_json::to_value(AppCache::default()).expect("serialize");
        let object = value.as_object_mut().expect("object");
        assert!(object.remove("taskTimes").is_some());
        assert!(object.remove("taskCreated").is_some());
        fs::write(dir.join(CACHE_FILE_NAME), value.to_string()).expect("write legacy");
        let cache = load_cache_from_dir(&dir).expect("load legacy");
        assert!(cache.task_times.is_empty());
        assert!(cache.task_created.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_cache_without_task_apps_keeps_file_links() {
        let dir = make_temp_dir("legacy_task_apps");
        let seed = AppCache {
            task_files: HashMap::from([("t1".to_string(), "Waduk Sari".to_string())]),
            ..AppCache::default()
        };
        let mut value = serde_json::to_value(seed).expect("serialize");
        let object = value.as_object_mut().expect("object");
        assert!(object.remove("taskApps").is_some());
        fs::write(dir.join(CACHE_FILE_NAME), value.to_string()).expect("write legacy");
        let cache = load_cache_from_dir(&dir).expect("load legacy");
        assert!(cache.task_apps.is_empty());
        assert_eq!(cache.task_files["t1"], "Waduk Sari");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn task_apps_are_pruned_like_task_files() {
        let app = AppLink {
            key: "whatsapp.root.exe".to_string(),
            name: "WhatsApp".to_string(),
        };
        let mut cache = AppCache {
            tasks: vec![make_test_task("keep", "p1", None)],
            offline_queue: vec![OfflineOp::DeleteTask {
                project_id: "p1".to_string(),
                task_id: "queued".to_string(),
            }],
            task_apps: HashMap::from([
                ("keep".to_string(), app.clone()),
                ("queued".to_string(), app.clone()),
                ("gone".to_string(), app),
            ]),
            ..AppCache::default()
        };
        prune_local_ui_state(&mut cache);
        assert_eq!(cache.task_apps.len(), 2);
        assert!(cache.task_apps.contains_key("keep"));
        assert!(cache.task_apps.contains_key("queued"));
        assert!(!cache.task_apps.contains_key("gone"));

        cache.tasks.clear();
        cache.offline_queue.clear();
        prune_local_ui_state(&mut cache);
        assert_eq!(cache.task_apps.len(), 2);
    }

    #[test]
    fn task_apps_follow_a_new_task_id() {
        let app = AppLink {
            key: "whatsapp.root.exe".to_string(),
            name: "WhatsApp".to_string(),
        };
        let mut cache = AppCache {
            task_files: HashMap::from([("offline-1".to_string(), "Denah.dwg".to_string())]),
            task_apps: HashMap::from([("offline-1".to_string(), app.clone())]),
            ..AppCache::default()
        };
        remap_local_ui_state_task_id(&mut cache, "offline-1", "real-1");
        assert!(!cache.task_files.contains_key("offline-1"));
        assert!(!cache.task_apps.contains_key("offline-1"));
        assert_eq!(cache.task_files["real-1"], "Denah.dwg");
        assert_eq!(cache.task_apps["real-1"], app);
    }

    #[test]
    fn linking_replaces_only_the_same_kind() {
        let dir = make_temp_dir("replace_same_kind");
        let first_app = AppLink {
            key: "whatsapp.root.exe".to_string(),
            name: "WhatsApp".to_string(),
        };
        let second_app = AppLink {
            key: "notepad.exe".to_string(),
            name: "Notepad".to_string(),
        };
        set_task_file_in_dir(&dir, "t1".to_string(), "Denah.dwg".to_string()).expect("set file");
        set_task_app_in_dir(&dir, "t1".to_string(), first_app).expect("set first app");
        let cache = set_task_app_in_dir(&dir, "t1".to_string(), second_app.clone())
            .expect("set second app");
        assert_eq!(cache.task_files["t1"], "Denah.dwg");
        assert_eq!(cache.task_apps["t1"], second_app);
        let reloaded = load_cache_from_dir(&dir).expect("reload");
        assert_eq!(reloaded.task_files["t1"], "Denah.dwg");
        assert_eq!(reloaded.task_apps["t1"], second_app);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_task_links_removes_file_and_app_of_one_task() {
        let dir = make_temp_dir("clear_task_links");
        let app = AppLink {
            key: "whatsapp.root.exe".to_string(),
            name: "WhatsApp".to_string(),
        };
        for id in ["t1", "t2"] {
            set_task_file_in_dir(&dir, id.to_string(), format!("{id}.dwg")).expect("set file");
            set_task_app_in_dir(&dir, id.to_string(), app.clone()).expect("set app");
        }
        let cache = clear_task_links_in_dir(&dir, "t1").expect("clear t1");
        assert!(!cache.task_files.contains_key("t1"));
        assert!(!cache.task_apps.contains_key("t1"));
        assert_eq!(cache.task_files["t2"], "t2.dwg");
        assert_eq!(cache.task_apps["t2"], app);

        let cleared_again = clear_task_links_in_dir(&dir, "t1").expect("second clear ok");
        assert!(!cleared_again.task_files.contains_key("t1"));
        assert!(!cleared_again.task_apps.contains_key("t1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_folders_are_stored_apart_from_file_links() {
        let dir = make_temp_dir("task_folders");
        // a cache from before the field still loads with its old links
        let seed = AppCache {
            task_files: HashMap::from([("offline-1".to_string(), "Waduk Sari".to_string())]),
            ..AppCache::default()
        };
        let mut value = serde_json::to_value(seed).expect("serialize");
        assert!(value.as_object_mut().expect("object").remove("taskFolders").is_some());
        fs::write(dir.join(CACHE_FILE_NAME), value.to_string()).expect("write legacy");
        assert!(load_cache_from_dir(&dir).expect("load legacy").task_folders.is_empty());

        let mut cache = set_task_folder_in_dir(&dir, "offline-1".to_string(), r"D:\RS TUV".to_string()).expect("set");
        assert_eq!(cache.task_files["offline-1"], "Waduk Sari");
        remap_local_ui_state_task_id(&mut cache, "offline-1", "real-1");
        assert_eq!(cache.task_folders["real-1"], r"D:\RS TUV");
        assert!(!cache.task_folders.contains_key("offline-1"));

        cache.tasks = vec![make_test_task("other", "p1", None)];
        prune_local_ui_state(&mut cache);
        assert!(cache.task_folders.is_empty());

        let cleared = clear_task_links_in_dir(&dir, "offline-1").expect("clear");
        assert!(cleared.task_folders.is_empty() && cleared.task_files.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
