use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use see_core::google_api::{self, UpdateTaskPatch};
use see_core::google_auth;
use see_core::models::{CardLayout, AppCache};
use see_core::storage;
use windows::core::{w, PCWSTR};
use crate::features::NewTask;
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
}

pub struct Update {
    /// Quick-add text that could not be written.
    pub rejected: Option<String>,
    /// A delete that did not happen: show the task again.
    pub unhide: Option<String>,
    pub cache: Option<AppCache>,
    pub status: String,
    pub needs_login: bool,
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

    let mut last_cache = storage::load_cache().ok();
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
                    title,
                    None,
                    None,
                    Some(parent_id),
                ));
                if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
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
                let patch = UpdateTaskPatch {
                    title: None,
                    notes: None,
                    due: Some(due),
                };
                let res = rt.block_on(google_api::update_task(project_id, task_id, patch));
                if !handle_write_result(res, &mut last_cache, &mut needs_login, &send) {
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
                        .send(Update { rejected: None, unhide: Some(task_id), cache: None, status: status.into(), needs_login })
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
                    if let Ok(c) = storage::set_card_layout(tab, task_id, layout) {
                        last_cache = Some(c);
                    }
                }
            }
            Ok(Cmd::SetTheme(mode)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) && storage::save_theme_mode(&mode).is_ok() {
                    if let Some(c) = last_cache.as_mut() {
                        c.theme_mode = mode;
                    }
                }
            }
            Ok(Cmd::SetOrder(order)) => {
                if guard_old_app(&mut last_cache, &mut needs_login, &send) {
                    if let Ok(c) = storage::set_bento_layout_state(None, None, Some(order)) {
                        last_cache = Some(c);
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
        last_cache.clone(),
        format_status(false, true, false, false, 0, 0),
        *needs_login,
    ) {
        return false;
    }
    match rt.block_on(google_api::sync_google_data(false)) {
        Ok(cache) => {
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
            send(last_cache.clone(), status, *needs_login)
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
    use super::format_status;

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
