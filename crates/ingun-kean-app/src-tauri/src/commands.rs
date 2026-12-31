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
use std::fs;
use std::process::Command;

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
    let safe_name = doc
        .title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect::<String>();
    let tmp_path = std::env::temp_dir().join(format!("ingun-print-{}.pdf", safe_name));
    fs::write(&tmp_path, &bytes).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Preview", &tmp_path.to_string_lossy()])
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(format!(
            "เปิดหน้าต่างพิมพ์ผ่าน Preview แล้ว ({})",
            tmp_path.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(tmp_path.to_string_lossy().to_string())
    }
}

#[tauri::command]
pub fn kean_save_file_dialog(filename: String, base64_data: String) -> Result<String, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    let dest = std::path::PathBuf::from(home).join("Downloads").join(&filename);
    fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub fn legacy_inspect_base64(
    extension: String,
    base64_data: String,
) -> Result<LegacyInspectResult, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    Ok(inspect_legacy_binary(&extension, &bytes))
}
