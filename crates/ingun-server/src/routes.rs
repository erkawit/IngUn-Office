use crate::db::{get_setting, hash_secret, set_setting, AppState};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use ingun_core::suite::{default_apps, is_newer_version, PricingInfo, UpdateRelease};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct UpdateQuery {
    pub current: Option<String>,
}

#[derive(Deserialize)]
pub struct BoardQuery {
    pub category: Option<String>,
    pub q: Option<String>,
}

#[derive(Deserialize)]
pub struct CreatePostInput {
    pub category: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub author_name: String,
}

#[derive(Deserialize)]
pub struct CreateReplyInput {
    pub author_name: String,
    pub body: String,
}

#[derive(Deserialize)]
pub struct CreateFeedbackInput {
    pub app: String,
    pub version: String,
    pub category: String,
    pub author_name: String,
    pub contact_email: Option<String>,
    pub title: String,
    pub message: String,
    pub os_info: String,
    #[serde(default)]
    pub publish_to_board: bool,
}

#[derive(Deserialize)]
pub struct AdminLoginInput {
    pub username: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct AdminFeedbackUpdate {
    pub status: String,
    pub staff_reply: Option<String>,
}

#[derive(Deserialize)]
pub struct AdminOfficialReply {
    pub body: String,
    pub status: Option<String>,
    pub pinned: Option<bool>,
}

#[derive(Deserialize)]
pub struct AdminCreateRelease {
    pub version: String,
    pub app: String,
    pub title: String,
    pub summary: String,
    pub notes: Vec<String>,
    pub download_url: String,
    #[serde(default)]
    pub mandatory: bool,
}

#[derive(Deserialize)]
pub struct AdminSettingsUpdate {
    pub trial_active: bool,
    pub trial_notice_th: String,
    pub single_app_thb: u32,
    pub bundle_all_three_thb: u32,
}

#[derive(Serialize)]
struct BoardPostDto {
    id: String,
    category: String,
    app: String,
    title: String,
    body: String,
    author_name: String,
    is_official: bool,
    pinned: bool,
    status: String,
    created_at: String,
    reply_count: i64,
}

#[derive(Serialize)]
struct BoardReplyDto {
    id: String,
    post_id: String,
    author_name: String,
    body: String,
    is_official: bool,
    created_at: String,
}

#[derive(Serialize)]
struct FeedbackDto {
    id: String,
    app: String,
    version: String,
    category: String,
    author_name: String,
    contact_email: Option<String>,
    title: String,
    message: String,
    os_info: String,
    status: String,
    staff_reply: Option<String>,
    created_at: String,
    updated_at: String,
}

fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<String, StatusCode> {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = auth.strip_prefix("Bearer ").unwrap_or("").trim();
    if token.is_empty() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let conn = state.db.lock().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let user: Result<String, _> = conn.query_row(
        "SELECT username FROM admin_sessions WHERE token = ?1",
        params![token],
        |r| r.get(0),
    );
    user.map_err(|_| StatusCode::UNAUTHORIZED)
}

pub async fn health() -> impl IntoResponse {
    Json(json!({ "ok": true, "service": "ingun-server", "suite": "IngUn Office" }))
}

pub async fn get_products(State(state): State<AppState>) -> impl IntoResponse {
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let single: u32 = get_setting(&conn, "single_app_thb", "459").parse().unwrap_or(459);
    let bundle: u32 = get_setting(&conn, "bundle_all_three_thb", "1090").parse().unwrap_or(1090);
    let trial_active = get_setting(&conn, "trial_active", "true") == "true";
    let trial_notice = get_setting(
        &conn,
        "trial_notice_th",
        "เปิดให้ทดลองใช้งานฟรีทุกโปรแกรมในช่วงแรก",
    );
    let latest_version = get_setting(&conn, "latest_version", "0.1.0");
    let pricing = PricingInfo {
        currency: "THB".to_string(),
        single_app_thb: single,
        bundle_all_three_thb: bundle,
        savings_thb: (single * 3).saturating_sub(bundle),
        license_type: "ซื้อขาด (One-time Purchase)".to_string(),
        lifetime_updates: true,
        trial_active,
        trial_notice_th: trial_notice,
    };
    Json(json!({
        "suite_name": "IngUn Office",
        "company": "IngUn Soft Tech",
        "category": "แอพพลิเคชั่น",
        "latest_version": latest_version,
        "platforms": ["Windows", "macOS", "Linux", "Android"],
        "pricing": pricing,
        "apps": default_apps(),
        "formats": ingun_core::formats::supported_formats(),
    }))
    .into_response()
}

pub async fn list_updates(State(state): State<AppState>) -> impl IntoResponse {
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let releases = fetch_releases(&conn);
    Json(json!({ "releases": releases })).into_response()
}

pub async fn latest_update(
    State(state): State<AppState>,
    Query(query): Query<UpdateQuery>,
) -> impl IntoResponse {
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let releases = fetch_releases(&conn);
    let current = query.current.unwrap_or_else(|| "0.1.0".to_string());
    let latest = releases.first().cloned();
    let has_update = latest
        .as_ref()
        .map(|r| is_newer_version(&current, &r.version))
        .unwrap_or(false);
    let trial_active = get_setting(&conn, "trial_active", "true") == "true";
    Json(json!({
        "current_version": current,
        "has_update": has_update,
        "latest": latest,
        "trial_active": trial_active,
        "history_count": releases.len(),
    }))
    .into_response()
}

fn fetch_releases(conn: &rusqlite::Connection) -> Vec<UpdateRelease> {
    let mut stmt = match conn.prepare(
        "SELECT version, app, title, summary, notes_json, download_url, mandatory, released_at
         FROM releases ORDER BY released_at DESC",
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    stmt.query_map([], |row| {
        let notes_raw: String = row.get(4)?;
        let notes: Vec<String> = serde_json::from_str(&notes_raw).unwrap_or_default();
        Ok(UpdateRelease {
            version: row.get(0)?,
            app: row.get(1)?,
            title: row.get(2)?,
            summary: row.get(3)?,
            notes,
            download_url: row.get(5)?,
            mandatory: row.get::<_, i64>(6)? != 0,
            released_at: row.get(7)?,
        })
    })
    .map(|iter| iter.filter_map(Result::ok).collect())
    .unwrap_or_default()
}

pub async fn list_board_posts(
    State(state): State<AppState>,
    Query(query): Query<BoardQuery>,
) -> impl IntoResponse {
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let cat = query.category.unwrap_or_default().trim().to_string();
    let q = query.q.unwrap_or_default().trim().to_lowercase();

    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.category, p.app, p.title, p.body, p.author_name, p.is_official, p.pinned, p.status, p.created_at,
                    (SELECT COUNT(*) FROM webboard_replies r WHERE r.post_id = p.id) AS reply_count
             FROM webboard_posts p
             ORDER BY p.pinned DESC, p.created_at DESC",
        )
        .unwrap();
    let posts: Vec<BoardPostDto> = stmt
        .query_map([], |row| {
            Ok(BoardPostDto {
                id: row.get(0)?,
                category: row.get(1)?,
                app: row.get(2)?,
                title: row.get(3)?,
                body: row.get(4)?,
                author_name: row.get(5)?,
                is_official: row.get::<_, i64>(6)? != 0,
                pinned: row.get::<_, i64>(7)? != 0,
                status: row.get(8)?,
                created_at: row.get(9)?,
                reply_count: row.get(10)?,
            })
        })
        .unwrap()
        .filter_map(Result::ok)
        .filter(|p| cat.is_empty() || cat == "all" || p.category == cat)
        .filter(|p| {
            q.is_empty()
                || p.title.to_lowercase().contains(&q)
                || p.body.to_lowercase().contains(&q)
                || p.author_name.to_lowercase().contains(&q)
        })
        .collect();
    Json(json!({ "posts": posts })).into_response()
}

pub async fn create_board_post(
    State(state): State<AppState>,
    Json(input): Json<CreatePostInput>,
) -> impl IntoResponse {
    if input.title.trim().is_empty() || input.body.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "กรุณากรอกหัวข้อและรายละเอียด" })),
        )
            .into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let author = if input.author_name.trim().is_empty() {
        "ผู้ใช้งาน IngUn".to_string()
    } else {
        input.author_name.trim().to_string()
    };
    let _ = conn.execute(
        "INSERT INTO webboard_posts (id, category, app, title, body, author_name, is_official, pinned, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, 'open', ?7)",
        params![
            id,
            input.category.trim(),
            input.app.trim(),
            input.title.trim(),
            input.body.trim(),
            author,
            now
        ],
    );
    (StatusCode::CREATED, Json(json!({ "id": id, "created_at": now }))).into_response()
}

