//! IngUn Office updates itself and Kean, Kid and Kui in place.
//!
//! 1. `office_update_plan` reads the newest published release from GitHub and, for each
//!    app on this computer, its installed version, whether it is running, and which file
//!    of the release installs it here.
//! 2. `office_update_download` downloads that file from the release (only from this
//!    project's own GitHub releases, over HTTPS) into the app's cache folder and checks
//!    its size and SHA-256 against what GitHub lists for the file.
//! 3. `office_update_install` installs it over the old version:
//!    * Windows: the app's own installer, silently (`/S`), in the user's folder;
//!    * macOS: the new `.app` from the release's zip replaces the old one;
//!    * Linux: the `.deb` or `.rpm` through the system's package tool (`pkexec` asks
//!      for the password), or the AppImage file replaced in place;
//!    * Android: nothing here; the page hands the downloaded APK to Android's own
//!      installer (IngUnUpdate.kt), which asks the user to tap Install.
//!
//! An app that is open is never replaced under the user: the plan says it is running,
//! and install refuses until it is closed. IngUn Office itself is installed last and
//! starts again by itself.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{Emitter, Manager};

const REPO: &str = "erkawit/IngUn-Office";
const DOWNLOAD_PREFIX: &str = "https://github.com/erkawit/IngUn-Office/releases/download/";

/// The four apps: id, product name (bundle / window / installer name), Linux binary,
/// and the name used in release file names.
pub const APPS: [(&str, &str, &str, &str); 4] = [
    ("kean", "IngUn Kean", "ingun-kean", "Kean"),
    ("kid", "IngUn Kid", "ingun-kid", "Kid"),
    ("kui", "IngUn Kui", "ingun-kui", "Kui"),
    ("office", "IngUn Office", "ingun-office", "Office"),
];

