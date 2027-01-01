//! What Kean, Kid and Kui need from the computer itself, on Windows, macOS and Linux:
//!
//! * the system's own **Save** dialog, so the user chooses where a file goes;
//! * **printing the page to a PDF file** with the webview that shows it, so the PDF is
//!   exactly what is on screen (Thai shaping, fonts, tables, pictures), through
//!   WebView2's `PrintToPdf` on Windows, an `NSPrintOperation` that saves to a file on
//!   macOS, and a WebKitGTK print operation to the "Print to File" printer on Linux;
//! * the **names of the fonts installed** on the computer, read from the font files on
//!   disk (nothing goes over the network).
//!
//! Printing on paper needs nothing here: `window.print()` opens the system's print
//! dialog in every desktop webview. On Android and iOS these commands answer with an
//! error and the apps use the phone's own print screen instead.

use serde::Deserialize;

/// Size of the paper and of its margins, in inches.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSpec {
    pub width_in: f64,
    pub height_in: f64,
    #[serde(default)]
    pub margin_in: f64,
}

impl PageSpec {
    fn checked(self) -> Result<Self, String> {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        if !ok(self.width_in, 1.0, 60.0) || !ok(self.height_in, 1.0, 60.0) || !ok(self.margin_in, 0.0, 3.0) {
            return Err("ขนาดกระดาษไม่ถูกต้อง".into());
        }
        Ok(self)
    }
}

/// File types the Save dialog offers: (label, extension).
fn filter_for(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "docx" => ("เอกสาร Word (.docx)", "docx"),
        "xlsx" => ("สมุดงาน Excel (.xlsx)", "xlsx"),
        "pptx" => ("งานนำเสนอ PowerPoint (.pptx)", "pptx"),
        _ => ("เอกสาร PDF (.pdf)", "pdf"),
    }
}

/// A file name without characters that no file system accepts.
fn clean_file_name(name: &str, ext: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .trim_end_matches('.')
        .to_string();
    if s.is_empty() {
        s = "เอกสาร".into();
    }
    let dot = format!(".{ext}");
    if !s.to_lowercase().ends_with(&dot) {
        s.push_str(&dot);
    }
    s
}

/// The chosen path, with the extension added when the user left it out.
fn with_extension(path: std::path::PathBuf, ext: &str) -> std::path::PathBuf {
    let has = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case(ext))
        .unwrap_or(false);
    if has {
        path
    } else {
        let mut s = path.into_os_string();
        s.push(format!(".{ext}"));
        s.into()
    }
}

/// Paths the user chose in a Save dialog during this run: only these can be written
/// with `office_write_file`, so the page can never write anywhere else.
fn approved() -> &'static std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>> {
    static SET: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>>> = std::sync::OnceLock::new();
    SET.get_or_init(Default::default)
}

/// The commands each app registers with `tauri::generate_handler!`, as
/// `ingun_desktop::commands::office_save_dialog` and so on. (Tauri commands of a
/// library live in a module of their own.)
pub mod commands {
    use super::{clean_file_name, desktop, filter_for, with_extension, PageSpec};

    // ---------------------------------------------------------------------------------
    // Save dialog
    // ---------------------------------------------------------------------------------

    /// Shows the system's Save dialog over the app's window. Answers the chosen path, or
    /// `None` when the user cancels.
    #[tauri::command]
    pub async fn office_save_dialog(
        window: tauri::WebviewWindow,
        name: String,
        kind: String,
    ) -> Result<Option<String>, String> {
        let (label, ext) = filter_for(&kind);
        let file_name = clean_file_name(&name, ext);
        let picked = desktop::save_dialog(window, file_name, label, ext).await?;
        let picked = picked.map(|p| with_extension(p, ext));
        if let Some(p) = &picked {
            if let Ok(mut set) = super::approved().lock() {
                set.insert(p.clone());
            }
        }
        Ok(picked.map(|p| p.to_string_lossy().into_owned()))
    }

    /// A file picked in the system's Open dialog: its path (later saves go back to it)
    /// and its bytes.
    #[derive(serde::Serialize)]
    pub struct OpenedFile {
        path: String,
        name: String,
        data_b64: String,
    }

