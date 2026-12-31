//! Small helpers the four apps share so they behave the same on Windows, macOS, Linux and
//! Android (no Tauri dependency here; the apps pass in the folders Tauri resolves).

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A file name that is safe on every platform: no folders, no characters Windows refuses.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "IngUn-document".to_string()
    } else {
        trimmed.chars().take(180).collect()
    }
}

/// `dir/name.ext`, or `dir/name (2).ext` … if that file already exists.
pub fn unique_path(dir: &Path, filename: &str) -> PathBuf {
    let first = dir.join(filename);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match filename.rfind('.') {
        Some(i) if i > 0 => (&filename[..i], &filename[i..]),
        _ => (filename, ""),
    };
    for n in 2..10_000 {
        let p = dir.join(format!("{} ({}){}", stem, n, ext));
        if !p.exists() {
            return p;
        }
    }
    first
}

/// Writes `bytes` to the first folder that works, without overwriting an existing file.
pub fn save_bytes(dirs: &[PathBuf], filename: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let name = safe_file_name(filename);
    let mut last_err = io::Error::new(io::ErrorKind::NotFound, "no folder to save into");
    for dir in dirs {
        if std::fs::create_dir_all(dir).is_err() {
            continue;
        }
        let dest = unique_path(dir, &name);
        match std::fs::write(&dest, bytes) {
            Ok(()) => return Ok(dest),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// The user's home folder on every desktop platform.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Opens a file with the system's default app (PDF viewer, Word, …).
pub fn open_with_system(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(path);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("explorer");
        c.arg(path);
        c
    };
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android"), not(target_os = "ios")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = path;
        return Err("เปิดไฟล์ด้วยแอปอื่นจากตรงนี้ยังทำไม่ได้บนมือถือ".to_string());
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Writes a PDF to the temp folder and opens it for printing: Preview on macOS, the default
/// PDF viewer on Windows and Linux. Returns a message for the user.
pub fn open_pdf_for_printing(kind: &str, title: &str, bytes: &[u8]) -> Result<String, String> {
    let name = format!("ingun-{}-print-{}.pdf", kind, safe_file_name(title));
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Preview"])
            .arg(&path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok("เปิดหน้าต่างพิมพ์ผ่าน Preview แล้ว กด Cmd+P เพื่อสั่งพิมพ์".to_string());
    }
    #[cfg(not(target_os = "macos"))]
    {
        match open_with_system(&path) {
            Ok(()) => Ok("เปิด PDF ในโปรแกรมอ่าน PDF แล้ว กด Ctrl+P เพื่อสั่งพิมพ์".to_string()),
            Err(_) => Ok(format!("บันทึก PDF สำหรับพิมพ์ไว้ที่ {}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe_everywhere() {
        assert_eq!(safe_file_name("../บันทึก:ข้อความ?.docx"), "_บันทึก_ข้อความ_.docx");
        assert_eq!(safe_file_name("   "), "IngUn-document");
    }

    #[test]
    fn saving_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("ingun-platform-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = save_bytes(&[dir.clone()], "เอกสาร.docx", b"1").unwrap();
        let b = save_bytes(&[dir.clone()], "เอกสาร.docx", b"2").unwrap();
        assert_ne!(a, b);
        assert!(b.file_name().unwrap().to_string_lossy().contains("(2)"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
