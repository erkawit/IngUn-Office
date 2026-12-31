use crate::db::{hash_secret, AppState};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct AuthPayload {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize)]
pub struct SaveCloudFilePayload {
    #[serde(default = "default_app")]
    pub app: String,
    pub title: String,
    pub content_html: String,
}

fn default_app() -> String {
    "kean".to_string()
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get("authorization")?.to_str().ok()?;
    raw.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

fn account_id_for_token(state: &AppState, headers: &HeaderMap) -> Option<String> {
    let token = extract_bearer(headers)?;
    let conn = state.db.lock().ok()?;
    conn.query_row(
        "SELECT account_id FROM cloud_sessions WHERE token = ?1",
        params![token],
        |r| r.get(0),
    )
    .ok()
}

pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<AuthPayload>,
) -> (StatusCode, Json<Value>) {
    let email = payload.email.trim().to_ascii_lowercase();
    if email.is_empty() || !email.contains('@') {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "รูปแบบอีเมลไม่ถูกต้อง" })));
    }
    if payload.password.len() < 6 {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "รหัสผ่านต้องมีอย่างน้อย 6 ตัวอักษร" })));
    }
    let name = if payload.name.trim().is_empty() {
        email.split('@').next().unwrap_or("ผู้ใช้ IngUn").to_string()
    } else {
        payload.name.trim().to_string()
    };
    let id = Uuid::new_v4().to_string();
    let token = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let pw_hash = hash_secret(&format!("{}:{}", email, payload.password));

    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db lock error" })));
    };
    if let Err(_) = conn.execute(
        "INSERT INTO ingun_accounts (id, email, name, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, email, name, pw_hash, now],
    ) {
        return (StatusCode::CONFLICT, Json(json!({ "error": "อีเมลนี้ลงทะเบียน IngUn Account แล้ว" })));
    }
    let _ = conn.execute(
        "INSERT INTO cloud_sessions (token, account_id, created_at) VALUES (?1, ?2, ?3)",
        params![token, id, now],
    );
    (
        StatusCode::CREATED,
        Json(json!({
            "token": token,
            "user": { "id": id, "email": email, "name": name }
        })),
    )
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<AuthPayload>,
) -> (StatusCode, Json<Value>) {
    let email = payload.email.trim().to_ascii_lowercase();
    let pw_hash = hash_secret(&format!("{}:{}", email, payload.password));
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db lock error" })));
    };
    let found: rusqlite::Result<(String, String, String)> = conn.query_row(
        "SELECT id, name, password_hash FROM ingun_accounts WHERE email = ?1",
        params![email],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    let Ok((id, name, stored_hash)) = found else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "อีเมลหรือรหัสผ่านไม่ถูกต้อง" })));
    };
    if stored_hash != pw_hash {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "อีเมลหรือรหัสผ่านไม่ถูกต้อง" })));
    }
    let token = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let _ = conn.execute(
        "INSERT INTO cloud_sessions (token, account_id, created_at) VALUES (?1, ?2, ?3)",
        params![token, id, now],
    );
    (
        StatusCode::OK,
        Json(json!({
            "token": token,
            "user": { "id": id, "email": email, "name": name }
        })),
    )
}

pub async fn list_files(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> (StatusCode, Json<Value>) {
    let Some(account_id) = account_id_for_token(&state, &headers) else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "กรุณาลงชื่อเข้าใช้ IngUn Account" })));
    };
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db lock error" })));
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, app, title, updated_at FROM cloud_files WHERE account_id = ?1 ORDER BY updated_at DESC LIMIT 100",
    ) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "query error" })));
    };
    let files: Vec<Value> = stmt
        .query_map(params![account_id], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "app": r.get::<_, String>(1)?,
                "title": r.get::<_, String>(2)?,
                "updated_at": r.get::<_, String>(3)?,
            }))
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default();
    (StatusCode::OK, Json(json!({ "files": files })))
}

pub async fn save_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<SaveCloudFilePayload>,
) -> (StatusCode, Json<Value>) {
    let Some(account_id) = account_id_for_token(&state, &headers) else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "กรุณาลงชื่อเข้าใช้ IngUn Account" })));
    };
    if payload.content_html.len() > 8 * 1024 * 1024 {
        return (StatusCode::PAYLOAD_TOO_LARGE, Json(json!({ "error": "ขนาดเอกสารเกิน 8 MB" })));
    }
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db lock error" })));
    };
    if let Err(e) = conn.execute(
        "INSERT INTO cloud_files (id, account_id, app, title, content_html, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, account_id, payload.app, payload.title, payload.content_html, now],
    ) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
    }
    (StatusCode::CREATED, Json(json!({ "id": id, "title": payload.title, "updated_at": now })))
}

pub async fn get_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> (StatusCode, Json<Value>) {
    let Some(account_id) = account_id_for_token(&state, &headers) else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "กรุณาลงชื่อเข้าใช้ IngUn Account" })));
    };
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db lock error" })));
    };
    match conn.query_row(
        "SELECT id, app, title, content_html, updated_at FROM cloud_files WHERE id = ?1 AND account_id = ?2",
        params![id, account_id],
        |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "app": r.get::<_, String>(1)?,
                "title": r.get::<_, String>(2)?,
                "content_html": r.get::<_, String>(3)?,
                "updated_at": r.get::<_, String>(4)?,
            }))
        },
    ) {
        Ok(val) => (StatusCode::OK, Json(val)),
        Err(_) => (StatusCode::NOT_FOUND, Json(json!({ "error": "ไม่พบไฟล์นี้ใน IngUn Cloud" }))),
    }
}