    /// Shows the system's Open dialog for the given extensions and reads the chosen
    /// file. Saving goes back to the same file afterwards, as in Microsoft Office.
    #[tauri::command]
    pub async fn office_open_dialog(
        window: tauri::WebviewWindow,
        label: String,
        exts: Vec<String>,
    ) -> Result<Option<OpenedFile>, String> {
        use base64::Engine as _;
        let exts: Vec<String> = exts
            .into_iter()
            .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .collect();
        let Some(path) = desktop::open_dialog(window, label, exts).await? else {
            return Ok(None);
        };
        let p2 = path.clone();
        let bytes = tauri::async_runtime::spawn_blocking(move || std::fs::read(&p2))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("เปิดไฟล์ไม่ได้: {e}"))?;
        if let Ok(mut set) = super::approved().lock() {
            set.insert(path.clone());
        }
        Ok(Some(OpenedFile {
            name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
            data_b64: base64::engine::general_purpose::STANDARD.encode(bytes),
        }))
    }

    /// Writes a document the app made (base64) to a path the user chose in the Save
    /// dialog during this run. The file is written next to it first and then moved in
    /// place, so a failed save never leaves half a file.
    #[tauri::command]
    pub async fn office_write_file(path: String, data_b64: String) -> Result<String, String> {
        use base64::Engine as _;
        let path = std::path::PathBuf::from(path);
        let allowed = super::approved().lock().map(|s| s.contains(&path)).unwrap_or(false);
        if !allowed {
            return Err("เลือกที่บันทึกก่อน".into());
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data_b64.trim())
            .map_err(|e| e.to_string())?;
        let tmp = path.with_extension("ingun-saving");
        std::fs::write(&tmp, &bytes).map_err(|e| format!("บันทึกไม่สำเร็จ: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("บันทึกไม่สำเร็จ: {e}")
        })?;
        Ok(path.to_string_lossy().into_owned())
    }

    // ---------------------------------------------------------------------------------
    // Print to PDF
    // ---------------------------------------------------------------------------------

    /// Prints what the webview shows (its print stylesheet) into a PDF file at `path`.
    #[tauri::command]
    pub async fn office_print_to_pdf(webview: tauri::Webview, path: String, page: PageSpec) -> Result<String, String> {
        let page = page.checked()?;
        let path = std::path::PathBuf::from(path);
        if path.as_os_str().is_empty() || !path.is_absolute() {
            return Err("ไม่ได้เลือกที่บันทึก".into());
        }
        desktop::print_to_pdf(webview, path.clone(), page).await?;
        Ok(path.to_string_lossy().into_owned())
    }

    // ---------------------------------------------------------------------------------
    // Fonts installed on the computer
    // ---------------------------------------------------------------------------------

    /// Family names of the fonts installed on the computer, sorted, without hidden system
    /// faces (names that start with a dot on macOS).
    #[tauri::command]
    pub async fn office_system_fonts() -> Result<Vec<String>, String> {
        desktop::system_fonts().await
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop {
    use super::PageSpec;
    use std::path::PathBuf;
    use std::sync::{mpsc, OnceLock};
    use std::time::{Duration, Instant};

    pub async fn save_dialog(
        window: tauri::WebviewWindow,
        file_name: String,
        label: &'static str,
        ext: &'static str,
    ) -> Result<Option<PathBuf>, String> {
        let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
        let parent = window.clone();
        // rfd needs the main thread to create the dialog (GTK on Linux, AppKit on macOS);
        // the answer is awaited on a thread of its own, as Tauri's dialog plugin does.
        window
            .run_on_main_thread(move || {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("บันทึกเป็น")
                    .set_file_name(&file_name)
                    .add_filter(label, &[ext])
                    .set_can_create_directories(true)
                    .set_parent(&parent)
                    .save_file();
                std::thread::spawn(move || {
                    let picked = tauri::async_runtime::block_on(dialog).map(|h| h.path().to_path_buf());
                    let _ = tx.send(picked);
                });
            })
            .map_err(|e| e.to_string())?;
        tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten())
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn open_dialog(window: tauri::WebviewWindow, label: String, exts: Vec<String>) -> Result<Option<PathBuf>, String> {
        let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
        let parent = window.clone();
        window
            .run_on_main_thread(move || {
                let refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
                let mut d = rfd::AsyncFileDialog::new().set_title("เปิด").set_parent(&parent);
                if !refs.is_empty() {
                    d = d.add_filter(&label, &refs);
                }
                let dialog = d.pick_file();
                std::thread::spawn(move || {
                    let picked = tauri::async_runtime::block_on(dialog).map(|h| h.path().to_path_buf());
                    let _ = tx.send(picked);
                });
            })
            .map_err(|e| e.to_string())?;
        tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten())
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn print_to_pdf(webview: tauri::Webview, path: PathBuf, page: PageSpec) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() && !dir.is_dir() {
                return Err("ไม่พบโฟลเดอร์ที่เลือก".into());
            }
        }
        // The Save dialog already asked whether to replace the file. Removing it first
        // also lets the wait below tell a finished new file from the old one.
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("เขียนทับไฟล์เดิมไม่ได้: {e}"))?;
        }
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        let target = path.clone();
        webview
            .with_webview(move |pw| platform::start(pw, &target, page, tx))
            .map_err(|e| e.to_string())?;
        let waited = path.clone();
        tauri::async_runtime::spawn_blocking(move || wait_done(rx, &waited))
            .await
            .map_err(|e| e.to_string())?
    }

    /// Waits for the platform's answer, then for the file to be complete on disk.
    fn wait_done(rx: mpsc::Receiver<Result<(), String>>, path: &std::path::Path) -> Result<(), String> {
        let limit = Duration::from_secs(120);
        match rx.recv_timeout(limit) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(format!("สร้างไฟล์ PDF ไม่สำเร็จ: {e}")),
            Err(_) => return Err("สร้างไฟล์ PDF ไม่สำเร็จ: ระบบไม่ตอบกลับ".into()),
        }
        // macOS answers as soon as the print job starts; Windows and Linux when the
        // file is written. Either way, wait until the file exists and stops growing.
        let start = Instant::now();
        let mut last = None;
        let mut stable_since = Instant::now();
        while start.elapsed() < limit {
            let len = std::fs::metadata(path).ok().map(|m| m.len()).filter(|l| *l > 0);
            if len.is_some() && len == last {
                if stable_since.elapsed() >= Duration::from_millis(400) {
                    return Ok(());
                }
            } else {
                last = len;
                stable_since = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("สร้างไฟล์ PDF ไม่สำเร็จ: ไม่พบไฟล์ที่บันทึก".into())
    }

    pub async fn system_fonts() -> Result<Vec<String>, String> {
        static CACHE: OnceLock<Vec<String>> = OnceLock::new();
        if let Some(v) = CACHE.get() {
            return Ok(v.clone());
        }
        let list = tauri::async_runtime::spawn_blocking(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            let mut names = std::collections::BTreeSet::new();
            for face in db.faces() {
                // The first name is the font's own (usually English) family name, the
                // one CSS and Word use.
                if let Some((name, _)) = face.families.first() {
                    let n = name.trim();
                    if !n.is_empty() && !n.starts_with('.') && n.chars().all(|c| !c.is_control()) {
                        names.insert(n.to_string());
                    }
                }
            }
            names.into_iter().collect::<Vec<_>>()
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(CACHE.get_or_init(|| list).clone())
    }

    // -----------------------------------------------------------------------------
    // Windows: WebView2 PrintToPdf
    // -----------------------------------------------------------------------------
    #[cfg(windows)]
    mod platform {
        use super::super::PageSpec;
        use std::sync::mpsc::Sender;
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use webview2_com::PrintToPdfCompletedHandler;
        use windows::core::{Interface, HSTRING};

        pub fn start(pw: tauri::webview::PlatformWebview, path: &std::path::Path, page: PageSpec, done: Sender<Result<(), String>>) {
            let on_done = done.clone();
            let run = || -> windows::core::Result<()> {
                unsafe {
                    let core = pw.controller().CoreWebView2()?;
                    let core7: ICoreWebView2_7 = core.cast()?;
                    let env6: ICoreWebView2Environment6 = core.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
                    let s = env6.CreatePrintSettings()?;
                    s.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
                    s.SetPageWidth(page.width_in)?;
                    s.SetPageHeight(page.height_in)?;
                    s.SetMarginTop(page.margin_in)?;
                    s.SetMarginBottom(page.margin_in)?;
                    s.SetMarginLeft(page.margin_in)?;
                    s.SetMarginRight(page.margin_in)?;
                    s.SetScaleFactor(1.0)?;
                    s.SetShouldPrintBackgrounds(true)?;
                    s.SetShouldPrintHeaderAndFooter(false)?;
                    s.SetShouldPrintSelectionOnly(false)?;
                    let handler = PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
                        let _ = on_done.send(match hr {
                            Err(e) => Err(e.message()),
                            Ok(()) if ok => Ok(()),
                            Ok(()) => Err("WebView2 เขียนไฟล์ไม่สำเร็จ".into()),
                        });
                        Ok(())
                    }));
                    core7.PrintToPdf(&HSTRING::from(path.as_os_str()), &s, &handler)?;
                }
                Ok(())
            };
            if let Err(e) = run() {
                let _ = done.send(Err(e.message()));
            }
        }
    }

    // -----------------------------------------------------------------------------
    // Linux: WebKitGTK print operation to GTK's "Print to File" printer
    // -----------------------------------------------------------------------------
    #[cfg(target_os = "linux")]
    mod platform {
        use super::super::PageSpec;
        use std::sync::mpsc::Sender;
        use webkit2gtk::{PrintOperation, PrintOperationExt};

        pub fn start(pw: tauri::webview::PlatformWebview, path: &std::path::Path, page: PageSpec, done: Sender<Result<(), String>>) {
            let uri = match gtk::glib::filename_to_uri(path, None) {
                Ok(u) => u,
                Err(e) => {
                    let _ = done.send(Err(e.to_string()));
                    return;
                }
            };
            let mm = |inches: f64| inches * 25.4;
            let op = PrintOperation::new(&pw.inner());
            let settings = gtk::PrintSettings::new();
            settings.set_printer("Print to File");
            settings.set(&gtk::PRINT_SETTINGS_OUTPUT_FILE_FORMAT, Some("pdf"));
            settings.set(&gtk::PRINT_SETTINGS_OUTPUT_URI, Some(uri.as_str()));
            let paper = gtk::PaperSize::new_custom("ingun-page", "IngUn", mm(page.width_in), mm(page.height_in), gtk::Unit::Mm);
            settings.set_paper_size(&paper);
            settings.set_orientation(gtk::PageOrientation::Portrait);
            let setup = gtk::PageSetup::new();
            setup.set_paper_size(&paper);
            setup.set_orientation(gtk::PageOrientation::Portrait);
            let m = mm(page.margin_in);
            setup.set_top_margin(m, gtk::Unit::Mm);
            setup.set_bottom_margin(m, gtk::Unit::Mm);
            setup.set_left_margin(m, gtk::Unit::Mm);
            setup.set_right_margin(m, gtk::Unit::Mm);
            op.set_print_settings(&settings);
            op.set_page_setup(&setup);
            let ok = done.clone();
            op.connect_finished(move |_| {
                let _ = ok.send(Ok(()));
            });
            let failed = done;
            op.connect_failed(move |_, e| {
                let _ = failed.send(Err(e.to_string()));
            });
            // No dialog: straight to the file.
            op.print();
        }
    }

    // -----------------------------------------------------------------------------
    // macOS: NSPrintOperation of the WKWebView that saves to a file
    // -----------------------------------------------------------------------------
    #[cfg(target_os = "macos")]
    mod platform {
        use super::super::PageSpec;
        use objc2::runtime::AnyObject;
        use objc2::AllocAnyThread;
        use objc2_app_kit::{NSPrintInfo, NSPrintJobSavingURL, NSPrintSaveJob, NSPrintingPaginationMode, NSWindow};
        use objc2_foundation::{NSSize, NSString, NSURL};
        use objc2_web_kit::WKWebView;
        use std::sync::mpsc::Sender;

        pub fn start(pw: tauri::webview::PlatformWebview, path: &std::path::Path, page: PageSpec, done: Sender<Result<(), String>>) {
            let Some(path_str) = path.to_str() else {
                let _ = done.send(Err("ชื่อไฟล์ไม่ถูกต้อง".into()));
                return;
            };
            unsafe {
                let webview: &WKWebView = &*(pw.inner() as *const WKWebView);
                let window: &NSWindow = &*(pw.ns_window() as *const NSWindow);
                let shared = NSPrintInfo::sharedPrintInfo();
                let info = NSPrintInfo::initWithDictionary(NSPrintInfo::alloc(), &shared.dictionary());
                info.setJobDisposition(NSPrintSaveJob);
                let url = NSURL::fileURLWithPath(&NSString::from_str(path_str));
                let url_obj: &AnyObject = url.as_ref();
                info.dictionary().insert(NSPrintJobSavingURL, url_obj);
                let pt = |inches: f64| inches * 72.0;
                info.setPaperSize(NSSize::new(pt(page.width_in), pt(page.height_in)));
                info.setTopMargin(pt(page.margin_in));
                info.setBottomMargin(pt(page.margin_in));
                info.setLeftMargin(pt(page.margin_in));
                info.setRightMargin(pt(page.margin_in));
                info.setHorizontallyCentered(false);
                info.setVerticallyCentered(false);
                info.setHorizontalPagination(NSPrintingPaginationMode::Automatic);
                info.setVerticalPagination(NSPrintingPaginationMode::Automatic);
                let op = webview.printOperationWithPrintInfo(&info);
                op.setShowsPrintPanel(false);
                op.setShowsProgressPanel(false);
                // A WKWebView print operation draws nothing unless its view has a size.
                if let Some(view) = op.view() {
                    view.setFrame(webview.frame());
                }
                op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                    window,
                    None,
                    None,
                    std::ptr::null_mut(),
                );
            }
            // The job finishes later; the caller waits for the file.
            let _ = done.send(Ok(()));
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
mod desktop {
    use super::PageSpec;
    use std::path::PathBuf;

    const ONLY_DESKTOP: &str = "ใช้ได้บน Windows, macOS และ Linux";

    pub async fn save_dialog(
        _window: tauri::WebviewWindow,
        _file_name: String,
        _label: &'static str,
        _ext: &'static str,
    ) -> Result<Option<PathBuf>, String> {
        Err(ONLY_DESKTOP.into())
    }

    pub async fn print_to_pdf(_webview: tauri::Webview, _path: PathBuf, _page: PageSpec) -> Result<(), String> {
        Err(ONLY_DESKTOP.into())
    }

    pub async fn open_dialog(_window: tauri::WebviewWindow, _label: String, _exts: Vec<String>) -> Result<Option<PathBuf>, String> {
        Err(ONLY_DESKTOP.into())
    }

    pub async fn system_fonts() -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_cleaned_and_get_their_extension() {
        assert_eq!(clean_file_name("บันทึก: รอบ 14/12", "pdf"), "บันทึก  รอบ 14 12.pdf");
        assert_eq!(clean_file_name("report.PDF", "pdf"), "report.PDF");
        assert_eq!(clean_file_name("  ", "docx"), "เอกสาร.docx");
    }

    #[test]
    fn chosen_paths_keep_or_gain_the_extension() {
        let p = with_extension("/tmp/a".into(), "pdf");
        assert_eq!(p, std::path::PathBuf::from("/tmp/a.pdf"));
        let p = with_extension("/tmp/a.Pdf".into(), "pdf");
        assert_eq!(p, std::path::PathBuf::from("/tmp/a.Pdf"));
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[test]
    fn installed_fonts_are_listed_once_and_sorted() {
        let list = tauri::async_runtime::block_on(desktop::system_fonts()).unwrap();
        let mut sorted = list.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(list, sorted);
        assert!(list.iter().all(|n| !n.starts_with('.') && !n.is_empty()));
        eprintln!("{} font families, e.g. {:?}", list.len(), list.iter().take(5).collect::<Vec<_>>());
    }

    #[test]
    fn page_sizes_are_checked() {
        assert!(PageSpec { width_in: 8.27, height_in: 11.69, margin_in: 0.0 }.checked().is_ok());
        assert!(PageSpec { width_in: 0.0, height_in: 11.69, margin_in: 0.0 }.checked().is_err());
        assert!(PageSpec { width_in: 8.27, height_in: f64::NAN, margin_in: 0.0 }.checked().is_err());
    }
}
