use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use see_core::google_api::{self, UpdateTaskPatch};
use see_core::google_auth;
use see_core::models::{AppCache, CardLayout, TaskItem, WriteResult};
use see_core::storage;
use windows::core::{w, PCWSTR};
use crate::features::{Link, NewTask};
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const SYNC_INTERVAL: Duration = Duration::from_secs(150);
const OLD_APP_EXE: &str = "see-task-reminder.exe";
pub const OLD_APP_STATUS: &str = "App lama aktif: hanya baca";

pub enum Cmd {
    Sync,
    /// Lock/sleep: stop the periodic sync.
    Pause,
    /// Unlock/wake: sync again.
    Resume,
    Login,
    SetDone {
        project_id: String,
        task_id: String,
        done: bool,
    },
    Edit {
        project_id: String,
        task_id: String,
        title: Option<String>,
        notes: Option<String>,
    },
    AddSubtask {
        project_id: String,
        parent_id: String,
        title: String,
    },
    SetDue {
        project_id: String,
        task_id: String,
        due: Option<String>,
    },
    Delete {
        project_id: String,
        task_id: String,
    },
    Create(NewTask),
    /// Local UI state only (never sent to Google).
    SetLayout { tab: String, task_id: String, layout: Option<CardLayout> },
    SetOrder(Vec<String>),
    SetTheme(String),
    SetStarred(Vec<String>),
    /// Reminder time of one task, kept on this laptop only.
    SetTime { task_id: String, time: Option<String> },
    /// Link a task to a file or app, or remove its links.
    SetLink { task_id: String, link: Link },
    SetNotchY(f64),
    ClearCompleted,
    RetryFailed,
    DiscardFailed,
    Move {
        project_id: String,
        task_id: String,
        to_project: String,
    },
    CreateProject(String),
    DeleteProject(String),
    RenameProject { project_id: String, title: String },
    SetProjectColor { project_id: String, color: String },
}

pub struct Update {
    /// Quick-add text that could not be written.
    pub rejected: Option<String>,
    /// A delete that did not happen: show the task again.
    pub unhide: Option<String>,
    pub cache: Option<AppCache>,
    pub status: String,
    pub needs_login: bool,
    /// Only a marker: the sync after start or wake has ended, the list is as fresh as it gets.
    pub settled: bool,
}

/// The handle lets quit wait for a queued write: drop every `Sender` first.
pub fn start(notify: impl Fn() + Send + 'static) -> (Sender<Cmd>, Receiver<Update>, JoinHandle<()>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (upd_tx, upd_rx) = mpsc::channel();

    let worker = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("tokio current_thread runtime");

        worker_loop(&rt, cmd_rx, upd_tx, notify);
    });

    (cmd_tx, upd_rx, worker)
}

