use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ingun_core::legacy::inspect_legacy_binary;
use ingun_core::models::{KidSheet, KidWorkbook, LegacyInspectResult};
use ingun_core::pdf_export::export_kid_to_pdf;
use ingun_core::suite::SUITE_VERSION;
use ingun_core::xlsx::{export_sheet_to_sql, import_sql_to_workbook, read_xlsx, write_xlsx};
use ingun_kid_engine::{recalculate_sheet, recalculate_workbook_formatted, supported_function_names};
use ingun_thai::{segment_tokens, ThaiDictionary, Token, ORST_REFERENCE_URL};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ingun_core::platform;
use std::path::PathBuf;
use tauri::Manager;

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

#[derive(serde::Deserialize)]
pub struct BookSheet {
    pub name: String,
    /// Address → what was typed (formulas start with `=`).
    pub cells: BTreeMap<String, String>,
    /// Address → number format, where the cell has one.
    #[serde(default)]
    pub formats: BTreeMap<String, String>,
}

/// Works out every sheet of the workbook (formulas may refer to other sheets) and
/// answers what each cell shows, in its number format.
#[tauri::command]
pub fn kid_recalculate_book(sheets: Vec<BookSheet>) -> Vec<BTreeMap<String, String>> {
    let cells: Vec<(String, BTreeMap<String, String>)> = sheets.iter().map(|s| (s.name.clone(), s.cells.clone())).collect();
    let formats: Vec<BTreeMap<String, String>> = sheets.into_iter().map(|s| s.formats).collect();
    recalculate_workbook_formatted(&cells, &formats)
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
    platform::open_pdf_for_printing("kid", &workbook.title, &bytes)
}

/// Saves into Downloads (Documents, then the app's own folder where Downloads is not
/// available, as on Android), never overwriting an existing file.
#[tauri::command]
pub fn kid_save_file_dialog(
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