pub async fn get_board_post(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let post = conn.query_row(
        "SELECT p.id, p.category, p.app, p.title, p.body, p.author_name, p.is_official, p.pinned, p.status, p.created_at,
                (SELECT COUNT(*) FROM webboard_replies r WHERE r.post_id = p.id) AS reply_count
         FROM webboard_posts p WHERE p.id = ?1",
        params![id],
        |row| {
            Ok(BoardPostDto {
                id: row.get(0)?,
                category: row.get(1)?,
                app: row.get(2)?,
                title: row.get(3)?,
                body: row.get(4)?,
                author_name: row.get(5)?,
                is_official: row.get::<_, i64>(6)? != 0,
                pinned: row.get::<_, i64>(7)? != 0,
                status: row.get(8)?,
                created_at: row.get(9)?,
                reply_count: row.get(10)?,
            })
        },
    );
    let Ok(post) = post else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "ไม่พบกระทู้นี้" }))).into_response();
    };
    let mut stmt = conn
        .prepare(
            "SELECT id, post_id, author_name, body, is_official, created_at
             FROM webboard_replies WHERE post_id = ?1 ORDER BY created_at ASC",
        )
        .unwrap();
    let replies: Vec<BoardReplyDto> = stmt
        .query_map(params![id], |row| {
            Ok(BoardReplyDto {
                id: row.get(0)?,
                post_id: row.get(1)?,
                author_name: row.get(2)?,
                body: row.get(3)?,
                is_official: row.get::<_, i64>(4)? != 0,
                created_at: row.get(5)?,
            })
        })
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    Json(json!({ "post": post, "replies": replies })).into_response()
}

