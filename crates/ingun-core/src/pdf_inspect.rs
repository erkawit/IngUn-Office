use crate::models::{PdfInspectResult, PdfSourceApp, PdfTextBlock};
use anyhow::{Context, Result};
use lopdf::{Document, Object};

fn decode_pdf_string(obj: &Object) -> Option<String> {
    match obj {
        Object::String(bytes, _) => {
            if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
                let u16s: Vec<u16> = bytes[2..]
                    .chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                Some(String::from_utf16_lossy(&u16s))
            } else {
                Some(String::from_utf8_lossy(bytes).to_string())
            }
        }
        _ => None,
    }
}

pub fn detect_source_app(
    creator: Option<&str>,
    producer: Option<&str>,
    subject: Option<&str>,
    xmp: Option<&str>,
) -> (PdfSourceApp, &'static str, &'static str) {
    let combined = format!(
        "{} {} {} {}",
        creator.unwrap_or(""),
        producer.unwrap_or(""),
        subject.unwrap_or(""),
        xmp.unwrap_or("")
    )
    .to_ascii_lowercase();

    if combined.contains("ingun kean") || combined.contains("ingun-kean") {
        (
            PdfSourceApp::IngUnKean,
            "สูง (พบ Metadata จาก IngUn Kean)",
            "เปิดแก้ไขย่อหน้า ตาราง และการจัดกระจายแบบไทยในโครงสร้าง IngUn Kean ได้ละเอียดที่สุด",
        )
    } else if combined.contains("ingun kid") || combined.contains("ingun-kid") {
        (
            PdfSourceApp::IngUnKid,
            "สูง (พบ Metadata จาก IngUn Kid)",
            "เปิดแก้ไขตาราง เซลล์ และสูตรคำนวณกลับเข้าสู่ IngUn Kid ได้อย่างแม่นยำ",
        )
    } else if combined.contains("ingun kui") || combined.contains("ingun-kui") {
        (
            PdfSourceApp::IngUnKui,
            "สูง (พบ Metadata จาก IngUn Kui)",
            "เปิดแก้ไขเลเยอร์สไลด์ ข้อความ และองค์ประกอบสไตล์ Canva ใน IngUn Kui ได้ทันที",
        )
    } else if combined.contains("microsoft") && combined.contains("word")
        || combined.contains("word for")
    {
        (
            PdfSourceApp::MicrosoftWord,
            "สูง (ตรวจพบ Creator/Producer เป็น Microsoft Word)",
            "จัดกลุ่มข้อความเป็นย่อหน้า รองรับการจัดคำกระจายแบบไทย และแปลงแก้ไขอ้างอิงโครงสร้าง Word",
        )
    } else if combined.contains("microsoft") && combined.contains("excel")
        || combined.contains("excel for")
    {
        (
            PdfSourceApp::MicrosoftExcel,
            "สูง (ตรวจพบ Creator/Producer เป็น Microsoft Excel)",
            "แยกบล็อกข้อความเชิงตาราง (แถว/คอลัมน์) เพื่อส่งต่อไปแก้ไขต่อใน IngUn Kid",
        )
    } else if combined.contains("microsoft") && combined.contains("powerpoint")
        || combined.contains("powerpoint")
    {
        (
            PdfSourceApp::MicrosoftPowerPoint,
            "สูง (ตรวจพบ Creator/Producer เป็น Microsoft PowerPoint)",
            "แยกข้อความและเลเยอร์ตามหน้าสไลด์เพื่อแก้ไขในรูปแบบการ์ด/แคนวาสบน IngUn Kui",
        )
    } else {
        (
            PdfSourceApp::Unknown,
            "ปานกลาง (ไม่พบ Metadata ระบุโปรแกรมต้นทางชัดเจน)",
            "ดึงบล็อกข้อความและโครงสร้างหน้ากระดาษทั้งหมดเพื่อแก้ไขแบบละเอียดใน IngUn Kui",
        )
    }
}

/// Inspects any PDF binary, identifies original authoring app, and extracts editable text blocks.
pub fn inspect_pdf(bytes: &[u8]) -> Result<PdfInspectResult> {
    let doc = Document::load_mem(bytes).context("ไม่สามารถอ่านโครงสร้างไฟล์ PDF ได้")?;
    let pdf_version = doc.version.clone();
    let pages = doc.get_pages();
    let page_count = pages.len();

    let mut title = None;
    let mut author = None;
    let mut creator = None;
    let mut producer = None;
    let mut subject = None;

    if let Ok(info_ref) = doc.trailer.get(b"Info") {
        if let Ok(info_dict) = doc.get_dictionary(info_ref.as_reference().unwrap_or((0, 0))) {
            title = info_dict.get(b"Title").ok().and_then(decode_pdf_string);
            author = info_dict.get(b"Author").ok().and_then(decode_pdf_string);
            creator = info_dict.get(b"Creator").ok().and_then(decode_pdf_string);
            producer = info_dict.get(b"Producer").ok().and_then(decode_pdf_string);
            subject = info_dict.get(b"Subject").ok().and_then(decode_pdf_string);
        }
    }

    // Attempt reading XMP metadata stream for richer source app detection.
    let mut xmp_text = None;
    if let Ok(catalog) = doc.catalog() {
        if let Ok(meta_obj) = catalog.get(b"Metadata") {
            if let Ok(meta_ref) = meta_obj.as_reference() {
                if let Ok(stream) = doc.get_object(meta_ref).and_then(Object::as_stream) {
                    xmp_text = Some(String::from_utf8_lossy(&stream.content).to_string());
                }
            }
        }
    }

    let (source_app, confidence, edit_strategy) = detect_source_app(
        creator.as_deref(),
        producer.as_deref(),
        subject.as_deref(),
        xmp_text.as_deref(),
    );

    let mut blocks = Vec::new();
    let mut block_idx = 0usize;
    for (page_num, _page_id) in &pages {
        if let Ok(text) = doc.extract_text(&[*page_num]) {
            for (line_idx, line) in text.lines().enumerate() {
                let clean = line.trim();
                if clean.is_empty() {
                    continue;
                }
                block_idx += 1;
                blocks.push(PdfTextBlock {
                    id: format!("pdf-b{}", block_idx),
                    page: *page_num as usize,
                    text: clean.to_string(),
                    x: 48.0,
                    y: 72.0 + (line_idx as f32) * 24.0,
                    editable: true,
                });
            }
        }
    }

    Ok(PdfInspectResult {
        pdf_version,
        page_count,
        title,
        author,
        creator,
        producer,
        subject,
        source_app,
        source_display_name: source_app.display_name().to_string(),
        recommended_editor: source_app.recommended_editor(),
        confidence: confidence.to_string(),
        edit_strategy: edit_strategy.to_string(),
        blocks,
    })
}
