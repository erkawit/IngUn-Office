mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::suite_fonts_list,
            commands::suite_font_read,
            commands::get_app_info,
            commands::kui_export_pptx,
            commands::kui_import_pptx,
            commands::kui_export_pdf,
            commands::kui_print_pdf,
            commands::kui_save_file_dialog,
            commands::pdf_inspect_base64,
            commands::pdf_save_edited_blocks,
            commands::thai_segment,
            commands::legacy_inspect_base64,
        ])
        .run(tauri::generate_context!())
        .expect("error while running IngUn Kui");
}
