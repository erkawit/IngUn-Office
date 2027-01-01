mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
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
        .run(tauri::generate_context!())
        .expect("error while running IngUn Kean");
}
