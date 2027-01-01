//! The installer's own screens, shown when an IngUn app is started as its own
//! installer. It follows IngUn Explorer:
//!
//! - Windows: the setup program (NSIS) unpacks the app and starts it with
//!   `--setup --exe=<setup program> --dir=<folder> --old=<0|1>`, see
//!   installer/windows/ingun-setup.nsh. These screens then run the setup
//!   program again with `/S`, which does the actual work without a window.
//!   If the screens can't start, the setup program shows its own pages.
//! - macOS: started from its disk image, or from the hidden place where macOS
//!   runs downloaded apps that were never moved, the app copies itself to
//!   Applications.
//! - `--setup-preview` shows the screens anywhere without installing, for
//!   checking how they look (`--setup-preview=fail` ends with an error).
//!
//! The screens themselves are setup/index.html in each app's ui folder.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Windows {
        setup: PathBuf,
    },
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Mac {
        bundle: PathBuf,
    },
    Preview {
        fail: bool,
        auto: bool,
    },
}

/// What the installer was asked to do.
#[derive(Clone, Debug)]
pub struct Setup {
    kind: Kind,
    dir: PathBuf,
    old: bool,
}

impl Setup {
    /// The installer's job when this run is one, or None for a normal start.
    /// `product` is the app's name, as its disk image is named after it.
    pub fn requested(product: &str) -> Option<Setup> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Some(s) = from_args(&args, product) {
            return Some(s);
        }
        mac_setup(product)
    }
}

fn from_args(args: &[String], product: &str) -> Option<Setup> {
    let value = |key: &str| {
        let prefix = format!("--{key}=");
        args.iter()
            .find_map(|a| a.strip_prefix(&prefix).map(str::to_string))
    };
    if let Some(a) = args.iter().find(|a| a.starts_with("--setup-preview")) {
        return Some(Setup {
            kind: Kind::Preview {
                fail: a.ends_with("=fail"),
                auto: a.ends_with("=auto"),
            },
            dir: PathBuf::from(format!(r"C:\Users\ingun\AppData\Local\{product}")),
            old: false,
        });
    }
    if !args.iter().any(|a| a == "--setup") || !cfg!(windows) {
        return None;
    }
    let setup = PathBuf::from(value("exe")?);
    let dir = value("dir").filter(|d| !d.trim().is_empty())?;
    Some(Setup {
        kind: Kind::Windows { setup },
        dir: PathBuf::from(dir),
        old: value("old").as_deref() == Some("1"),
    })
}

/// Started from the disk image or from where macOS keeps apps that were
/// downloaded and never moved: then the app installs itself.
#[cfg(target_os = "macos")]
fn mac_setup(product: &str) -> Option<Setup> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?.to_path_buf();
    if bundle.extension().and_then(|e| e.to_str()) != Some("app") {
        return None;
    }
    let path = bundle.to_string_lossy();
    let forced = std::env::var("INGUN_SETUP").as_deref() == Ok("1");
    let on_image = path.starts_with(&format!("/Volumes/{product}"));
    if !(forced || on_image || path.contains("/AppTranslocation/")) {
        return None;
    }
    let dir = mac_target();
    let old = dir.join(format!("{product}.app")).exists();
    Some(Setup {
        kind: Kind::Mac { bundle },
        dir,
        old,
    })
}

#[cfg(not(target_os = "macos"))]
fn mac_setup(_product: &str) -> Option<Setup> {
    None
}

/// People without administrator rights get their own Applications folder.
#[cfg(target_os = "macos")]
fn mac_target() -> PathBuf {
    let probe = Path::new("/Applications").join(format!(".ingun-{}", std::process::id()));
    if std::fs::create_dir(&probe).is_ok() {
        let _ = std::fs::remove_dir(&probe);
        return PathBuf::from("/Applications");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/Applications"));
    home.join("Applications")
}

struct State {
    setup: Setup,
    app: &'static str,
    product: String,
    version: String,
    busy: Mutex<bool>,
    installed: Mutex<Option<PathBuf>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    app: &'static str,
    name: String,
    version: String,
    platform: &'static str,
    dir: String,
    updating: bool,
    has_options: bool,
    /// Preview only: press Install by itself, for checking the whole run.
    auto: bool,
}

/// Shows the installer instead of the app. `app` is kean, kid, kui or office.
pub fn run(setup: Setup, mut context: tauri::Context<tauri::Wry>, app: &'static str) {
    // The app's own window stays closed: only the installer opens.
    context.config_mut().app.windows.clear();
    let product = context.package_info().name.clone();
    let version = context.package_info().version.to_string();
    let title = format!("ติดตั้ง {product}");
    let state = State {
        setup,
        app,
        product,
        version,
        busy: Mutex::new(false),
        installed: Mutex::new(None),
    };
    let result = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            setup_info,
            setup_window,
            setup_pick_folder,
            setup_install,
            setup_launch
        ])
        .setup(move |app| {
            let b =
                WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("setup/index.html".into()))
                    .title(&title)
                    .inner_size(920.0, 580.0)
                    .resizable(false)
                    .maximizable(false)
                    .center()
                    .focused(true);
            // The window draws its own title strip, as IngUn Explorer's does.
            #[cfg(target_os = "macos")]
            let b = b
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true);
            #[cfg(not(target_os = "macos"))]
            let b = b.decorations(false);
            b.build()?;
            Ok(())
        })
        .run(context);
    if result.is_err() {
        // The setup program then shows its own pages.
        std::process::exit(2);
    }
}

