use ingun_core::suite::{
    default_apps, default_pricing, FeedbackPayload, InstallSelection, SUITE_VERSION,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use ingun_core::platform;
use tauri::Manager;

/// Where the installer remembers the user's choices: the app's config folder (works on
/// Android too), or `~/.ingun-office` as before when that folder is not available.
fn state_file_path(app: &tauri::AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_config_dir()
        .ok()
        .or_else(|| platform::home_dir().map(|h| h.join(".ingun-office")))
        .unwrap_or_else(|| PathBuf::from(".ingun-office"));
    dir.join("install_state.json")
}

/// Display name of each app (macOS bundle `<name>.app`, Windows `<name>.exe`) and its
/// binary name (Linux packages install `/usr/bin/<binary>`).
fn app_names(app_id: &str) -> Option<(&'static str, &'static str)> {
    match app_id {
        "kean" => Some(("IngUn Kean", "ingun-kean")),
        "kid" => Some(("IngUn Kid", "ingun-kid")),
        "kui" => Some(("IngUn Kui", "ingun-kui")),
        _ => None,
    }
}

/// Finds an installed app on macOS, Windows or Linux.
fn find_app(app_id: &str) -> Option<PathBuf> {
    let (name, bin) = app_names(app_id)?;
    let mut candidates: Vec<PathBuf> = Vec::new();
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    if cfg!(target_os = "macos") {
        let bundle = format!("{}.app", name);
        candidates.push(PathBuf::from("/Applications").join(&bundle));
        if let Some(home) = platform::home_dir() {
            candidates.push(home.join("Applications").join(&bundle));
            candidates.push(home.join("Documents/IngUn-Office").join(&bundle));
        }
        // .../IngUn Office.app/Contents/MacOS/ingun-office → folder holding sibling bundles
        if let Some(dir) = exe_dir.as_ref().and_then(|d| d.parent()).and_then(|p| p.parent()).and_then(|p| p.parent()) {
            candidates.push(dir.join(&bundle));
        }
    } else if cfg!(target_os = "windows") {
        let exes = [format!("{}.exe", name), format!("{}.exe", bin)];
        let mut roots: Vec<PathBuf> = Vec::new();
        for var in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(v) = std::env::var_os(var) {
                roots.push(PathBuf::from(&v).join(name));
                roots.push(PathBuf::from(&v).join("Programs").join(name));
            }
        }
        if let Some(d) = exe_dir.as_ref() {
            roots.push(d.clone());
            if let Some(parent) = d.parent() {
                roots.push(parent.join(name));
            }
        }
        for r in roots {
            for e in &exes {
                candidates.push(r.join(e));
            }
        }
    } else {
        candidates.push(PathBuf::from("/usr/bin").join(bin));
        candidates.push(PathBuf::from("/usr/local/bin").join(bin));
        if let Some(home) = platform::home_dir() {
            candidates.push(home.join(".local/bin").join(bin));
        }
        if let Some(d) = exe_dir.as_ref() {
            candidates.push(d.join(bin));
        }
    }
    candidates.into_iter().find(|p| p.exists())
}

/// Path of an installed app, for the updater.
pub fn find_app_path(app_id: &str) -> Option<PathBuf> {
    find_app(app_id)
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
    let mut map = serde_json::Map::new();
    for id in ["kean", "kid", "kui"] {
        let name = app_names(id).map(|n| n.0).unwrap_or_default();
        let path = find_app(id);
        map.insert(
            id.to_string(),
            json!({
                "installed": path.is_some(),
                "bundle": name,
                "path": path.map(|p| p.to_string_lossy().to_string()),
                "version": SUITE_VERSION,
            }),
        );
    }
    Value::Object(map)
}

#[tauri::command]
pub fn office_launch_app(app_id: String) -> Result<String, String> {
    let Some((name, _)) = app_names(&app_id) else {
        return Err("ไม่พบชื่อแอปที่ระบุ".to_string());
    };
    if cfg!(any(target_os = "android", target_os = "ios")) {
        return Err(format!("บนมือถือ เปิด {} จากไอคอนบนหน้าจอหลักได้เลย", name));
    }
    let Some(path) = find_app(&app_id) else {
        return Err(format!("ยังไม่พบ {} ในเครื่อง กรุณาติดตั้งก่อนเปิดใช้งาน", name));
    };
    let spawned = if cfg!(target_os = "macos") {
        Command::new("open").arg(&path).spawn()
    } else {
        Command::new(&path).spawn()
    };
    spawned.map_err(|e| e.to_string())?;
    Ok(format!("เปิด {} สำเร็จ", name))
}

