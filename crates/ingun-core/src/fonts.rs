//! Fonts shared by the IngUn apps on one computer.
//!
//! IngUn Office imports font files into one folder in the user's application data;
//! IngUn Kean, Kid and Kui read them from there when they start, so a font imported
//! once shows up in all three. Nothing is installed into the operating system and
//! nothing is downloaded. On Android every app has its own storage, so there is no
//! shared folder there (each app imports its own fonts).

use std::path::PathBuf;

/// Largest font file accepted (CJK and Thai families with many glyphs stay well under).
pub const MAX_FONT_BYTES: usize = 40 * 1024 * 1024;

/// The shared font folder, or None where apps cannot share one (Android, iOS).
pub fn shared_fonts_dir() -> Option<PathBuf> {
    if cfg!(any(target_os = "android", target_os = "ios")) {
        return None;
    }
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        crate::platform::home_dir().map(|h| h.join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| crate::platform::home_dir().map(|h| h.join(".local").join("share")))
    }?;
    Some(base.join("IngUn").join("fonts"))
}

/// True when the bytes start like a font: TrueType, OpenType (OTTO), Apple 'true',
/// a TrueType collection, WOFF or WOFF2.
pub fn is_font_bytes(b: &[u8]) -> bool {
    b.len() >= 12 && matches!(&b[..4], [0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf" | b"wOFF" | b"wOF2")
}

fn ext_for(b: &[u8]) -> &'static str {
    match &b[..4] {
        b"OTTO" => "otf",
        b"ttcf" => "ttc",
        b"wOFF" => "woff",
        b"wOF2" => "woff2",
        _ => "ttf",
    }
}

/// A file name inside the folder: no folders, no hidden files.
fn plain_name(name: &str) -> Result<String, String> {
    let n = crate::platform::safe_file_name(name);
    if n.starts_with('.') || n.contains(['/', '\\']) || n == ".." {
        return Err("ชื่อไฟล์ไม่ถูกต้อง".into());
    }
    Ok(n)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SharedFont {
    pub file: String,
    pub size: u64,
}

/// Font files in `dir`, sorted by name.
pub fn list_fonts_in(dir: &std::path::Path) -> Vec<SharedFont> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let file = e.file_name().to_string_lossy().to_string();
            if file.starts_with('.') {
                continue;
            }
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "woff" | "woff2") {
                continue;
            }
            out.push(SharedFont { file, size: e.metadata().map(|m| m.len()).unwrap_or(0) });
        }
    }
    out.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
    out
}

/// Saves a font into `dir`. The same bytes already there are reused, a different file
/// with the same name gets a new name. Returns the stored file name.
pub fn add_font_in(dir: &std::path::Path, name: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_FONT_BYTES {
        return Err(format!("ไฟล์ใหญ่เกิน {} MB", MAX_FONT_BYTES / 1024 / 1024));
    }
    if !is_font_bytes(bytes) {
        return Err("ไม่ใช่ไฟล์แบบอักษร (.ttf .otf .ttc .woff .woff2)".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("สร้างโฟลเดอร์แบบอักษรไม่ได้: {}", e))?;
    let mut file = plain_name(name)?;
    let ext = ext_for(bytes);
    let has_ext = std::path::Path::new(&file).extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false);
    if !has_ext {
        // Phone and web pickers sometimes drop the extension; the bytes say what it is.
        file = format!("{}.{}", file.trim_end_matches('.'), ext);
    }
    let first = dir.join(&file);
    if first.exists() {
        if std::fs::read(&first).map(|b| b == bytes).unwrap_or(false) {
            return Ok(file);
        }
    }
    let dest = crate::platform::unique_path(dir, &file);
    std::fs::write(&dest, bytes).map_err(|e| format!("บันทึกแบบอักษรไม่ได้: {}", e))?;
    Ok(dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(file))
}

pub fn remove_font_in(dir: &std::path::Path, file: &str) -> Result<(), String> {
    let f = plain_name(file)?;
    let p = dir.join(&f);
    if !p.is_file() {
        return Err("ไม่พบไฟล์แบบอักษรนี้".into());
    }
    std::fs::remove_file(p).map_err(|e| format!("ลบไม่ได้: {}", e))
}

pub fn read_font_in(dir: &std::path::Path, file: &str) -> Result<Vec<u8>, String> {
    let f = plain_name(file)?;
    let b = std::fs::read(dir.join(&f)).map_err(|e| format!("อ่านไม่ได้: {}", e))?;
    if !is_font_bytes(&b) {
        return Err("ไฟล์นี้ไม่ใช่แบบอักษร".into());
    }
    Ok(b)
}

fn dir_or_err() -> Result<PathBuf, String> {
    shared_fonts_dir().ok_or_else(|| "อุปกรณ์นี้ไม่มีโฟลเดอร์แบบอักษรกลาง ให้นำเข้าแบบอักษรในแต่ละแอป".to_string())
}

pub fn list_fonts() -> Vec<SharedFont> {
    shared_fonts_dir().map(|d| list_fonts_in(&d)).unwrap_or_default()
}
pub fn add_font(name: &str, bytes: &[u8]) -> Result<String, String> {
    add_font_in(&dir_or_err()?, name, bytes)
}
pub fn remove_font(file: &str) -> Result<(), String> {
    remove_font_in(&dir_or_err()?, file)
}
pub fn read_font(file: &str) -> Result<Vec<u8>, String> {
    read_font_in(&dir_or_err()?, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_are_checked_named_and_kept_apart() {
        let dir = std::env::temp_dir().join(format!("ingun-fonts-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ttf = [0u8, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7];
        assert!(add_font_in(&dir, "x.ttf", b"not a font at all").is_err());
        assert_eq!(add_font_in(&dir, "Sarabun.ttf", &ttf).unwrap(), "Sarabun.ttf");
        assert_eq!(add_font_in(&dir, "Sarabun.ttf", &ttf).unwrap(), "Sarabun.ttf", "same bytes reuse the file");
        let mut other = ttf;
        other[12] = 9;
        assert_eq!(add_font_in(&dir, "Sarabun.ttf", &other).unwrap(), "Sarabun (2).ttf");
        assert_eq!(add_font_in(&dir, "noext", b"OTTO\0\0\0\0\0\0\0\0").unwrap(), "noext.otf");
        assert_eq!(add_font_in(&dir, "../../evil.ttf", &ttf).unwrap(), "_.._evil.ttf");
        assert_eq!(list_fonts_in(&dir).len(), 4);
        assert!(read_font_in(&dir, "../Sarabun.ttf").is_err());
        remove_font_in(&dir, "Sarabun (2).ttf").unwrap();
        assert_eq!(list_fonts_in(&dir).len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Base64 forms for the apps' web views.
pub fn add_font_b64(name: &str, data_b64: &str) -> Result<String, String> {
    use base64::Engine;
    let b64 = data_b64.rsplit(',').next().unwrap_or(data_b64);
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|_| "ข้อมูลไฟล์เสีย".to_string())?;
    add_font(name, &bytes)
}
pub fn read_font_b64(file: &str) -> Result<String, String> {
    use base64::Engine;
    Ok(base64::engine::general_purpose::STANDARD.encode(read_font(file)?))
}