#[tauri::command]
fn setup_info(state: tauri::State<'_, State>) -> Info {
    let s = &state.setup;
    let platform = match s.kind {
        Kind::Windows { .. } => "windows",
        Kind::Mac { .. } => "mac",
        Kind::Preview { .. } => "preview",
    };
    Info {
        auto: matches!(s.kind, Kind::Preview { auto: true, .. }),
        app: state.app,
        name: state.product.clone(),
        version: state.version.clone(),
        platform,
        dir: s.dir.to_string_lossy().to_string(),
        updating: s.old,
        has_options: !matches!(s.kind, Kind::Mac { .. }),
    }
}

/// Moves, minimizes or closes the window, whose own frame is hidden.
#[tauri::command]
fn setup_window(window: tauri::WebviewWindow, state: tauri::State<'_, State>, action: String) {
    match action.as_str() {
        "drag" => {
            let _ = window.start_dragging();
        }
        "minimize" => {
            let _ = window.minimize();
        }
        "close" => {
            if !*state.busy.lock().unwrap() {
                window.app_handle().exit(0);
            }
        }
        _ => {}
    }
}

#[tauri::command]
fn setup_pick_folder(window: tauri::WebviewWindow, current: String) -> Option<String> {
    #[cfg(windows)]
    {
        let owner = window.hwnd().ok().map(|h| h.0 as isize);
        return win::pick_folder(&current, owner);
    }
    #[cfg(not(windows))]
    {
        let _ = (window, current);
        None
    }
}

#[tauri::command(async)]
fn setup_install(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    dir: Option<String>,
    shortcut: bool,
) -> Result<String, String> {
    {
        let mut busy = state.busy.lock().unwrap();
        if *busy {
            return Err("กำลังติดตั้งอยู่".into());
        }
        *busy = true;
    }
    let report = |v: f64| {
        let _ = app.emit("setup-progress", v.clamp(0.0, 1.0));
    };
    let setup = &state.setup;
    let dir = dir
        .map(|d| PathBuf::from(d.trim()))
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| setup.dir.clone());
    let result = match &setup.kind {
        Kind::Windows { setup } => install_windows(setup, &dir, shortcut, report),
        Kind::Mac { bundle } => install_mac(bundle, &dir, &state.product, report),
        Kind::Preview { fail, .. } => preview(*fail, &dir, report),
    };
    *state.busy.lock().unwrap() = false;
    let installed = result?;
    let shown = installed.to_string_lossy().to_string();
    *state.installed.lock().unwrap() = Some(installed);
    Ok(shown)
}

/// Opens the installed app and closes the installer.
#[tauri::command]
fn setup_launch(app: tauri::AppHandle, state: tauri::State<'_, State>) -> Result<(), String> {
    let installed = state.installed.lock().unwrap().clone();
    let Some(target) = installed else {
        return Err("ยังไม่ได้ติดตั้ง".into());
    };
    match &state.setup.kind {
        Kind::Windows { .. } => {
            let exe = main_exe(&target).ok_or("ไม่พบไฟล์โปรแกรมในโฟลเดอร์ที่ติดตั้ง")?;
            Command::new(&exe)
                .current_dir(&target)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Kind::Mac { .. } => {
            // -n: this installer is the same app, and it is still open.
            Command::new("/usr/bin/open")
                .arg("-n")
                .arg(&target)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Kind::Preview { .. } => {}
    }
    // Leaving at once would let another window come to the front.
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(1200));
        app.exit(0);
    });
    Ok(())
}

