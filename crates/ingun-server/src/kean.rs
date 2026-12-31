//! Document engine for IngUn Kean on the web ("App on Web").
//!
//! The desktop and Android apps call these functions through Tauri. A browser cannot,
//! so the server exposes the same Rust code over HTTP: the page posts the same arguments
//! it would pass to `invoke` and gets the same result back. Files are processed in memory
//! and never stored.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ingun_core::docx::{read_docx, write_docx};
use ingun_core::legacy::inspect_legacy_binary;
use ingun_core::models::KeanDocument;
use ingun_core::pdf_export::export_kean_to_pdf;
use ingun_thai::{segment_tokens, ThaiDictionary};
use serde::Deserialize;
use serde_json::{json, Value};

/// Largest request the document routes accept (a Word file with pictures, as base64 and
/// again inside the edited model).
pub const MAX_BODY_BYTES: usize = 80 * 1024 * 1024;

fn bad_request(msg: impl ToString) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg.to_string() }))).into_response()
}

fn decode(b64: &str) -> Result<Vec<u8>, Response> {
    B64.decode(b64.trim()).map_err(|e| bad_request(format!("ข้อมูลไฟล์ไม่ถูกต้อง: {}", e)))
}

pub async fn health() -> Json<Value> {
    Json(json!({ "ok": true, "engine": "ingun-kean" }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileArgs {
    base64_data: String,
    #[serde(default)]
    extension: Option<String>,
}

#[derive(Deserialize)]
pub struct DocArgs {
    doc: KeanDocument,
}

#[derive(Deserialize)]
pub struct TextArgs {
    text: String,
}

pub async fn import_docx(Json(args): Json<FileArgs>) -> Response {
    let bytes = match decode(&args.base64_data) {
        Ok(b) => b,
        Err(r) => return r,
    };
    match tokio::task::spawn_blocking(move || read_docx(&bytes)).await {
        Ok(Ok(doc)) => Json(doc).into_response(),
        Ok(Err(e)) => bad_request(e),
        Err(e) => bad_request(e),
    }
}

pub async fn export_docx(Json(args): Json<DocArgs>) -> Response {
    match tokio::task::spawn_blocking(move || write_docx(&args.doc)).await {
        Ok(Ok(bytes)) => Json(B64.encode(bytes)).into_response(),
        Ok(Err(e)) => bad_request(e),
        Err(e) => bad_request(e),
    }
}

pub async fn export_pdf(Json(args): Json<DocArgs>) -> Response {
    match tokio::task::spawn_blocking(move || export_kean_to_pdf(&args.doc)).await {
        Ok(Ok(bytes)) => Json(B64.encode(bytes)).into_response(),
        Ok(Err(e)) => bad_request(e),
        Err(e) => bad_request(e),
    }
}

pub async fn thai_segment(Json(args): Json<TextArgs>) -> Response {
    if args.text.len() > 2 * 1024 * 1024 {
        return bad_request("ข้อความยาวเกินไป");
    }
    let dict = ThaiDictionary::new_orst_embedded();
    Json(segment_tokens(&args.text, &dict)).into_response()
}

pub async fn legacy_inspect(Json(args): Json<FileArgs>) -> Response {
    let bytes = match decode(&args.base64_data) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let ext = args.extension.unwrap_or_default();
    Json(inspect_legacy_binary(&ext, &bytes)).into_response()
}