pub async fn create_board_reply(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<CreateReplyInput>,
) -> impl IntoResponse {
    if input.body.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "กรุณากรอกข้อความตอบกลับ" })),
        )
            .into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let reply_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let author = if input.author_name.trim().is_empty() {
        "สมาชิกชุมชน".to_string()
    } else {
        input.author_name.trim().to_string()
    };
    let _ = conn.execute(
        "INSERT INTO webboard_replies (id, post_id, author_name, body, is_official, created_at)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![reply_id, id, author, input.body.trim(), now],
    );
    (StatusCode::CREATED, Json(json!({ "id": reply_id, "created_at": now }))).into_response()
}

pub async fn submit_feedback(
    State(state): State<AppState>,
    Json(input): Json<CreateFeedbackInput>,
) -> impl IntoResponse {
    if input.title.trim().is_empty() || input.message.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "กรุณากรอกหัวข้อและรายละเอียดปัญหา/ข้อเสนอแนะ" })),
        )
            .into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let author = if input.author_name.trim().is_empty() {
        "ผู้ใช้งาน IngUn Office".to_string()
    } else {
        input.author_name.trim().to_string()
    };
    let _ = conn.execute(
        "INSERT INTO feedback_tickets (id, app, version, category, author_name, contact_email, title, message, os_info, status, staff_reply, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'open', NULL, ?10, ?10)",
        params![
            id,
            input.app.trim(),
            input.version.trim(),
            input.category.trim(),
            author,
            input.contact_email,
            input.title.trim(),
            input.message.trim(),
            input.os_info.trim(),
            now
        ],
    );

    if input.publish_to_board {
        let board_id = Uuid::new_v4().to_string();
        let cat = if input.category == "bug" { "bug" } else { "suggestion" };
        let _ = conn.execute(
            "INSERT INTO webboard_posts (id, category, app, title, body, author_name, is_official, pinned, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, 'open', ?7)",
            params![board_id, cat, input.app.trim(), input.title.trim(), input.message.trim(), author, now],
        );
    }

    (
        StatusCode::CREATED,
        Json(json!({
            "ticket_id": id,
            "message_th": "ส่งข้อมูลไปยังทีมงาน IngUn Soft Tech เรียบร้อยแล้ว สามารถติดตามสถานะได้ที่เว็บบอร์ด"
        })),
    )
        .into_response()
}