fn app_info(id: &str) -> Result<(&'static str, &'static str, &'static str, &'static str), String> {
    APPS.iter().copied().find(|a| a.0 == id).ok_or_else(|| "ไม่รู้จักโปรแกรมนี้".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppPlan {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub needs_update: bool,
    pub running: bool,
    pub asset: Option<Asset>,
    /// How this copy is installed: "nsis", "app", "deb", "rpm", "appimage", "apk".
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub latest: String,
    pub notes: String,
    pub body: String,
    pub os: String,
    pub apps: Vec<AppPlan>,
}

fn client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .user_agent(concat!("IngUn-Office-Updater/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// True when dotted version `a` is newer than `b` ("0.1.10" > "0.1.9").
pub fn is_newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| v.trim_start_matches('v').split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (pa, pb) = (parse(a), parse(b));
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or(0), pb.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

fn run_out(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

// ---------------------------------------------------------------------------------
// Where and how each app is installed on this computer
// ---------------------------------------------------------------------------------

/// The installed copy of an app: its path and how it was installed.
fn locate(id: &str) -> Option<(PathBuf, &'static str)> {
    let (_, name, bin, _) = app_info(id).ok()?;
    if id == "office" {
        // This running copy.
        if cfg!(target_os = "linux") {
            if let Some(appimage) = std::env::var_os("APPIMAGE") {
                return Some((PathBuf::from(appimage), "appimage"));
            }
        }
        let exe = std::env::current_exe().ok()?;
        return Some(match std::env::consts::OS {
            "macos" => (exe.parent()?.parent()?.parent()?.to_path_buf(), "app"),
            "windows" => (exe, "nsis"),
            "linux" => (exe, linux_package_kind(bin)?),
            _ => return None,
        });
    }
    let path = crate::commands::find_app_path(id)?;
    let kind = match std::env::consts::OS {
        "macos" => "app",
        "windows" => "nsis",
        "linux" => {
            let _ = name;
            linux_package_kind(bin).unwrap_or("appimage")
        }
        _ => return None,
    };
    Some((path, kind))
}

/// "deb" or "rpm" when the system's package tool knows the app's package.
fn linux_package_kind(bin: &str) -> Option<&'static str> {
    let pkg = linux_package(bin);
    if run_out("dpkg-query", &["-W", "-f=${Version}", &pkg]).is_some() {
        return Some("deb");
    }
    if run_out("rpm", &["-q", &pkg]).is_some() {
        return Some("rpm");
    }
    None
}

/// Tauri names the Linux package after the product name: "IngUn Kean" → "ing-un-kean".
fn linux_package(bin: &str) -> String {
    bin.replacen("ingun-", "ing-un-", 1)
}

fn installed_version(id: &str, path: &Path, kind: &str) -> Option<String> {
    let (_, name, bin, _) = app_info(id).ok()?;
    if id == "office" {
        return Some(env!("CARGO_PKG_VERSION").to_string());
    }
    match kind {
        "app" => {
            let plist = std::fs::read_to_string(path.join("Contents/Info.plist")).ok()?;
            let i = plist.find("<key>CFBundleShortVersionString</key>")?;
            let rest = &plist[i..];
            let s = rest.find("<string>")? + 8;
            let e = rest[s..].find("</string>")? + s;
            Some(rest[s..e].trim().to_string())
        }
        "nsis" => {
            for hive in ["HKCU", "HKLM"] {
                let key = format!(r"{hive}\Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}");
                if let Some(out) = run_out("reg", &["query", &key, "/v", "DisplayVersion"]) {
                    if let Some(v) = out.lines().find(|l| l.contains("DisplayVersion")).and_then(|l| l.split_whitespace().last()) {
                        return Some(v.to_string());
                    }
                }
            }
            None
        }
        "deb" => run_out("dpkg-query", &["-W", "-f=${Version}", &linux_package(bin)]).map(|v| v.trim().to_string()),
        "rpm" => run_out("rpm", &["-q", "--qf", "%{VERSION}", &linux_package(bin)]).map(|v| v.trim().to_string()),
        _ => None,
    }
}

/// True while the app is open (its work would be lost if it were replaced now).
fn is_running(id: &str, path: &Path) -> bool {
    if id == "office" {
        return false; // this process; it restarts itself after installing
    }
    let Ok((_, name, bin, _)) = app_info(id) else { return false };
    match std::env::consts::OS {
        "windows" => {
            let exe = path.file_name().and_then(|f| f.to_str()).unwrap_or(name).to_string();
            let filter = format!("IMAGENAME eq {exe}");
            run_out("tasklist", &["/FI", &filter, "/NH", "/FO", "CSV"])
                .map(|o| o.to_lowercase().contains(&exe.to_lowercase()))
                .unwrap_or(false)
        }
        "macos" => run_out("pgrep", &["-f", &format!("{name}.app/Contents/MacOS/")]).is_some(),
        _ => run_out("pgrep", &["-x", bin]).is_some(),
    }
}

/// The release file that installs `id` on this system, for an install of `kind`.
fn asset_name(id: &str, kind: &str) -> Option<String> {
    let (_, _, _, short) = app_info(id).ok()?;
    let file = match (std::env::consts::OS, kind) {
        ("windows", _) => format!("IngUn-{short}-Windows-x64-Setup.exe"),
        ("macos", _) => format!("IngUn-{short}-macOS-universal.zip"),
        ("linux", "deb") => format!("IngUn-{short}-Linux-amd64.deb"),
        ("linux", "rpm") => format!("IngUn-{short}-Linux-x86_64.rpm"),
        ("linux", _) => format!("IngUn-{short}-Linux-x86_64.AppImage"),
        ("android", _) => format!("IngUn-{short}-Android-arm64.apk"),
        _ => return None,
    };
    Some(file)
}

async fn latest_release() -> Result<Value, String> {
    client(12)?
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

fn find_asset(rel: &Value, name: &str) -> Option<Asset> {
    rel["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(name)).and_then(|a| {
        let url = a["browser_download_url"].as_str()?.to_string();
        if !url.starts_with(DOWNLOAD_PREFIX) {
            return None;
        }
        Some(Asset {
            name: name.to_string(),
            url,
            size: a["size"].as_u64().unwrap_or(0),
            sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|s| s.to_lowercase()),
        })
    })
}

/// What can be updated on this computer. `installed` answers for Android, where the
/// page reads the installed versions from Android itself: {"kean": "0.1.7", ...}.
#[tauri::command]
pub async fn office_update_plan(installed: Option<std::collections::HashMap<String, String>>) -> Result<Plan, String> {
    let rel = latest_release().await?;
    let latest = rel["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if latest.is_empty() {
        return Err("ยังไม่มีรุ่นที่เผยแพร่".into());
    }
    let os = std::env::consts::OS.to_string();
    let mut apps = Vec::new();
    for (id, name, _, _) in APPS {
        let (path, kind, version) = if os == "android" {
            let v = installed.as_ref().and_then(|m| m.get(id)).cloned();
            (None, Some("apk"), v)
        } else {
            match tauri::async_runtime::spawn_blocking(move || locate(id)).await.ok().flatten() {
                Some((p, k)) => {
                    let pc = p.clone();
                    let v = tauri::async_runtime::spawn_blocking(move || installed_version(id, &pc, k)).await.ok().flatten();
                    (Some(p), Some(k), v)
                }
                None => (None, None, None),
            }
        };
        let installed_here = os == "android" && version.is_some() || path.is_some();
        let running = match &path {
            Some(p) => {
                let p = p.clone();
                tauri::async_runtime::spawn_blocking(move || is_running(id, &p)).await.unwrap_or(false)
            }
            None => false,
        };
        let asset = kind.and_then(|k| asset_name(id, k)).and_then(|n| find_asset(&rel, &n));
        // An installed app whose version cannot be read is offered the update too.
        let needs_update = installed_here && version.as_deref().map(|v| is_newer(&latest, v)).unwrap_or(true) && asset.is_some();
        apps.push(AppPlan {
            id: id.into(),
            name: name.into(),
            installed: installed_here,
            version,
            needs_update,
            running,
            asset,
            kind: kind.map(String::from),
        });
    }
    Ok(Plan {
        latest,
        notes: rel["name"].as_str().unwrap_or("").to_string(),
        body: rel["body"].as_str().unwrap_or("").to_string(),
        os,
        apps,
    })
}

fn updates_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[derive(Clone, Serialize)]
struct Progress<'a> {
    id: &'a str,
    done: u64,
    total: u64,
}

/// Downloads the release file for `id` and checks it. Answers the file's path.
#[tauri::command]
pub async fn office_update_download(app: tauri::AppHandle, id: String, asset: Asset) -> Result<String, String> {
    app_check(&id)?;
    if !asset.url.starts_with(DOWNLOAD_PREFIX) || asset.name.contains(['/', '\\']) || asset.name.starts_with('.') {
        return Err("ไฟล์อัปเดตไม่ได้มาจากหน้ารุ่นของ IngUn Office".into());
    }
    let dir = updates_dir(&app)?;
    let dest = dir.join(&asset.name);
    let part = dir.join(format!("{}.part", asset.name));
    let mut res = client(900)?.get(&asset.url).send().await.map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?;
    let total = res.content_length().unwrap_or(asset.size);
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut last_emit = 0u64;
    while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
        use std::io::Write;
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hasher.update(&chunk);
        done += chunk.len() as u64;
        if done - last_emit > 256 * 1024 || done == total {
            last_emit = done;
            let _ = app.emit("office-update-progress", Progress { id: &id, done, total });
        }
    }
    drop(file);
    let digest = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();
    if asset.size > 0 && done != asset.size {
        let _ = std::fs::remove_file(&part);
        return Err("ดาวน์โหลดไม่ครบ ลองอีกครั้ง".into());
    }
    if let Some(want) = &asset.sha256 {
        if want != &digest {
            let _ = std::fs::remove_file(&part);
            return Err("ไฟล์ที่ดาวน์โหลดไม่ตรงกับไฟล์ต้นฉบับ จึงไม่ติดตั้ง".into());
        }
    }
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().into_owned())
}

