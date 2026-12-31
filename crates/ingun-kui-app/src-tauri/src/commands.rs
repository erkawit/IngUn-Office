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
use std::fs;
use std::process::Command;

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
    let safe_name: String = deck
        .title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let tmp_path = std::env::temp_dir().join(format!("ingun-kui-print-{}.pdf", safe_name));
    fs::write(&tmp_path, &bytes).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Preview", &tmp_path.to_string_lossy()])
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok("เปิดหน้าต่างพิมพ์ผ่าน Preview แล้ว".to_string());
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(tmp_path.to_string_lossy().to_string())
    }
}

#[tauri::command]
pub fn kui_save_file_dialog(filename: String, base64_data: String) -> Result<String, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    let dest = std::path::PathBuf::from(home).join("Downloads").join(&filename);
    fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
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
