mod google_api;
mod google_auth;
mod models;
mod power_watch;
mod storage;
mod window_ctrl;

#[tauri::command]
fn ping() -> &'static str {
    "pong"
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                let _ = window_ctrl::set_sidebar_open(app, true, true);
            }))
            .plugin(tauri_plugin_global_shortcut::Builder::new().build())
            .plugin(tauri_plugin_updater::Builder::new().build())
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                None,
            ));
    }

    builder
        .manage(window_ctrl::WindowCtrlState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            window_ctrl::setup(app)?;
            power_watch::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ping,
            window_ctrl::expand_sidebar,
            window_ctrl::collapse_sidebar,
            window_ctrl::confirm_animated_collapse,
            window_ctrl::cancel_animated_collapse,
            window_ctrl::toggle_sidebar,
            window_ctrl::get_sidebar_open,
            window_ctrl::set_pinned,
            window_ctrl::get_pinned,
            window_ctrl::get_focus_mode,
            window_ctrl::set_focus_mode,
            window_ctrl::set_theme_mode,
            window_ctrl::close_quick_capture,
            window_ctrl::move_notch_to_cursor,
            window_ctrl::set_panel_height,
            window_ctrl::get_update_state,
            window_ctrl::check_for_update,
            window_ctrl::download_update,
            window_ctrl::install_update,
            storage::get_data_dir,
            storage::load_cache,
            storage::save_cache,
            storage::set_project_color,
            storage::set_starred_task_ids,
            storage::set_card_layout,
            storage::set_bento_layout_state,
            google_auth::google_login,
            google_auth::get_auth_status,
            google_api::sync_google_data,
            google_api::create_task,
            google_api::update_task,
            google_api::move_task,
            google_api::complete_task,
            google_api::uncomplete_task,
            google_api::delete_task,
            google_api::create_project,
            google_api::delete_project,
            google_api::retry_failed_ops,
            google_api::discard_failed_ops,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
