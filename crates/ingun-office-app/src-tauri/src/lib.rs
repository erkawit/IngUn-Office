mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_suite_info,
            commands::office_detect_installed_apps,
            commands::office_launch_app,
            commands::office_apply_install_selection,
            commands::office_get_install_state,
            commands::office_check_updates,
            commands::office_submit_feedback,
        ])
        .run(tauri::generate_context!())
        .expect("error while running IngUn Office Updater");
}
