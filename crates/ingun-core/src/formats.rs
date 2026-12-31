use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppId {
    Kean,
    Kid,
    Kui,
    Office,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportTier {
    /// Full native read & write implemented in pure Rust
    NativeReadWrite,
    /// Structured import/export & editing (e.g. PDF inspection, metadata detection, overlay/block editing)
    InspectAndEdit,
    /// Legacy binary format: header/OLE2/CFB metadata inspection & conversion guidance
    LegacyInspect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatSpec {
    pub extension: String,
    pub app: AppId,
    pub label: String,
    pub mime_type: String,
    pub tier: SupportTier,
    pub note: String,
}

pub fn supported_formats() -> Vec<FormatSpec> {
    vec![
        // IngUn Kean (Word)
        fmt("docx", AppId::Kean, "Word Document (OOXML)", "application/vnd.openxmlformats-officedocument.wordprocessingml.document", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนเต็มรูปแบบ พร้อมจัดกระจายแบบไทย"),
        fmt("docm", AppId::Kean, "Word Macro-Enabled Document", "application/vnd.ms-word.document.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนเนื้อหา (ไม่รันมาโครเพื่อความปลอดภัย)"),
        fmt("dotx", AppId::Kean, "Word Template", "application/vnd.openxmlformats-officedocument.wordprocessingml.template", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนแม่แบบเอกสาร"),
        fmt("dotm", AppId::Kean, "Word Macro-Enabled Template", "application/vnd.ms-word.template.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนแม่แบบ (ไม่รันมาโคร)"),
        fmt("doc", AppId::Kean, "Word 97-2003 Binary", "application/msword", SupportTier::LegacyInspect, "ตรวจสอบหัวไฟล์ OLE2/CFB และดึงข้อความเบื้องต้น แนะนำบันทึกเป็น .docx"),

        // IngUn Kid (Excel)
        fmt("xlsx", AppId::Kid, "Excel Workbook (OOXML)", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนหลายชีต สูตร และข้อความไทย"),
        fmt("xlsm", AppId::Kid, "Excel Macro-Enabled Workbook", "application/vnd.ms-excel.sheet.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนข้อมูลและสูตร (ไม่รันมาโคร)"),
        fmt("xltx", AppId::Kid, "Excel Template", "application/vnd.openxmlformats-officedocument.spreadsheetml.template", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนแม่แบบตารางคำนวณ"),
        fmt("xltm", AppId::Kid, "Excel Macro-Enabled Template", "application/vnd.ms-excel.template.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนแม่แบบ (ไม่รันมาโคร)"),
        fmt("sql", AppId::Kid, "SQL Script / Table Dump", "application/sql", SupportTier::NativeReadWrite, "นำเข้า CREATE TABLE / INSERT INTO และส่งออกเป็น SQL"),
        fmt("csv", AppId::Kid, "CSV (UTF-8 Thai)", "text/csv", SupportTier::NativeReadWrite, "นำเข้า/ส่งออกตารางภาษาไทยแบบ UTF-8"),
        fmt("xls", AppId::Kid, "Excel 97-2003 Binary", "application/vnd.ms-excel", SupportTier::LegacyInspect, "ตรวจสอบหัวไฟล์ OLE2/CFB และดึงโครงสร้างเบื้องต้น"),
        fmt("xlsb", AppId::Kid, "Excel Binary Workbook", "application/vnd.ms-excel.sheet.binary.macroEnabled.12", SupportTier::LegacyInspect, "ตรวจสอบไฟล์ ZIP/Binary OOXML และแนะนำแปลงเป็น .xlsx"),
        fmt("mdb", AppId::Kid, "Microsoft Access Database", "application/x-msaccess", SupportTier::LegacyInspect, "ตรวจสอบหัวไฟล์ Jet/ACE DB และแนะนำส่งออก SQL/CSV"),

        // IngUn Kui (PowerPoint + Canva + PDF)
        fmt("pptx", AppId::Kui, "PowerPoint Presentation", "application/vnd.openxmlformats-officedocument.presentationml.presentation", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนสไลด์ เลย์เอาต์ Canva และข้อความไทย"),
        fmt("pptm", AppId::Kui, "PowerPoint Macro-Enabled", "application/vnd.ms-powerpoint.presentation.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนสไลด์ (ไม่รันมาโคร)"),
        fmt("potx", AppId::Kui, "PowerPoint Template", "application/vnd.openxmlformats-officedocument.presentationml.template", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนแม่แบบสไลด์"),
        fmt("potm", AppId::Kui, "PowerPoint Macro Template", "application/vnd.ms-powerpoint.template.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับอ่าน/เขียนแม่แบบสไลด์ (ไม่รันมาโคร)"),
        fmt("ppsx", AppId::Kui, "PowerPoint Show", "application/vnd.openxmlformats-officedocument.presentationml.slideshow", SupportTier::NativeReadWrite, "รองรับเปิด/บันทึกสไลด์โชว์"),
        fmt("ppsm", AppId::Kui, "PowerPoint Macro Show", "application/vnd.ms-powerpoint.slideshow.macroEnabled.12", SupportTier::NativeReadWrite, "รองรับเปิด/บันทึกสไลด์โชว์ (ไม่รันมาโคร)"),
        fmt("ppt", AppId::Kui, "PowerPoint 97-2003 Binary", "application/vnd.ms-powerpoint", SupportTier::LegacyInspect, "ตรวจสอบหัวไฟล์ OLE2/CFB และดึงข้อความเบื้องต้น"),
        fmt("pdf", AppId::Kui, "Portable Document Format (All Standards)", "application/pdf", SupportTier::InspectAndEdit, "ตรวจจับโปรแกรมต้นทาง (Word/Excel/PPT/Kean/Kid/Kui) และแก้ไขบล็อกข้อความ/หน้ากระดาษ"),
    ]
}

fn fmt(
    extension: &str,
    app: AppId,
    label: &str,
    mime_type: &str,
    tier: SupportTier,
    note: &str,
) -> FormatSpec {
    FormatSpec {
        extension: extension.to_string(),
        app,
        label: label.to_string(),
        mime_type: mime_type.to_string(),
        tier,
        note: note.to_string(),
    }
}

pub fn lookup_extension(ext: &str) -> Option<FormatSpec> {
    let norm = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    supported_formats().into_iter().find(|f| f.extension == norm)
}
