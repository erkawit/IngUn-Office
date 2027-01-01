mod commands;
mod updater;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    // Started as its own installer: show the installer screens instead.
    #[cfg(desktop)]
    if let Some(setup) = ingun_setup::Setup::requested(&context.package_info().name) {
        return ingun_setup::run(setup, context, "office");
    }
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
            updater::office_update_plan,
            updater::office_update_download,
            updater::office_update_install,
            commands::office_submit_feedback,
        ])
        .run(context)
        .expect("error while running IngUn Office Updater");
}
