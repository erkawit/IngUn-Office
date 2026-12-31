mod cloud;
mod db;
mod kean;
mod routes;

use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use axum::Router;
use db::{hash_secret, init_cloud_tables, init_db, AppState};
use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;

/// IngUn Kean on the web: the same Rust document engine the apps use.
fn kean_routes() -> Router<AppState> {
    Router::new()
        .route("/api/kean/health", get(kean::health))
        .route("/api/kean/kean_import_docx", post(kean::import_docx))
        .route("/api/kean/kean_export_docx", post(kean::export_docx))
        .route("/api/kean/kean_export_pdf", post(kean::export_pdf))
        .route("/api/kean/thai_segment", post(kean::thai_segment))
        .route("/api/kean/legacy_inspect_base64", post(kean::legacy_inspect))
        .layer(DefaultBodyLimit::max(kean::MAX_BODY_BYTES))
}

/// Where the web pages are. A downloaded build keeps them in a `static`
/// folder beside the program; `INGUN_STATIC_DIR` can point elsewhere, and a
/// build run from the source tree falls back to the crate's own folder.
fn find_static_dir() -> PathBuf {
    if let Ok(dir) = env::var("INGUN_STATIC_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("static")))
    {
        if dir.join("index.html").is_file() {
            return dir;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static")
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let db_path = env::var("INGUN_DB_PATH").unwrap_or_else(|_| "ingun_office.db".to_string());
    let port: u16 = env::var("INGUN_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8787);
    let admin_user = env::var("INGUN_ADMIN_USER").unwrap_or_else(|_| "admin".to_string());
    let admin_pass = env::var("INGUN_ADMIN_PASS").unwrap_or_else(|_| "ingun2026".to_string());

    let conn = init_db(&db_path)?;
    init_cloud_tables(&conn)?;
    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        admin_user,
        admin_pass_hash: hash_secret(&admin_pass),
    };

    let static_dir = find_static_dir();
    println!("Serving pages from {}", static_dir.display());
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/health", get(routes::health))
        .route("/api/products", get(routes::get_products))
        .route("/api/updates", get(routes::list_updates))
        .route("/api/updates/latest", get(routes::latest_update))
        .route("/api/webboard", get(routes::list_board_posts).post(routes::create_board_post))
        .route("/api/webboard/{id}", get(routes::get_board_post))
        .route("/api/webboard/{id}/replies", post(routes::create_board_reply))
        .route("/api/feedback", post(routes::submit_feedback))
        .route("/api/admin/login", post(routes::admin_login))
        .route("/api/admin/logout", post(routes::admin_logout))
        .route("/api/admin/overview", get(routes::admin_overview))
        .route("/api/admin/feedback/{id}", post(routes::admin_update_feedback))
        .route("/api/admin/webboard/{id}/official-reply", post(routes::admin_official_reply))
        .route("/api/admin/releases", post(routes::admin_create_release))
        .route("/api/admin/settings", post(routes::admin_update_settings))
        .route("/api/auth/register", post(cloud::register))
        .route("/api/auth/login", post(cloud::login))
        .route("/api/cloud/files", get(cloud::list_files).post(cloud::save_file))
        .route("/api/cloud/files/{id}", get(cloud::get_file))
        .merge(kean_routes())
        .fallback_service(ServeDir::new(static_dir).append_index_html_on_directories(true))
        .layer(cors)
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("IngUn Office Product Portal & API running at http://localhost:{}", port);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