pub async fn admin_login(
    State(state): State<AppState>,
    Json(input): Json<AdminLoginInput>,
) -> impl IntoResponse {
    if input.username != state.admin_user || hash_secret(&input.password) != state.admin_pass_hash {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "ชื่อผู้ใช้หรือรหัสผ่านไม่ถูกต้อง" })),
        )
            .into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let token = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let _ = conn.execute(
        "INSERT INTO admin_sessions (token, username, created_at) VALUES (?1, ?2, ?3)",
        params![token, input.username, now],
    );
    Json(json!({ "token": token, "username": input.username })).into_response()
}

pub async fn admin_logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or("")
        .trim()
        .to_string();
    if let Ok(conn) = state.db.lock() {
        let _ = conn.execute("DELETE FROM admin_sessions WHERE token = ?1", params![token]);
    }
    Json(json!({ "ok": true }))
}

pub async fn admin_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(code) = require_admin(&state, &headers) {
        return (code, Json(json!({ "error": "กรุณาเข้าสู่ระบบผู้ดูแล" }))).into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };

    let mut stmt = conn
        .prepare(
            "SELECT id, app, version, category, author_name, contact_email, title, message, os_info, status, staff_reply, created_at, updated_at
             FROM feedback_tickets ORDER BY created_at DESC",
        )
        .unwrap();
    let tickets: Vec<FeedbackDto> = stmt
        .query_map([], |r| {
            Ok(FeedbackDto {
                id: r.get(0)?,
                app: r.get(1)?,
                version: r.get(2)?,
                category: r.get(3)?,
                author_name: r.get(4)?,
                contact_email: r.get(5)?,
                title: r.get(6)?,
                message: r.get(7)?,
                os_info: r.get(8)?,
                status: r.get(9)?,
                staff_reply: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        })
        .unwrap()
        .filter_map(Result::ok)
        .collect();

    let mut p_stmt = conn
        .prepare(
            "SELECT p.id, p.category, p.app, p.title, p.body, p.author_name, p.is_official, p.pinned, p.status, p.created_at,
                    (SELECT COUNT(*) FROM webboard_replies r WHERE r.post_id = p.id) AS reply_count
             FROM webboard_posts p ORDER BY p.pinned DESC, p.created_at DESC",
        )
        .unwrap();
    let posts: Vec<BoardPostDto> = p_stmt
        .query_map([], |row| {
            Ok(BoardPostDto {
                id: row.get(0)?,
                category: row.get(1)?,
                app: row.get(2)?,
                title: row.get(3)?,
                body: row.get(4)?,
                author_name: row.get(5)?,
                is_official: row.get::<_, i64>(6)? != 0,
                pinned: row.get::<_, i64>(7)? != 0,
                status: row.get(8)?,
                created_at: row.get(9)?,
                reply_count: row.get(10)?,
            })
        })
        .unwrap()
        .filter_map(Result::ok)
        .collect();

    let open_tickets = tickets.iter().filter(|t| t.status == "open").count();
    let investigating_tickets = tickets.iter().filter(|t| t.status == "investigating").count();
    let resolved_tickets = tickets.iter().filter(|t| t.status == "resolved").count();
    let releases = fetch_releases(&conn);

    Json(json!({
        "stats": {
            "total_tickets": tickets.len(),
            "open_tickets": open_tickets,
            "investigating_tickets": investigating_tickets,
            "resolved_tickets": resolved_tickets,
            "total_posts": posts.len(),
            "total_releases": releases.len(),
        },
        "settings": {
            "trial_active": get_setting(&conn, "trial_active", "true") == "true",
            "trial_notice_th": get_setting(&conn, "trial_notice_th", ""),
            "single_app_thb": get_setting(&conn, "single_app_thb", "459").parse::<u32>().unwrap_or(459),
            "bundle_all_three_thb": get_setting(&conn, "bundle_all_three_thb", "1090").parse::<u32>().unwrap_or(1090),
            "latest_version": get_setting(&conn, "latest_version", "0.1.0"),
        },
        "tickets": tickets,
        "posts": posts,
        "releases": releases,
    }))
    .into_response()
}

pub async fn admin_update_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<AdminFeedbackUpdate>,
) -> impl IntoResponse {
    if let Err(code) = require_admin(&state, &headers) {
        return (code, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let now = Utc::now().to_rfc3339();
    let _ = conn.execute(
        "UPDATE feedback_tickets SET status = ?1, staff_reply = ?2, updated_at = ?3 WHERE id = ?4",
        params![input.status, input.staff_reply, now, id],
    );
    Json(json!({ "ok": true, "updated_at": now })).into_response()
}

pub async fn admin_official_reply(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<AdminOfficialReply>,
) -> impl IntoResponse {
    if let Err(code) = require_admin(&state, &headers) {
        return (code, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let now = Utc::now().to_rfc3339();
    let reply_id = Uuid::new_v4().to_string();
    let _ = conn.execute(
        "INSERT INTO webboard_replies (id, post_id, author_name, body, is_official, created_at)
         VALUES (?1, ?2, 'ทีมงาน IngUn Soft Tech (ยืนยันแล้ว)', ?3, 1, ?4)",
        params![reply_id, id, input.body.trim(), now],
    );
    if let Some(status) = input.status {
        let _ = conn.execute(
            "UPDATE webboard_posts SET status = ?1 WHERE id = ?2",
            params![status, id],
        );
    }
    if let Some(pinned) = input.pinned {
        let _ = conn.execute(
            "UPDATE webboard_posts SET pinned = ?1 WHERE id = ?2",
            params![if pinned { 1 } else { 0 }, id],
        );
    }
    Json(json!({ "ok": true, "reply_id": reply_id })).into_response()
}

pub async fn admin_create_release(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AdminCreateRelease>,
) -> impl IntoResponse {
    if let Err(code) = require_admin(&state, &headers) {
        return (code, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let notes_json = serde_json::to_string(&input.notes).unwrap_or_else(|_| "[]".to_string());
    let _ = conn.execute(
        "INSERT INTO releases (id, version, app, title, summary, notes_json, download_url, mandatory, released_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            input.version.trim(),
            input.app.trim(),
            input.title.trim(),
            input.summary.trim(),
            notes_json,
            input.download_url.trim(),
            if input.mandatory { 1 } else { 0 },
            now
        ],
    );
    let _ = set_setting(&conn, "latest_version", input.version.trim());
    // Auto-post update announcement to public Webboard.
    let board_body = format!(
        "{}\n\nรายละเอียดการปรับปรุง:\n- {}",
        input.summary.trim(),
        input.notes.join("\n- ")
    );
    let _ = conn.execute(
        "INSERT INTO webboard_posts (id, category, app, title, body, author_name, is_official, pinned, status, created_at)
         VALUES (?1, 'update', 'office', ?2, ?3, 'ทีมงาน IngUn Soft Tech (ยืนยันแล้ว)', 1, 1, 'resolved', ?4)",
        params![Uuid::new_v4().to_string(), format!("[อัปเดต v{}] {}", input.version.trim(), input.title.trim()), board_body, now],
    );
    (StatusCode::CREATED, Json(json!({ "id": id, "version": input.version.trim() }))).into_response()
}

pub async fn admin_update_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AdminSettingsUpdate>,
) -> impl IntoResponse {
    if let Err(code) = require_admin(&state, &headers) {
        return (code, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "db_locked" }))).into_response();
    };
    let _ = set_setting(&conn, "trial_active", if input.trial_active { "true" } else { "false" });
    let _ = set_setting(&conn, "trial_notice_th", input.trial_notice_th.trim());
    let _ = set_setting(&conn, "single_app_thb", &input.single_app_thb.to_string());
    let _ = set_setting(&conn, "bundle_all_three_thb", &input.bundle_all_three_thb.to_string());
    Json(json!({ "ok": true })).into_response()
}