fn app_check(id: &str) -> Result<(), String> {
    app_info(id).map(|_| ())
}

/// A downloaded file may only be one of ours, in our own update folder.
fn checked_file(app: &tauri::AppHandle, file: &str) -> Result<PathBuf, String> {
    let dir = updates_dir(app)?.canonicalize().map_err(|e| e.to_string())?;
    let p = PathBuf::from(file).canonicalize().map_err(|_| "ไม่พบไฟล์อัปเดต".to_string())?;
    if p.parent() != Some(dir.as_path()) {
        return Err("ไฟล์อัปเดตไม่ได้อยู่ในที่ของ IngUn Office".into());
    }
    Ok(p)
}

/// Installs a downloaded update over the installed app. For IngUn Office itself the
/// app closes and starts again once the new version is in place.
#[tauri::command]
pub async fn office_update_install(app: tauri::AppHandle, id: String, file: String) -> Result<String, String> {
    let (_, name, bin, _) = app_info(&id)?;
    let file = checked_file(&app, &file)?;
    let (path, kind) = tauri::async_runtime::spawn_blocking({
        let id = id.clone();
        move || locate(&id)
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| format!("ไม่พบ {name} ในเครื่อง"))?;
    if is_running(&id, &path) {
        return Err(format!("ปิด {name} ก่อน แล้วกดอัปเดตอีกครั้ง งานที่ยังไม่บันทึกจะได้ไม่หาย"));
    }
    let myself = id == "office";
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || platform_install(&handle, myself, name, bin, &path, kind, &file))
        .await
        .map_err(|e| e.to_string())??;
    if myself {
        // The new copy starts by itself (see platform_install); this one steps aside.
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(600));
            h.exit(0);
        });
    }
    Ok(format!("อัปเดต {name} แล้ว"))
}