fn worker_loop(
    rt: &tokio::runtime::Runtime,
    cmd_rx: Receiver<Cmd>,
    upd_tx: Sender<Update>,
    notify: impl Fn(),
) {
    let send_update =
        |cache: Option<AppCache>, status: String, needs_login: bool, rejected: Option<String>| -> bool {
            if upd_tx
                .send(Update {
                    rejected,
                    unhide: None,
                    cache,
                    status,
                    needs_login,
                    settled: false,
                })
                .is_err()
            {
                return false;
            }
            notify();
            true
        };
    let send = |cache: Option<AppCache>, status: String, needs_login: bool| -> bool {
        send_update(cache, status, needs_login, None)
    };

    let settled = || {
        let marker = Update { rejected: None, unhide: None, cache: None, status: String::new(), needs_login: false, settled: true };
        let sent = upd_tx.send(marker).is_ok();
        notify();
        sent
    };

    let mut last_cache = storage::load_cache().ok();
    if !is_old_app_running() {
        last_cache = stamp_created(true).or(last_cache);
    }
    let mut needs_login = compute_needs_login(last_cache.as_ref());
    let init_status = if is_old_app_running() {
        OLD_APP_STATUS.to_string()
    } else {
        format_status(
            needs_login,
            false,
            false,
            false,
            queue_len(last_cache.as_ref()),
            failed_len(last_cache.as_ref()),
        )
    };
    if !send(last_cache.clone(), init_status, needs_login) {
        return;
    }

    if !needs_login {
        if !run_sync(rt, &mut last_cache, &mut needs_login, &send) {
            return;
        }
    }
    if !settled() {
        return;
    }

    let mut paused = false;
    loop {
        match cmd_rx.recv_timeout(SYNC_INTERVAL) {
            Ok(Cmd::Sync) => {
                if !run_sync(rt, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
            }
            Ok(Cmd::Pause) => paused = true,
            Ok(Cmd::Resume) => {
                paused = false;
                if !needs_login && !run_sync(rt, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
                if !settled() {
                    return;
                }
            }
            Ok(Cmd::Login) => {
                if !run_login(rt, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
            }
            Ok(Cmd::SetDone {
                project_id,
                task_id,
                done,
            }) => {
                if !guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    continue;
                }
                let res = rt.block_on(async {
                    if done {
                        google_api::complete_task(project_id, task_id).await
                    } else {
                        google_api::uncomplete_task(project_id, task_id).await
                    }
                });
                if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
            }
            Ok(Cmd::Edit {
                project_id,
                task_id,
                title,
                notes,
            }) => {
                if !guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    continue;
                }
                let patch = UpdateTaskPatch {
                    title,
                    notes,
                    due: None,
                };
                let res = rt.block_on(google_api::update_task(project_id, task_id, patch));
                if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
            }
            Ok(Cmd::AddSubtask {
                project_id,
                parent_id,
                title,
            }) => {
                if !guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    continue;
                }
                let res = rt.block_on(google_api::create_task(
                    project_id,
                    title.clone(),
                    None,
                    None,
                    Some(parent_id),
                ));
                if res.is_err() {
                    needs_login = compute_needs_login(last_cache.as_ref());
                    if !send_update(last_cache.clone(), "Gagal tambah subtask".into(), needs_login, None) {
                        return;
                    }
                } else if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
            }
            Ok(Cmd::SetDue {
                project_id,
                task_id,
                due,
            }) => {
                if !guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    continue;
                }
                let cleared = due.is_none();
                let patch = UpdateTaskPatch {
                    title: None,
                    notes: None,
                    due: Some(due),
                };
                let mut time_failed = false;
                let res = rt.block_on(google_api::update_task(project_id, task_id.clone(), patch)).map(|mut wr| {
                    // a time means nothing without a date, and goes only once the date is saved or queued
                    if cleared {
                        match storage::set_task_time(task_id, None) {
                            Ok(c) => wr.cache = c,
                            Err(_) => time_failed = true,
                        }
                    }
                    wr
                });
                if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
                if time_failed && !send(last_cache.clone(), "Gagal simpan jam".into(), needs_login) {
                    return;
                }
            }
            Ok(Cmd::Delete {
                project_id,
                task_id,
            }) => {
                let failed = if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::delete_task(project_id, task_id.clone()));
                    let failed = res.is_err();
                    if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
                        // quitting: the UI is gone but the write is done
                        return;
                    }
                    failed
                } else {
                    true
                };
                if failed {
                    let status = if is_old_app_running() { OLD_APP_STATUS } else { "Gagal hapus" };
                    if upd_tx
                        .send(Update { rejected: None, unhide: Some(task_id), cache: None, status: status.into(), needs_login, settled: false })
                        .is_err()
                    {
                        return;
                    }
                    notify();
                }
            }
            Ok(Cmd::Create(task)) => {
                if is_old_app_running() {
                    if let Ok(c) = storage::load_cache() {
                        last_cache = Some(c);
                    }
                    needs_login = compute_needs_login(last_cache.as_ref());
                    if !send_update(
                        last_cache.clone(),
                        OLD_APP_STATUS.to_string(),
                        needs_login,
                        Some(task.raw),
                    ) {
                        return;
                    }
                    continue;
                }
                // Snapshot IDs right before create so we can identify the new parent (real or offline temp).
                let prev_ids: std::collections::HashSet<String> = storage::load_cache()
                    .ok()
                    .or_else(|| last_cache.clone())
                    .map(|c| c.tasks.into_iter().map(|t| t.id).collect())
                    .unwrap_or_default();
                let res = rt.block_on(google_api::create_task(
                    task.project_id.clone(),
                    task.title,
                    task.due,
                    task.notes,
                    None,
                ));
                match res {
                    Ok(wr) => {
                        let parent_id = wr
                            .cache
                            .tasks
                            .iter()
                            .rev()
                            .find(|t| !prev_ids.contains(&t.id))
                            .map(|t| t.id.clone());
                        if !handle_write_result(Ok(wr), &mut last_cache, &mut needs_login, &send) {
                            return;
                        }
                        // the time and the moment of creation only exist on this laptop
                        let mut time_failed = false;
                        let timed = match (&parent_id, task.time) {
                            (Some(pid), Some(time)) => storage::set_task_time(pid.clone(), Some(time)).map_err(|_| time_failed = true).ok(),
                            _ => None,
                        };
                        let mut file_failed = false;
                        let filed = match (&parent_id, task.file) {
                            (Some(pid), Some(link)) => store_link(pid.clone(), link).map_err(|_| file_failed = true).ok(),
                            _ => None,
                        };
                        // the later write holds both
                        if let Some(c) = stamp_created(false).or(filed).or(timed) {
                            let status = format_status(needs_login, false, false, false, queue_len(Some(&c)), failed_len(Some(&c)));
                            last_cache = Some(c);
                            if !send(last_cache.clone(), status, needs_login) {
                                return;
                            }
                        }
                        if time_failed && !send(last_cache.clone(), "Gagal simpan jam".into(), needs_login) {
                            return;
                        }
                        if file_failed && !send(last_cache.clone(), "Gagal simpan tautan file".into(), needs_login) {
                            return;
                        }
                        if let Some(pid) = parent_id.clone().filter(|_| task.starred) {
                            // newest star wins; the store keeps three
                            if let Ok(c) = storage::load_cache() {
                                let mut ids = c.starred_task_ids;
                                ids.retain(|id| *id != pid);
                                ids.push(pid);
                                let drop = ids.len().saturating_sub(3);
                                ids.drain(..drop);
                                if let Ok(c) = storage::set_starred_task_ids(ids) {
                                    let status = format_status(needs_login, false, false, false, queue_len(Some(&c)), failed_len(Some(&c)));
                                    last_cache = Some(c);
                                    if !send(last_cache.clone(), status, needs_login) {
                                        return;
                                    }
                                }
                            }
                        }
                        if let Some(pid) = parent_id {
                            for sub in task.subtasks {
                                let sub_res = rt.block_on(google_api::create_task(
                                    task.project_id.clone(),
                                    sub,
                                    None,
                                    None,
                                    Some(pid.clone()),
                                ));
                                if !handle_write_result(
                                    sub_res,
                                    &mut last_cache,
                                    &mut needs_login,
                                    &send,
                                ) {
                                    return;
                                }
                            }
                        }
                    }
                    Err(_) => {
                        needs_login = compute_needs_login(last_cache.as_ref());
                        let status = format_status(
                            needs_login,
                            false,
                            false,
                            true,
                            queue_len(last_cache.as_ref()),
                            failed_len(last_cache.as_ref()),
                        );
                        if !send_update(last_cache.clone(), status, needs_login, Some(task.raw)) {
                            return;
                        }
                    }
                }
            }
            Ok(Cmd::SetLayout { tab, task_id, layout }) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = storage::set_card_layout(tab, task_id, layout).map(local);
                    if !report(res, "Gagal simpan ukuran", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::SetNotchY(ratio)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) && storage::save_notch_y_ratio(ratio).is_ok() {
                    if let Some(c) = last_cache.as_mut() {
                        c.notch_y_ratio = Some(ratio);
                    }
                }
            }
            Ok(Cmd::SetTheme(mode)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = storage::save_theme_mode(&mode).and_then(|_| {
                        if let Some(c) = last_cache.as_mut() {
                            c.theme_mode = mode;
                            Ok(local(c.clone()))
                        } else {
                            storage::load_cache().map(local)
                        }
                    });
                    if !report(res, "Gagal simpan tema", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::SetOrder(order)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = storage::set_bento_layout_state(None, None, Some(order)).map(local);
                    if !report(res, "Gagal simpan urutan", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::SetStarred(ids)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = storage::set_starred_task_ids(ids).map(local);
                    if !report(res, "Gagal simpan fokus", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::SetTime { task_id, time }) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = storage::set_task_time(task_id, time).map(local);
                    if !report(res, "Gagal simpan jam", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::SetLink { task_id, link }) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = store_link(task_id, link).map(local);
                    if !report(res, "Gagal simpan tautan", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::SetProjectColor { project_id, color }) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = storage::set_project_color(project_id, Some(color)).map(local);
                    if !report(res, "Gagal simpan warna", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::ClearCompleted) => {
                let cache = storage::load_cache().ok().or_else(|| last_cache.clone());
                let targets = cache.map_or_else(Vec::new, |c| completed_to_clear(&c.tasks));
                for (project_id, task_id) in targets {
                    // the old app may be started while the batch runs
                    if !guard_old_app(&mut last_cache, &mut needs_login, &send) {
                        break;
                    }
                    let res = rt.block_on(google_api::delete_task(project_id, task_id));
                    let failed = res.is_err();
                    if !report(res, "Gagal bersihkan", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                    if failed {
                        break;
                    }
                }
            }
            Ok(Cmd::RetryFailed) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::retry_failed_ops()).map(local);
                    if !report(res, "Gagal coba lagi", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::DiscardFailed) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::discard_failed_ops()).map(local);
                    if !report(res, "Gagal buang antrean", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::Move { project_id, task_id, to_project }) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::move_task(project_id, task_id, Some(to_project), None));
                    if !report(res, "Gagal pindah", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::CreateProject(title)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::create_project(title)).map(local);
                    if !report(res, "Gagal buat kategori", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::RenameProject { project_id, title }) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::rename_project(project_id, title)).map(local);
                    if !report(res, "Gagal ganti nama", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Ok(Cmd::DeleteProject(project_id)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    let res = rt.block_on(google_api::delete_project(project_id)).map(local);
                    if !report(res, "Gagal hapus kategori", &mut last_cache, &mut needs_login, &send) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if !paused && !needs_login && !run_sync(rt, &mut last_cache, &mut needs_login, &send) {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Returns `true` when it is safe to write. If the old app is running, reloads
/// cache read-only, notifies the UI, and returns `false`.
fn guard_old_app(
    last_cache: &mut Option<AppCache>,
    needs_login: &mut bool,
    send: &impl Fn(Option<AppCache>, String, bool) -> bool,
) -> bool {
    if !is_old_app_running() {
        return true;
    }
    if let Ok(c) = storage::load_cache() {
        *last_cache = Some(c);
    }
    *needs_login = compute_needs_login(last_cache.as_ref());
    let _ = send(last_cache.clone(), OLD_APP_STATUS.to_string(), *needs_login);
    false
}

fn run_sync(
    rt: &tokio::runtime::Runtime,
    last_cache: &mut Option<AppCache>,
    needs_login: &mut bool,
    send: &impl Fn(Option<AppCache>, String, bool) -> bool,
) -> bool {
    if !guard_old_app(last_cache, needs_login, send) {
        return true;
    }
    if !send(
        None,
        format_status(false, true, false, false, 0, 0),
        *needs_login,
    ) {
        return false;
    }
    match rt.block_on(google_api::sync_google_data(false)) {
        Ok(cache) => {
            let cache = stamp_created(true).unwrap_or(cache);
            *needs_login = compute_needs_login(Some(&cache));
            let status = format_status(
                *needs_login,
                false,
                false,
                false,
                cache.offline_queue.len(),
                cache.failed_ops.len(),
            );
            *last_cache = Some(cache.clone());
            send(Some(cache), status, *needs_login)
        }
        Err(_) => {
            *needs_login = compute_needs_login(last_cache.as_ref());
            let status = format_status(
                *needs_login,
                false,
                false,
                true,
                queue_len(last_cache.as_ref()),
                failed_len(last_cache.as_ref()),
            );
            send(None, status, *needs_login)
        }
    }
}

fn run_login(
    rt: &tokio::runtime::Runtime,
    last_cache: &mut Option<AppCache>,
    needs_login: &mut bool,
    send: &impl Fn(Option<AppCache>, String, bool) -> bool,
) -> bool {
    if !guard_old_app(last_cache, needs_login, send) {
        return true;
    }
    match rt.block_on(google_auth::google_login(open_url_shell)) {
        Ok(auth) => {
            *needs_login = !auth.has_tokens || auth.auth_expired;
            if *needs_login {
                send(
                    last_cache.clone(),
                    format_status(true, false, false, false, 0, 0),
                    true,
                )
            } else {
                run_sync(rt, last_cache, needs_login, send)
            }
        }
        Err(_) => {
            *needs_login = compute_needs_login(last_cache.as_ref());
            let status = if *needs_login {
                format_status(true, false, false, false, 0, 0)
            } else {
                "Gagal masuk".to_string()
            };
            send(last_cache.clone(), status, *needs_login)
        }
    }
}

fn handle_write_result(
    res: Result<see_core::models::WriteResult, String>,
    last_cache: &mut Option<AppCache>,
    needs_login: &mut bool,
    send: &impl Fn(Option<AppCache>, String, bool) -> bool,
) -> bool {
    match res {
        Ok(wr) => {
            *needs_login = compute_needs_login(Some(&wr.cache));
            let status = format_status(
                *needs_login,
                false,
                wr.queued_offline,
                false,
                wr.cache.offline_queue.len(),
                wr.cache.failed_ops.len(),
            );
            *last_cache = Some(wr.cache.clone());
            send(Some(wr.cache), status, *needs_login)
        }
        Err(_) => {
            *needs_login = compute_needs_login(last_cache.as_ref());
            let status = format_status(
                *needs_login,
                false,
                false,
                true,
                queue_len(last_cache.as_ref()),
                failed_len(last_cache.as_ref()),
            );
            send(last_cache.clone(), status, *needs_login)
        }
    }
}

/// Note when tasks were first seen here: reminders depend on it. `Some` = the cache changed.
/// `found` = the tasks were not made just now, so on the first time ever they count as old.
fn stamp_created(found: bool) -> Option<AppCache> {
    let known = storage::load_cache().ok()?;
    let when = if found && known.task_created.is_empty() {
        "2000-01-01T00:00".to_owned()
    } else {
        chrono::Local::now().format("%Y-%m-%dT%H:%M").to_string()
    };
    storage::stamp_task_created(&when).ok().flatten()
}

/// Core calls that return only the cache never queue offline.
fn local(cache: AppCache) -> WriteResult {
    WriteResult { cache, queued_offline: false }
}

/// Like `handle_write_result`, but a failure names the action that failed.
fn report(
    res: Result<WriteResult, String>,
    failed: &str,
    last_cache: &mut Option<AppCache>,
    needs_login: &mut bool,
    send: &impl Fn(Option<AppCache>, String, bool) -> bool,
) -> bool {
    if res.is_ok() {
        return handle_write_result(res, last_cache, needs_login, send);
    }
    // a failed call may still have changed the cache on disk
    if let Ok(c) = storage::load_cache() {
        *last_cache = Some(c);
    }
    *needs_login = compute_needs_login(last_cache.as_ref());
    send(last_cache.clone(), failed.to_string(), *needs_login)
}

/// "Bersihkan Semua" as in the webview: completed top-level (or orphaned) tasks. Unlike it,
/// a parent with an unfinished subtask is kept, because deleting it deletes the subtask too.
fn completed_to_clear(tasks: &[TaskItem]) -> Vec<(String, String)> {
    let ids: std::collections::HashSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    tasks
        .iter()
        .filter(|t| t.completed && t.parent_id.as_deref().map_or(true, |p| !ids.contains(p)))
        .filter(|t| !tasks.iter().any(|c| !c.completed && c.parent_id.as_ref() == Some(&t.id)))
        .map(|t| (t.project_id.clone(), t.id.clone()))
        .collect()
}

#[derive(Debug, PartialEq)]
enum Target<'a> {
    Web(&'a str),
    File(String),
}

fn store_link(task_id: String, link: Link) -> Result<AppCache, String> {
    match link {
        Link::File(file) => storage::set_task_file(task_id, file),
        Link::Folder(folder) => storage::set_task_folder(task_id, folder),
        Link::App(app) => storage::set_task_app(task_id, app),
        Link::Clear => storage::clear_task_links(task_id),
    }
}

/// Note text can come from outside: only web links and existing, non-executable local files.
fn open_target(url: &str) -> Option<Target<'_>> {
    const BLOCKED: [&str; 10] = ["exe", "bat", "cmd", "ps1", "vbs", "js", "lnk", "msi", "scr", "com"];
    if url.chars().any(char::is_control) {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(Target::Web(url));
    }
    // drive letter only: a UNC path would contact a remote server just by being checked
    let b = url.as_bytes();
    if !(b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
        || url.contains('"')
    {
        return None;
    }
    // Windows ignores trailing dots and spaces, so "a.exe." is still an exe
    let ext = lower.trim_end_matches(['.', ' ']).rsplit('.').next().unwrap_or("");
    if BLOCKED.contains(&ext) || !std::path::Path::new(url).exists() {
        return None;
    }
    Some(Target::File(url.replace('/', "\\")))
}

/// Web links open in the browser; files are only shown in Explorer (as the webview does).
/// Show one of the app's own folders (never a path that came from note text).
pub fn open_folder(dir: &std::path::Path) {
    let path: Vec<u16> = dir.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the path is null-terminated and outlives the call.
    unsafe {
        ShellExecuteW(None, w!("explore"), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

pub fn open_url(url: &str) {
    let _ = match open_target(url) {
        Some(Target::Web(u)) => open_url_shell(u),
        Some(Target::File(path)) => {
            let args: Vec<u16> = format!("/select,\"{path}\"").encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                ShellExecuteW(None, w!("open"), w!("explorer.exe"), PCWSTR(args.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL);
            }
            Ok(())
        }
        None => Ok(()),
    };
}

fn compute_needs_login(cache: Option<&AppCache>) -> bool {
    let cache_expired = cache.is_some_and(|c| c.auth_expired);
    match google_auth::get_auth_status() {
        Ok(s) => !s.has_tokens || s.auth_expired || cache_expired,
        Err(_) => cache.map_or(true, |c| c.auth_expired),
    }
}

fn queue_len(cache: Option<&AppCache>) -> usize {
    cache.map_or(0, |c| c.offline_queue.len())
}

fn failed_len(cache: Option<&AppCache>) -> usize {
    cache.map_or(0, |c| c.failed_ops.len())
}

fn format_status(
    needs_login: bool,
    syncing: bool,
    offline: bool,
    sync_failed: bool,
    queue_len: usize,
    failed_len: usize,
) -> String {
    if needs_login {
        return "Klik untuk masuk".into();
    }
    if syncing {
        return "Menyinkron…".into();
    }
    if offline {
        return if queue_len > 0 {
            format!("Offline · {queue_len} antre")
        } else {
            "Offline".into()
        };
    }
    if sync_failed {
        return if queue_len > 0 {
            format!("Gagal sinkron · {queue_len} antre")
        } else {
            "Gagal sinkron".into()
        };
    }
    if queue_len > 0 {
        return if failed_len > 0 {
            format!("{queue_len} antre · {failed_len} gagal")
        } else {
            format!("Offline · {queue_len} antre")
        };
    }
    if failed_len > 0 {
        return format!("{failed_len} gagal");
    }
    "Tersinkron".into()
}

/// Checks whether the legacy app (`see-task-reminder.exe`) is running.
/// It shares the data folder and does not honour our locks.
fn is_old_app_running() -> bool {
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case(OLD_APP_EXE) {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }

        let _ = CloseHandle(snapshot);
        found
    }
}

fn open_url_shell(url: &str) -> Result<(), String> {
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(format!("Gagal membuka browser (kode {})", res.0 as isize));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{completed_to_clear, format_status, open_target, Target};
    use see_core::models::TaskItem;

    #[test]
    fn open_target_filter() {
        assert_eq!(open_target("https://a.id/x.exe"), Some(Target::Web("https://a.id/x.exe")));
        assert_eq!(open_target("HTTP://a.id"), Some(Target::Web("HTTP://a.id")));
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "\\Cargo.toml");
        assert_eq!(open_target(file), Some(Target::File(file.replace('/', "\\"))));
        let exe = std::env::current_exe().unwrap().display().to_string();
        for bad in [
            exe.as_str(),
            &format!("{exe}."),
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "ms-settings:display",
            "\\\\server\\share\\a.txt",
            "C:\\tidak\\ada.txt",
            "Cargo.toml",
            "",
        ] {
            assert_eq!(open_target(bad), None, "{bad}");
        }
    }

    #[test]
    fn clear_completed_selection() {
        let task = |id: &str, parent: Option<&str>, completed: bool| TaskItem {
            id: id.into(),
            project_id: "p".into(),
            title: String::new(),
            notes: None,
            due_date: None,
            parent_id: parent.map(Into::into),
            completed,
            completed_at: None,
        };
        let tasks = [
            task("done", None, true),
            task("done-child", Some("done"), true),
            task("open", None, false),
            task("done-under-open", Some("open"), true),
            task("done-with-open-child", None, true),
            task("open-child", Some("done-with-open-child"), false),
            task("orphan", Some("gone"), true),
        ];
        let ids: Vec<String> = completed_to_clear(&tasks).into_iter().map(|(_, id)| id).collect();
        assert_eq!(ids, ["done", "orphan"]);
    }

    #[test]
    fn status_labels() {
        assert_eq!(format_status(false, false, false, false, 0, 0), "Tersinkron");
        assert_eq!(
            format_status(false, true, false, false, 2, 1),
            "Menyinkron…"
        );
        assert_eq!(
            format_status(true, true, true, true, 3, 2),
            "Klik untuk masuk"
        );
        assert_eq!(
            format_status(false, false, true, false, 2, 0),
            "Offline · 2 antre"
        );
        assert_eq!(format_status(false, false, true, false, 0, 0), "Offline");
        assert_eq!(
            format_status(false, false, false, true, 0, 0),
            "Gagal sinkron"
        );
        assert_eq!(
            format_status(false, false, false, true, 3, 0),
            "Gagal sinkron · 3 antre"
        );
        assert_eq!(
            format_status(false, false, false, false, 2, 0),
            "Offline · 2 antre"
        );
        assert_eq!(
            format_status(false, false, false, false, 2, 1),
            "2 antre · 1 gagal"
        );
        assert_eq!(format_status(false, false, false, false, 0, 1), "1 gagal");
    }
}
