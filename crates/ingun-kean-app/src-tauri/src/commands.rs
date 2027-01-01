use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ingun_core::docx::{read_docx, write_docx};
use ingun_core::legacy::inspect_legacy_binary;
use ingun_core::models::{KeanDocument, LegacyInspectResult};
use ingun_core::pdf_export::export_kean_to_pdf;
use ingun_core::suite::SUITE_VERSION;
use ingun_thai::{
    segment_tokens, thai_distributed_justify, ThaiDictionary, ThaiJustifyResult, Token,
    ORST_REFERENCE_URL,
};
use serde_json::{json, Value};
use ingun_core::platform;
use std::path::PathBuf;
use tauri::Manager;

#[tauri::command]
pub fn get_app_info() -> Value {
    let dict = ThaiDictionary::new_orst_embedded();
    json!({
        "app_id": "kean",
        "name": "IngUn Kean (เขียน)",
        "version": SUITE_VERSION,
        "orst_url": ORST_REFERENCE_URL,
        "dictionary_words": dict.len(),
        "formats": [".docx", ".doc", ".docm", ".dotx", ".dotm", ".pdf"],
    })
}

#[tauri::command]
pub fn thai_segment(text: String) -> Vec<Token> {
    let dict = ThaiDictionary::new_orst_embedded();
    segment_tokens(&text, &dict)
}

#[tauri::command]
pub fn thai_justify(text: String, target_width: f32, char_width: f32) -> ThaiJustifyResult {
    let dict = ThaiDictionary::new_orst_embedded();
    thai_distributed_justify(&text, target_width.max(120.0), char_width.max(6.0), &dict)
}

#[tauri::command]
pub fn kean_export_docx(doc: KeanDocument) -> Result<String, String> {
    let bytes = write_docx(&doc).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn kean_import_docx(base64_data: String) -> Result<KeanDocument, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    read_docx(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn kean_export_pdf(doc: KeanDocument) -> Result<String, String> {
    let bytes = export_kean_to_pdf(&doc).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn kean_print_pdf(doc: KeanDocument) -> Result<String, String> {
    let bytes = export_kean_to_pdf(&doc).map_err(|e| e.to_string())?;
    platform::open_pdf_for_printing("kean", &doc.title, &bytes)
}

/// Saves into Downloads (Documents, then the app's own folder where Downloads is not
/// available, as on Android), never overwriting an existing file.
#[tauri::command]
pub fn kean_save_file_dialog(
    app: tauri::AppHandle,
    filename: String,
    base64_data: String,
) -> Result<String, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    let dest = platform::save_bytes(&save_dirs(&app), &filename, &bytes).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

fn save_dirs(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let p = app.path();
    [p.download_dir(), p.document_dir(), p.app_data_dir()]
        .into_iter()
        .filter_map(|d| d.ok())
        .collect()
}

#[tauri::command]
pub fn legacy_inspect_base64(
    extension: String,
    base64_data: String,
) -> Result<LegacyInspectResult, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    Ok(inspect_legacy_binary(&extension, &bytes))
}

// ---- Fonts imported in IngUn Office (shared folder on this computer) ----
#[tauri::command]
pub fn suite_fonts_list() -> Vec<ingun_core::fonts::SharedFont> {
    ingun_core::fonts::list_fonts()
}

#[tauri::command]
pub fn suite_font_read(file: String) -> Result<String, String> {
    ingun_core::fonts::read_font_b64(&file)
}