#[allow(unused_variables)]
fn platform_install(app: &tauri::AppHandle, myself: bool, name: &str, bin: &str, path: &Path, kind: &str, file: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        if myself {
            // The installer closes this app, so a separate hidden process runs it and
            // then opens the new version.
            let exe = path.to_string_lossy().to_string();
            let script = format!("\"{}\" /S & start \"\" \"{}\"", file.display(), exe);
            Command::new("cmd")
                .args(["/C"])
                .raw_arg(format!("\"{script}\""))
                .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
                .spawn()
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        let status = Command::new(file).arg("/S").creation_flags(CREATE_NO_WINDOW).status().map_err(|e| e.to_string())?;
        return if status.success() { Ok(()) } else { Err(format!("ตัวติดตั้ง {name} ทำงานไม่สำเร็จ")) };
    }
    #[cfg(target_os = "macos")]
    {
        let work = file.with_extension("extract");
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let ok = Command::new("ditto").args(["-x", "-k"]).arg(file).arg(&work).status().map_err(|e| e.to_string())?;
        if !ok.success() {
            return Err("แตกไฟล์อัปเดตไม่สำเร็จ".into());
        }
        let new_app = work.join(format!("{name}.app"));
        if !new_app.is_dir() {
            return Err("ไม่พบโปรแกรมในไฟล์อัปเดต".into());
        }
        replace_bundle(&new_app, path)?;
        let _ = std::fs::remove_dir_all(&work);
        if myself {
            let cmd = format!("sleep 1; open -n \"{}\"", path.display());
            Command::new("sh").args(["-c", &cmd]).spawn().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        match kind {
            "deb" | "rpm" => {
                // The system asks for the password (polkit) before installing a package.
                let mut c = Command::new("pkexec");
                if kind == "deb" {
                    c.args(["dpkg", "-i"]);
                } else {
                    c.args(["rpm", "-U", "--replacepkgs"]);
                }
                let status = c.arg(file).status().map_err(|e| format!("ติดตั้งไม่สำเร็จ: {e}"))?;
                if !status.success() {
                    return Err("ติดตั้งไม่สำเร็จ หรือยกเลิกการใส่รหัสผ่าน".into());
                }
            }
            _ => {
                use std::os::unix::fs::PermissionsExt;
                let tmp = path.with_extension("new");
                std::fs::copy(file, &tmp).map_err(|e| e.to_string())?;
                std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
            }
        }
        if myself {
            let target = if kind == "appimage" { path.to_path_buf() } else { PathBuf::from("/usr/bin").join(bin) };
            let cmd = format!("sleep 1; \"{}\" >/dev/null 2>&1 &", target.display());
            Command::new("sh").args(["-c", &cmd]).spawn().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("อัปเดตแบบนี้ใช้ได้บน Windows, macOS และ Linux".into())
}

/// Puts `new_app` where `target` is, keeping the old copy until the new one is in.
#[cfg(target_os = "macos")]
fn replace_bundle(new_app: &Path, target: &Path) -> Result<(), String> {
    let old = target.with_extension(format!("app.old-{}", std::process::id()));
    let direct = (|| -> std::io::Result<()> {
        if target.exists() {
            std::fs::rename(target, &old)?;
        }
        let ok = Command::new("ditto").arg(new_app).arg(target).status()?;
        if !ok.success() {
            if old.exists() {
                let _ = std::fs::rename(&old, target);
            }
            return Err(std::io::Error::other("ditto"));
        }
        let _ = std::fs::remove_dir_all(&old);
        Ok(())
    })();
    if direct.is_ok() {
        return Ok(());
    }
    // /Applications may need an administrator: macOS asks for the password.
    let q = |p: &Path| p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"").replace('\'', "'\\''");
    let shell = format!(
        "rm -rf '{t}.old' && (mv '{t}' '{t}.old' 2>/dev/null; true) && ditto '{n}' '{t}' && rm -rf '{t}.old'",
        t = q(target),
        n = q(new_app)
    );
    let script = format!("do shell script \"{}\" with administrator privileges", shell.replace('"', "\\\""));
    let ok = Command::new("osascript").args(["-e", &script]).status().map_err(|e| e.to_string())?;
    if ok.success() {
        Ok(())
    } else {
        Err("ต้องใช้รหัสผ่านผู้ดูแลเครื่องเพื่ออัปเดตใน Applications".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(is_newer("v0.2.0", "0.1.99"));
        assert!(!is_newer("0.1.8", "0.1.8"));
        assert!(!is_newer("0.1.7", "0.1.8"));
    }

    #[test]
    fn linux_package_names_follow_tauri() {
        assert_eq!(linux_package("ingun-kean"), "ing-un-kean");
        assert_eq!(linux_package("ingun-office"), "ing-un-office");
    }

    #[test]
    fn only_this_projects_release_files_are_used() {
        let rel = serde_json::json!({"assets": [
            {"name": "IngUn-Kean-Windows-x64-Setup.exe", "size": 3,
             "browser_download_url": "https://github.com/erkawit/IngUn-Office/releases/download/v0.1.8/IngUn-Kean-Windows-x64-Setup.exe",
             "digest": "sha256:ABC"},
            {"name": "IngUn-Kid-Windows-x64-Setup.exe", "size": 3,
             "browser_download_url": "https://example.com/IngUn-Kid-Windows-x64-Setup.exe"}
        ]});
        let a = find_asset(&rel, "IngUn-Kean-Windows-x64-Setup.exe").unwrap();
        assert_eq!(a.sha256.as_deref(), Some("abc"));
        assert!(find_asset(&rel, "IngUn-Kid-Windows-x64-Setup.exe").is_none());
    }
}
