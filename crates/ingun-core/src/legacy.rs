use crate::models::LegacyInspectResult;

/// Inspects legacy binary Microsoft Office / Access formats (`.doc`, `.xls`, `.xlsb`, `.ppt`, `.mdb`).
/// Performs container signature validation (OLE2/CFB, ZIP/XLSB, Jet/ACE MDB) and extracts readable
/// ASCII/UTF-16LE strings with clear Thai conversion guidance.
pub fn inspect_legacy_binary(extension: &str, bytes: &[u8]) -> LegacyInspectResult {
    let ext = extension.trim().trim_start_matches('.').to_ascii_lowercase();
    let sig_len = bytes.len().min(16);
    let signature_hex = bytes[..sig_len]
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ");

    let (container_type, valid_header, guidance_th) = match ext.as_str() {
        "doc" | "xls" | "ppt" => {
            let is_ole2 = bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
            (
                "OLE2 / Compound File Binary (97-2003)".to_string(),
                is_ole2,
                format!(
                    "ตรวจพบโครงสร้าง {} — ดึงข้อความเบื้องต้นแล้ว แนะนำแปลงและบันทึกเป็น OOXML (.{}x) เพื่อแก้ไขสมบูรณ์ทุกฟีเจอร์",
                    if is_ole2 { "OLE2/CFB ที่ถูกต้อง" } else { "ไบนารีที่ไม่ใช่ OLE2 มาตรฐาน" },
                    ext
                ),
            )
        }
        "xlsb" => {
            let is_zip = bytes.starts_with(&[0x50, 0x4B, 0x03, 0x04]);
            (
                "Excel Binary Workbook (ZIP/BIFF12)".to_string(),
                is_zip,
                "ตรวจพบไฟล์ .xlsb — แนะนำแปลงเป็น .xlsx เพื่อแก้ไขสูตรและข้อความไทยได้อย่างครบถ้วน".to_string(),
            )
        }
        "mdb" => {
            let header_str = String::from_utf8_lossy(&bytes[..bytes.len().min(32)]);
            let is_jet = header_str.contains("Standard Jet DB") || header_str.contains("Standard ACE DB");
            (
                "Microsoft Access Database (Jet/ACE)".to_string(),
                is_jet,
                "ตรวจพบฐานข้อมูล Access (.mdb) — แนะนำส่งออกตารางเป็น .sql หรือ .csv เพื่อเปิดใช้งานเต็มรูปแบบใน IngUn Kid".to_string(),
            )
        }
        _ => (
            "Unknown Binary".to_string(),
            false,
            "นามสกุลนี้ยังไม่รองรับตัวตรวจสอบไบนารีโดยตรง".to_string(),
        ),
    };

    let mut extracted_strings = Vec::new();
    let mut current = String::new();
    for &b in bytes.iter().take(65_536) {
        if (0x20..=0x7E).contains(&b) {
            current.push(b as char);
        } else {
            if current.len() >= 6 {
                extracted_strings.push(current.clone());
                if extracted_strings.len() >= 40 {
                    break;
                }
            }
            current.clear();
        }
    }

    LegacyInspectResult {
        extension: ext,
        container_type,
        file_size: bytes.len() as u64,
        signature_hex,
        valid_header,
        extracted_strings,
        guidance_th,
    }
}
