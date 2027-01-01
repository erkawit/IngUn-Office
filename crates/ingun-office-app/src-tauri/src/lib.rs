mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::suite_fonts_list,
            commands::suite_font_read,
            commands::office_fonts_add,
            commands::office_fonts_remove,
            commands::office_fonts_place,
            commands::office_open_url,
            commands::office_fonts_open_folder,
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
