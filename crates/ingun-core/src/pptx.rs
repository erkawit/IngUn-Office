use crate::models::{KuiDeck, KuiSlide, SlideElement, SlideElementKind, TextAlign};
use anyhow::{Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes a valid OOXML `.pptx` (usable for `.pptm`/`.potx`/`.potm`/`.ppsx`/`.ppsm`) deck.
pub fn write_pptx(deck: &KuiDeck) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut ct = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
  <Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#,
    );
    for i in 0..deck.slides.len() {
        ct.push_str(&format!(
            r#"
  <Override PartName="/ppt/slides/slide{}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#,
            i + 1
        ));
    }
    ct.push_str("\n</Types>");
    zip.start_file("[Content_Types].xml", opts)?;
    zip.write_all(ct.as_bytes())?;

    zip.start_file("_rels/.rels", opts)?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>"#,
    )?;

    zip.start_file("docProps/core.xml", opts)?;
    zip.write_all(
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>{}</dc:title>
  <dc:creator>{}</dc:creator>
  <dc:description>Created by IngUn Kui (คุย) - IngUn Office Suite</dc:description>
</cp:coreProperties>"#,
            xml_escape(&deck.title),
            xml_escape(&deck.author)
        )
        .as_bytes(),
    )?;

    let mut pres = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldIdLst>"#,
    );
    let mut pres_rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for i in 0..deck.slides.len() {
        let idx = i + 1;
        pres.push_str(&format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 255 + idx, idx));
        pres_rels.push_str(&format!(
            r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{}.xml"/>"#,
            idx, idx
        ));
    }
    pres.push_str(r#"</p:sldIdLst><p:sldSz cx="9144000" cy="5143500"/></p:presentation>"#);
    pres_rels.push_str("</Relationships>");

    zip.start_file("ppt/presentation.xml", opts)?;
    zip.write_all(pres.as_bytes())?;
    zip.start_file("ppt/_rels/presentation.xml.rels", opts)?;
    zip.write_all(pres_rels.as_bytes())?;

    // Slides
    for (i, slide) in deck.slides.iter().enumerate() {
        let mut sx = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree>"#,
        );
        for (j, el) in slide.elements.iter().enumerate() {
            let x_emu = (el.x * 9525.0) as i64;
            let y_emu = (el.y * 9525.0) as i64;
            let cx = (el.width * 9525.0) as i64;
            let cy = (el.height * 9525.0) as i64;
            let font_sz = (el.font_size * 100.0) as u32;
            let fg = el.text_color.trim_start_matches('#');
            sx.push_str(&format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:rPr sz="{}" b="{}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>"#,
                j + 1,
                xml_escape(&el.id),
                x_emu,
                y_emu,
                cx,
                cy,
                font_sz,
                if el.bold { "1" } else { "0" },
                fg,
                xml_escape(&el.text)
            ));
        }
        sx.push_str("</p:spTree></p:cSld></p:sld>");
        zip.start_file(format!("ppt/slides/slide{}.xml", i + 1), opts)?;
        zip.write_all(sx.as_bytes())?;
    }

    Ok(zip.finish()?.into_inner())
}

/// Reads OOXML `.pptx` slide text blocks into a `KuiDeck`.
pub fn read_pptx(bytes: &[u8]) -> Result<KuiDeck> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).context("เปิดไฟล์ PPTX ไม่สำเร็จ")?;
    let mut slide_paths: Vec<String> = archive
        .file_names()
        .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        .map(String::from)
        .collect();
    slide_paths.sort();

    let mut slides = Vec::new();
    for (idx, path) in slide_paths.into_iter().enumerate() {
        let mut xml = String::new();
        archive.by_name(&path)?.read_to_string(&mut xml)?;
        let mut texts = Vec::new();
        let mut reader = Reader::from_str(&xml);
        let mut in_t = false;
        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) if local_name(e.name().as_ref()) == b"t" => in_t = true,
                Ok(Event::Text(t)) if in_t => {
                    if let Ok(s) = t.unescape() {
                        if !s.trim().is_empty() {
                            texts.push(s.to_string());
                        }
                    }
                }
                Ok(Event::End(e)) if local_name(e.name().as_ref()) == b"t" => in_t = false,
                Ok(Event::Eof) => break,
                _ => {}
            }
        }
        let elements = texts
            .into_iter()
            .enumerate()
            .map(|(j, t)| SlideElement {
                id: format!("s{}-e{}", idx + 1, j + 1),
                kind: SlideElementKind::Text,
                x: 48.0,
                y: 48.0 + (j as f32) * 72.0,
                width: 680.0,
                height: 58.0,
                text: t,
                bg_color: "transparent".to_string(),
                text_color: "#1e293b".to_string(),
                font_size: if j == 0 { 28.0 } else { 18.0 },
                bold: j == 0,
                align: TextAlign::Left,
                border_radius: 12.0,
            })
            .collect();
        slides.push(KuiSlide {
            id: format!("slide-{}", idx + 1),
            title: format!("สไลด์ {}", idx + 1),
            background: "#fff7ed".to_string(),
            notes: String::new(),
            elements,
        });
    }

    Ok(KuiDeck {
        title: "งานนำเสนอที่นำเข้า".to_string(),
        author: "ไม่ระบุ".to_string(),
        slides,
        source_format: "pptx".to_string(),
    })
}

fn local_name(raw: &[u8]) -> &[u8] {
    if let Some(pos) = raw.iter().rposition(|b| *b == b':') {
        &raw[pos + 1..]
    } else {
        raw
    }
}
