mod commands;
mod power_watch;
mod window_ctrl;

use see_core::{models, storage};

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
            commands::get_data_dir,
            commands::load_cache,
            commands::save_cache,
            commands::set_project_color,
            commands::set_starred_task_ids,
            commands::set_card_layout,
            commands::set_bento_layout_state,
            commands::google_login,
            commands::get_auth_status,
            commands::sync_google_data,
            commands::create_task,
            commands::update_task,
            commands::move_task,
            commands::complete_task,
            commands::uncomplete_task,
            commands::delete_task,
            commands::create_project,
            commands::delete_project,
            commands::retry_failed_ops,
            commands::discard_failed_ops,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