#[tauri::command]
pub fn office_get_install_state(app: tauri::AppHandle) -> Value {
    let p = state_file_path(&app);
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
pub fn office_apply_install_selection(
    app: tauri::AppHandle,
    selection: InstallSelection,
) -> Result<Value, String> {
    let p = state_file_path(&app);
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
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .user_agent(concat!("IngUn-Office-Updater/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;

    // A self-hosted IngUn server answers /api/updates/latest. The public website is
    // static and has no such API, so then the answer comes from the GitHub release.
    let base = server_url.trim_end_matches('/');
    if !base.is_empty() {
        let url = format!("{}/api/updates/latest?current={}", base, SUITE_VERSION);
        if let Ok(res) = client.get(&url).send().await {
            if res.status().is_success() {
                if let Ok(v) = res.json::<Value>().await {
                    if v.get("latest_version").is_some() {
                        return Ok(v);
                    }
                }
            }
        }
    }

    let rel: Value = client
        .get("https://api.github.com/repos/erkawit/IngUn-Office/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let latest = rel["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    Ok(json!({
        "current_version": SUITE_VERSION,
        "latest_version": latest,
        "has_update": is_newer(&latest, SUITE_VERSION),
        "notes": rel["name"].as_str().unwrap_or(""),
        "body": rel["body"].as_str().unwrap_or(""),
        "published_at": rel["published_at"].as_str().unwrap_or(""),
    }))
}

/// True when dotted version `a` is newer than `b` ("0.1.10" > "0.1.9").
fn is_newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (pa, pb) = (parse(a), parse(b));
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or(0), pb.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn newer_versions() {
        assert!(super::is_newer("0.1.10", "0.1.9"));
        assert!(super::is_newer("0.2.0", "0.1.9"));
        assert!(!super::is_newer("0.1.3", "0.1.3"));
        assert!(!super::is_newer("", "0.1.3"));
    }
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

// ---- Fonts imported in IngUn Office (shared folder on this computer) ----
#[tauri::command]
pub fn suite_fonts_list() -> Vec<ingun_core::fonts::SharedFont> {
    ingun_core::fonts::list_fonts()
}

#[tauri::command]
pub fn suite_font_read(file: String) -> Result<String, String> {
    ingun_core::fonts::read_font_b64(&file)
}

#[tauri::command]
pub fn office_fonts_add(name: String, data_b64: String) -> Result<String, String> {
    ingun_core::fonts::add_font_b64(&name, &data_b64)
}

#[tauri::command]
pub fn office_fonts_remove(file: String) -> Result<(), String> {
    ingun_core::fonts::remove_font(&file)
}

/// Whether this device has the shared folder (desktop) and where it is.
#[tauri::command]
pub fn office_fonts_place() -> Value {
    match ingun_core::fonts::shared_fonts_dir() {
        Some(d) => json!({ "shared": true, "dir": d.to_string_lossy() }),
        None => json!({ "shared": false }),
    }
}

/// Opens one of IngUn's own web pages (manuals, downloads, source) in the browser.
/// Only these sites are allowed, so a page can never make the app open anything else.
#[tauri::command]
pub fn office_open_url(url: String) -> Result<(), String> {
    const ALLOWED: [&str; 2] = ["https://ingun-office.vercel.app/", "https://github.com/erkawit/IngUn-Office"];
    let ok = ALLOWED.iter().any(|p| url.starts_with(p)) && !url.chars().any(|c| c.is_whitespace() || c == '"' || c == '\'' || c == '`' || c == '^' || c == '&' && cfg!(target_os = "windows"));
    if !ok {
        return Err("เปิดได้เฉพาะหน้าเว็บของ IngUn".into());
    }
    platform::open_with_system(std::path::Path::new(&url))
}

/// Opens the shared font folder in the file manager.
#[tauri::command]
pub fn office_fonts_open_folder() -> Result<(), String> {
    let dir = ingun_core::fonts::shared_fonts_dir().ok_or("อุปกรณ์นี้ไม่มีโฟลเดอร์แบบอักษรกลาง")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    platform::open_with_system(&dir)
}
