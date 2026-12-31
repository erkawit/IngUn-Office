use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ingun_core::legacy::inspect_legacy_binary;
use ingun_core::models::{KidSheet, KidWorkbook, LegacyInspectResult};
use ingun_core::pdf_export::export_kid_to_pdf;
use ingun_core::suite::SUITE_VERSION;
use ingun_core::xlsx::{export_sheet_to_sql, import_sql_to_workbook, read_xlsx, write_xlsx};
use ingun_kid_engine::{recalculate_sheet, supported_function_names};
use ingun_thai::{segment_tokens, ThaiDictionary, Token, ORST_REFERENCE_URL};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

#[tauri::command]
pub fn get_app_info() -> Value {
    json!({
        "app_id": "kid",
        "name": "IngUn Kid (คิด)",
        "version": SUITE_VERSION,
        "orst_url": ORST_REFERENCE_URL,
        "function_count": supported_function_names().len(),
        "formats": [".xlsx", ".xls", ".xlsb", ".xlsm", ".xltx", ".xltm", ".sql", ".mdb", ".csv", ".pdf"],
    })
}

#[tauri::command]
pub fn kid_recalculate(cells: BTreeMap<String, String>) -> BTreeMap<String, String> {
    recalculate_sheet(&cells)
}

#[tauri::command]
pub fn kid_list_functions() -> Vec<String> {
    supported_function_names()
        .into_iter()
        .map(String::from)
        .collect()
}

#[tauri::command]
pub fn kid_export_xlsx(workbook: KidWorkbook) -> Result<String, String> {
    let bytes = write_xlsx(&workbook).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn kid_import_xlsx(base64_data: String) -> Result<KidWorkbook, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    read_xlsx(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn kid_import_sql(sql: String, title: String) -> KidWorkbook {
    import_sql_to_workbook(&sql, &title)
}

#[tauri::command]
pub fn kid_export_sql(sheet: KidSheet, table_name: String) -> String {
    export_sheet_to_sql(&sheet, &table_name)
}

#[tauri::command]
pub fn kid_export_pdf(workbook: KidWorkbook) -> Result<String, String> {
    let bytes = export_kid_to_pdf(&workbook).map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn kid_print_pdf(workbook: KidWorkbook) -> Result<String, String> {
    let bytes = export_kid_to_pdf(&workbook).map_err(|e| e.to_string())?;
    let safe_name: String = workbook
        .title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let tmp_path = std::env::temp_dir().join(format!("ingun-kid-print-{}.pdf", safe_name));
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
pub fn kid_save_file_dialog(filename: String, base64_data: String) -> Result<String, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    let dest = std::path::PathBuf::from(home).join("Downloads").join(&filename);
    fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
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