/// Checks that the folder can be written before the setup program runs, so
/// the reason can be told in words.
fn check_writable(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| no_write(dir, &e))?;
    let probe = dir.join(format!(".ingun-setup-{}", std::process::id()));
    std::fs::write(&probe, b"").map_err(|e| no_write(dir, &e))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn no_write(dir: &Path, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "ไม่มีสิทธิ์เขียนโฟลเดอร์ {} กรุณาเลือกโฟลเดอร์อื่นในตัวเลือก",
            dir.display()
        )
    } else {
        format!("เขียนโฟลเดอร์ {} ไม่ได้: {e}", dir.display())
    }
}

/// Bytes written under `dir` since `since`, for the progress bar.
fn written_since(dir: &Path, since: SystemTime, depth: u32) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in entries.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            if depth > 0 {
                n += written_since(&e.path(), since, depth - 1);
            }
        } else if meta.modified().map(|m| m >= since).unwrap_or(false) {
            n += meta.len();
        }
    }
    n
}

/// How far the work has come: the files written so far, and never a bar that
/// stands still while the setup program is busy.
fn estimate(written: u64, total: u64, started: Instant) -> f64 {
    let by_size = written as f64 / total.max(1) as f64 * 0.92;
    let secs = started.elapsed().as_secs_f64();
    let by_time = 0.6 * (1.0 - (-secs / 6.0).exp());
    by_size.max(by_time).min(0.97)
}

/// The installed app: the largest program in the folder apart from the
/// uninstaller.
fn main_exe(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
                && !p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("uninstall.exe"))
                    .unwrap_or(true)
        })
        .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0))
}

#[cfg(windows)]
fn with_install_folder(cmd: &mut Command, dir: &Path) {
    use std::os::windows::process::CommandExt;
    // NSIS reads /D= only as the last argument and without quotes, even when
    // the folder has spaces in its name.
    cmd.raw_arg(format!("/D={}", dir.display()));
}

#[cfg(not(windows))]
fn with_install_folder(cmd: &mut Command, dir: &Path) {
    cmd.arg(format!("/D={}", dir.display()));
}

fn install_windows(
    setup: &Path,
    dir: &Path,
    shortcut: bool,
    report: impl Fn(f64),
) -> Result<PathBuf, String> {
    check_writable(dir)?;
    report(0.02);
    let since = SystemTime::now() - Duration::from_secs(2);
    let started = Instant::now();
    let total = std::env::current_exe()
        .and_then(|e| e.metadata())
        .map(|m| m.len())
        .unwrap_or(20 << 20);
    let mut cmd = Command::new(setup);
    cmd.arg("/S");
    if !shortcut {
        cmd.arg("/NS");
    }
    with_install_folder(&mut cmd, dir);
    let mut child = cmd.spawn().map_err(|e| format!("เปิดตัวติดตั้งไม่ได้: {e}"))?;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None => {
                report(estimate(written_since(dir, since, 3), total, started));
                thread::sleep(Duration::from_millis(120));
            }
        }
    };
    match status.code() {
        Some(0) => {}
        Some(1) => return Err("การติดตั้งถูกยกเลิก".into()),
        Some(code) => {
            return Err(format!(
                "ตัวติดตั้งหยุดกลางคัน (รหัส {code}) ลองปิดโปรแกรมนี้ที่เปิดค้างไว้แล้วลองอีกครั้ง"
            ))
        }
        None => return Err("ตัวติดตั้งหยุดกลางคัน".into()),
    }
    if main_exe(dir).is_none() {
        return Err(format!("ไม่พบโปรแกรมใน {} หลังติดตั้ง", dir.display()));
    }
    report(1.0);
    Ok(dir.to_path_buf())
}

fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in entries.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else {
            continue;
        };
        if meta.is_dir() {
            n += dir_size(&e.path());
        } else {
            n += meta.len();
        }
    }
    n
}

