mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    // Started as its own installer: show the installer screens instead.
    #[cfg(desktop)]
    if let Some(setup) = ingun_setup::Setup::requested(&context.package_info().name) {
        return ingun_setup::run(setup, context, "kean");
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            ingun_desktop::commands::office_save_dialog,
            ingun_desktop::commands::office_print_to_pdf,
            ingun_desktop::commands::office_system_fonts,
            ingun_desktop::commands::office_write_file,
            ingun_desktop::commands::office_open_dialog,
            commands::suite_fonts_list,
            commands::suite_font_read,
            commands::get_app_info,
            commands::thai_segment,
            commands::thai_justify,
            commands::kean_export_docx,
            commands::kean_import_docx,
            commands::kean_export_pdf,
            commands::kean_print_pdf,
            commands::kean_save_file_dialog,
            commands::legacy_inspect_base64,
        ])
        .run(context)
        .expect("error while running IngUn Kean");
}
