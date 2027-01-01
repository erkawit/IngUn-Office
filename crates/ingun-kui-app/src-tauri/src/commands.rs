use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ingun_core::legacy::inspect_legacy_binary;
use ingun_core::models::{KuiDeck, LegacyInspectResult, PdfInspectResult, PdfTextBlock};
use ingun_core::pdf_export::{export_kui_to_pdf, save_edited_pdf_blocks};
use ingun_core::pdf_inspect::inspect_pdf;
use ingun_core::pptx::{read_pptx, write_pptx};
use ingun_core::suite::SUITE_VERSION;
use ingun_thai::{segment_tokens, ThaiDictionary, Token, ORST_REFERENCE_URL};
use serde_json::{json, Value};
use ingun_core::platform;
use std::path::PathBuf;
use tauri::Manager;

#[tauri::command]
pub fn get_app_info() -> Value {
    json!({
        "app_id": "kui",
        "name": "IngUn Kui (คุย)",
        "version": SUITE_VERSION,
        "orst_url": ORST_REFERENCE_URL,
        "formats": [".pptx", ".ppt", ".pptm", ".potx", ".potm", ".ppsx", ".ppsm", ".pdf"],
    })
}

#[tauri::command]
pub fn kui_export_pptx(deck: KuiDeck) -> Result<String, String> {
    let bytes = write_pptx(&deck).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn kui_import_pptx(base64_data: String) -> Result<KuiDeck, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    read_pptx(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn kui_export_pdf(deck: KuiDeck) -> Result<String, String> {
    let bytes = export_kui_to_pdf(&deck).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn kui_print_pdf(deck: KuiDeck) -> Result<String, String> {
    let bytes = export_kui_to_pdf(&deck).map_err(|e| e.to_string())?;
    platform::open_pdf_for_printing("kui", &deck.title, &bytes)
}

/// Saves into Downloads (Documents, then the app's own folder where Downloads is not
/// available, as on Android), never overwriting an existing file.
#[tauri::command]
pub fn kui_save_file_dialog(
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
pub fn pdf_inspect_base64(base64_data: String) -> Result<PdfInspectResult, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    inspect_pdf(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pdf_save_edited_blocks(
    title: String,
    creator_hint: String,
    blocks: Vec<PdfTextBlock>,
) -> Result<String, String> {
    let bytes = save_edited_pdf_blocks(&title, &creator_hint, &blocks).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn thai_segment(text: String) -> Vec<Token> {
    let dict = ThaiDictionary::new_orst_embedded();
    segment_tokens(&text, &dict)
}

#[tauri::command]
pub fn legacy_inspect_base64(extension: String, base64_data: String) -> Result<LegacyInspectResult, String> {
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