/// Copies the app from the disk image to Applications, replacing an older copy.
fn install_mac(
    bundle: &Path,
    dir: &Path,
    product: &str,
    report: impl Fn(f64),
) -> Result<PathBuf, String> {
    let name = format!("{product}.app");
    let to = dir.join(&name);
    std::fs::create_dir_all(dir).map_err(|e| no_write(dir, &e))?;
    let work = dir.join(format!(".ingun-{}", std::process::id()));
    std::fs::create_dir_all(&work).map_err(|e| no_write(dir, &e))?;
    let fresh = work.join(&name);
    let old = work.join("old.app");
    let total = dir_size(bundle).max(1);
    let result = (|| {
        // The person already let macOS open this copy, so the installed one
        // does not ask again.
        let mut child = Command::new("/usr/bin/ditto")
            .arg("--noqtn")
            .arg(bundle)
            .arg(&fresh)
            .spawn()
            .map_err(|e| e.to_string())?;
        let status = loop {
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(s) => break s,
                None => {
                    report((dir_size(&fresh) as f64 / total as f64).min(0.98));
                    thread::sleep(Duration::from_millis(100));
                }
            }
        };
        if !status.success() {
            return Err("คัดลอกโปรแกรมไม่สำเร็จ".to_string());
        }
        let had = to.exists();
        let swapped = (|| -> std::io::Result<()> {
            if had {
                std::fs::rename(&to, &old)?;
            }
            std::fs::rename(&fresh, &to)
        })();
        if swapped.is_err() {
            if !to.exists() && old.exists() {
                let _ = std::fs::rename(&old, &to);
            }
            if !had {
                return Err(format!("วางโปรแกรมใน {} ไม่ได้", dir.display()));
            }
            // A copy installed by another account takes a password to replace.
            let q = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"));
            let sh = format!("/bin/rm -rf {} && /bin/mv {} {}", q(&to), q(&fresh), q(&to));
            let out = Command::new("/usr/bin/osascript")
                .args([
                    "-e",
                    "on run argv",
                    "-e",
                    "do shell script (item 1 of argv) with administrator privileges",
                    "-e",
                    "end run",
                ])
                .arg(&sh)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                let text = String::from_utf8_lossy(&out.stderr);
                return Err(if text.contains("-128") {
                    "ยกเลิกแล้ว".to_string()
                } else {
                    "macOS ไม่ให้แทนที่โปรแกรมเดิม กรุณาอนุญาตใน System Settings › Privacy & Security › App Management แล้วลองอีกครั้ง".to_string()
                });
            }
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&work);
    result?;
    report(1.0);
    Ok(to)
}

fn preview(fail: bool, dir: &Path, report: impl Fn(f64)) -> Result<PathBuf, String> {
    for i in 0..=100 {
        report(i as f64 / 100.0);
        thread::sleep(Duration::from_millis(35));
        if fail && i == 64 {
            return Err("ดิสก์เต็ม".into());
        }
    }
    Ok(dir.to_path_buf())
}

#[cfg(windows)]
mod win {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };

    /// Windows' own folder picker, opened in the folder above `current`.
    pub fn pick_folder(current: &str, owner: Option<isize>) -> Option<String> {
        unsafe {
            // Already set up on the window's thread; this only makes sure.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let options = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .ok()?;
            let start = std::path::Path::new(current);
            let start = start.parent().filter(|p| p.exists()).unwrap_or(start);
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                &HSTRING::from(start.as_os_str()),
                None,
            ) {
                let _ = dialog.SetFolder(&item);
            }
            let owner = owner.map(|h| HWND(h as *mut core::ffi::c_void));
            dialog.Show(owner).ok()?;
            let item = dialog.GetResult().ok()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
            path
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_normal_start_is_not_setup() {
        assert!(from_args(&args(&[]), "IngUn Kean").is_none());
        assert!(from_args(&args(&["report.docx"]), "IngUn Kean").is_none());
    }

    #[test]
    fn preview_works_everywhere() {
        let s = from_args(&args(&["--setup-preview=fail"]), "IngUn Kean").unwrap();
        assert_eq!(
            s.kind,
            Kind::Preview {
                fail: true,
                auto: false
            }
        );
    }

    #[test]
    fn windows_setup_reads_its_arguments() {
        let s = from_args(
            &args(&[
                "--setup",
                r"--exe=C:\T\IngUn-Kean-Setup.exe",
                r"--dir=C:\Users\a b\AppData\Local\IngUn Kean",
                "--old=1",
            ]),
            "IngUn Kean",
        );
        if cfg!(windows) {
            let s = s.unwrap();
            assert!(s.old);
            assert_eq!(
                s.dir,
                PathBuf::from(r"C:\Users\a b\AppData\Local\IngUn Kean")
            );
        } else {
            assert!(s.is_none());
        }
    }

    #[test]
    fn progress_moves_and_stops_short_of_the_end() {
        let t = Instant::now();
        assert!(estimate(0, 100, t) < 0.05);
        assert!(estimate(50, 100, t) > 0.4);
        assert!(estimate(500, 100, t) <= 0.97);
    }
}
