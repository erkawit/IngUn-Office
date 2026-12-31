use ingun_core::suite::{
    default_apps, default_pricing, FeedbackPayload, InstallSelection, SUITE_VERSION,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn state_file_path() -> PathBuf {
    let base = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base)
        .join(".ingun-office")
        .join("install_state.json")
}

fn find_app_bundle(bundle_name: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(PathBuf::from("/Applications").join(bundle_name));
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(&home).join("Applications").join(bundle_name));
        candidates.push(
            PathBuf::from(&home)
                .join("Documents/IngUn-Office")
                .join(bundle_name),
        );
    }
    if let Ok(exe) = std::env::current_exe() {
        // .../IngUn Office.app/Contents/MacOS/ingun-office -> parent dir containing sibling .app bundles
        if let Some(dir) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            candidates.push(dir.join(bundle_name));
        }
    }
    candidates.into_iter().find(|p| p.exists())
}

#[tauri::command]
pub fn get_suite_info() -> Value {
    json!({
        "suite_name": "IngUn Office",
        "role": "installer_updater_reporter",
        "version": SUITE_VERSION,
        "apps": default_apps(),
        "pricing": default_pricing(),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    })
}

#[tauri::command]
pub fn office_detect_installed_apps() -> Value {
    let defs = [
        ("kean", "IngUn Kean.app"),
        ("kid", "IngUn Kid.app"),
        ("kui", "IngUn Kui.app"),
    ];
    let mut map = serde_json::Map::new();
    for (id, bundle) in defs {
        if let Some(path) = find_app_bundle(bundle) {
            map.insert(
                id.to_string(),
                json!({
                    "installed": true,
                    "bundle": bundle,
                    "path": path.to_string_lossy(),
                    "version": SUITE_VERSION,
                }),
            );
        } else {
            map.insert(
                id.to_string(),
                json!({
                    "installed": false,
                    "bundle": bundle,
                    "path": Value::Null,
                    "version": SUITE_VERSION,
                }),
            );
        }
    }
    Value::Object(map)
}

#[tauri::command]
pub fn office_launch_app(app_id: String) -> Result<String, String> {
    let bundle = match app_id.as_str() {
        "kean" => "IngUn Kean.app",
        "kid" => "IngUn Kid.app",
        "kui" => "IngUn Kui.app",
        _ => return Err("ไม่พบชื่อแอปที่ระบุ".to_string()),
    };
    let Some(path) = find_app_bundle(bundle) else {
        return Err(format!("ยังไม่พบ {} ในเครื่อง กรุณาติดตั้งก่อนเปิดใช้งาน", bundle));
    };
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(format!("เปิด {} สำเร็จ", bundle));
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(format!("พบไฟล์ที่ {} แต่การเปิดอัตโนมัติรองรับ macOS ในรุ่นทดสอบนี้", path.display()))
    }
}

#[tauri::command]
pub fn office_get_install_state() -> Value {
    let p = state_file_path();
    if let Ok(content) = fs::read_to_string(&p) {
        if let Ok(val) = serde_json::from_str::<Value>(&content) {
            return val;
        }
    }
    json!({
        "install_kean": true,
        "install_kid": true,
        "install_kui": true,
        "install_dir": p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default(),
        "version": SUITE_VERSION,
        "updated_at": chrono::Utc::now().to_rfc3339(),
    })
}

#[tauri::command]
pub fn office_apply_install_selection(selection: InstallSelection) -> Result<Value, String> {
    let p = state_file_path();
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = json!({
        "install_kean": selection.install_kean,
        "install_kid": selection.install_kid,
        "install_kui": selection.install_kui,
        "install_dir": selection.install_dir,
        "version": SUITE_VERSION,
        "updated_at": chrono::Utc::now().to_rfc3339(),
    });
    fs::write(&p, serde_json::to_string_pretty(&payload).unwrap()).map_err(|e| e.to_string())?;
    Ok(payload)
}

#[tauri::command]
pub async fn office_check_updates(server_url: String) -> Result<Value, String> {
    let base = server_url.trim_end_matches('/');
    let url = format!("{}/api/updates/latest?current={}", base, SUITE_VERSION);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client.get(&url).send().await.map_err(|e| e.to_string())?;
    res.json::<Value>().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn office_submit_feedback(
    server_url: String,
    payload: FeedbackPayload,
    publish_to_board: bool,
) -> Result<Value, String> {
    let base = server_url.trim_end_matches('/');
    let url = format!("{}/api/feedback", base);
    let body = json!({
        "app": payload.app,
        "version": payload.version,
        "category": payload.category,
        "author_name": payload.author_name,
        "contact_email": payload.contact_email,
        "title": payload.title,
        "message": payload.message,
        "os_info": payload.os_info,
        "publish_to_board": publish_to_board,
    });
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    res.json::<Value>().await.map_err(|e| e.to_string())
}
