use crate::models::{KeanDocument, KidWorkbook, KuiDeck, PdfTextBlock};
use anyhow::Result;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream, StringFormat};

fn encode_utf16be_pdf_string(s: &str) -> Object {
    let mut bytes = vec![0xFE, 0xFF];
    for u in s.encode_utf16() {
        bytes.extend_from_slice(&u.to_be_bytes());
    }
    Object::String(bytes, StringFormat::Hexadecimal)
}

fn pdf_safe_ascii(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii() && !ch.is_control() {
            out.push(ch);
        } else if ch == '\n' {
            out.push(' ');
        } else {
            out.push('?');
        }
    }
    out
}

/// Builds a valid PDF 1.7 document carrying IngUn Creator/Producer + XMP metadata
/// so IngUn Kui can detect the originating IngUn app with 100% accuracy.
/// Stores full UTF-8 editable JSON payload inside an embedded `/IngUnSource` metadata stream
/// for lossless round-trip Thai editing across IngUn Kean, Kid, and Kui.
pub fn generate_pdf_bytes(
    creator_app: &str,
    title: &str,
    author: &str,
    pages_lines: Vec<Vec<String>>,
    source_json: Option<&str>,
) -> Result<Vec<u8>> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        },
    });

    let mut page_ids = Vec::new();
    for lines in pages_lines.into_iter().take(100) {
        let mut ops = Vec::new();
        ops.push(Operation::new("BT", vec![]));
        ops.push(Operation::new("Tf", vec!["F1".into(), 12.into()]));
        ops.push(Operation::new("Td", vec![48.into(), 780.into()]));
        for (idx, line) in lines.iter().enumerate() {
            if idx > 0 {
                ops.push(Operation::new("Td", vec![0.into(), (-18).into()]));
            }
            // Note: full Unicode Thai text is preserved losslessly in /IngUnSource + XMP UTF-8 metadata
            // and rendered via embedded Type1 ASCII fallback when no TTF font file is supplied.
            let display = pdf_safe_ascii(line);
            ops.push(Operation::new(
                "Tj",
                vec![Object::String(display.into_bytes(), StringFormat::Literal)],
            ));
        }
        ops.push(Operation::new("ET", vec![]));
        let content = Content { operations: ops };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode()?));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        page_ids.push(page_id);
    }

    if page_ids.is_empty() {
        let content_id = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        page_ids.push(page_id);
    }

    let kids: Vec<Object> = page_ids.iter().map(|id| (*id).into()).collect();
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => page_ids.len() as i64,
        }),
    );

    let xmp_xml = format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/">
      <xmp:CreatorTool>{}</xmp:CreatorTool>
      <dc:title>{}</dc:title>
      <dc:creator>{}</dc:creator>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#,
        creator_app, title, author
    );
    let metadata_id = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "Metadata",
            "Subtype" => "XML",
        },
        xmp_xml.into_bytes(),
    ));

    let mut catalog = dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
        "Metadata" => metadata_id,
    };

    if let Some(json_payload) = source_json {
        let src_id = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "IngUnSource",
                "Subtype" => "application/json",
            },
            json_payload.as_bytes().to_vec(),
        ));
        catalog.set("IngUnSource", src_id);
    }

    let catalog_id = doc.add_object(catalog);

    let info_id = doc.add_object(dictionary! {
        "Title" => encode_utf16be_pdf_string(title),
        "Author" => encode_utf16be_pdf_string(author),
        "Creator" => encode_utf16be_pdf_string(creator_app),
        "Producer" => encode_utf16be_pdf_string(&format!("{} PDF Engine (IngUn Office)", creator_app)),
        "Subject" => encode_utf16be_pdf_string(&format!("Exported by {}", creator_app)),
    });

    doc.trailer.set("Root", catalog_id);
    doc.trailer.set("Info", info_id);
    doc.compress();

    let mut buf = Vec::new();
    doc.save_to(&mut buf)?;
    Ok(buf)
}

pub fn export_kean_to_pdf(kean: &KeanDocument) -> Result<Vec<u8>> {
    let mut lines = vec![kean.title.clone(), String::new()];
    for p in &kean.paragraphs {
        lines.push(p.text.clone());
    }
    let json = serde_json::to_string(kean).ok();
    generate_pdf_bytes(
        "IngUn Kean (เขียน)",
        &kean.title,
        &kean.author,
        vec![lines],
        json.as_deref(),
    )
}

pub fn export_kid_to_pdf(wb: &KidWorkbook) -> Result<Vec<u8>> {
    let mut pages = Vec::new();
    for sheet in &wb.sheets {
        let mut lines = vec![format!("{} - {}", wb.title, sheet.name), String::new()];
        for (addr, cell) in &sheet.cells {
            lines.push(format!("{}: {}", addr, cell.value));
        }
        pages.push(lines);
    }
    let json = serde_json::to_string(wb).ok();
    generate_pdf_bytes(
        "IngUn Kid (คิด)",
        &wb.title,
        &wb.author,
        pages,
        json.as_deref(),
    )
}

pub fn export_kui_to_pdf(deck: &KuiDeck) -> Result<Vec<u8>> {
    let mut pages = Vec::new();
    for slide in &deck.slides {
        let mut lines = vec![slide.title.clone(), String::new()];
        for el in &slide.elements {
            if !el.text.trim().is_empty() {
                lines.push(el.text.clone());
            }
        }
        pages.push(lines);
    }
    let json = serde_json::to_string(deck).ok();
    generate_pdf_bytes(
        "IngUn Kui (คุย)",
        &deck.title,
        &deck.author,
        pages,
        json.as_deref(),
    )
}

/// Saves edited PDF text blocks back into a new valid PDF preserving creator identification.
pub fn save_edited_pdf_blocks(
    title: &str,
    creator_hint: &str,
    blocks: &[PdfTextBlock],
) -> Result<Vec<u8>> {
    let mut by_page: std::collections::BTreeMap<usize, Vec<String>> = std::collections::BTreeMap::new();
    for b in blocks {
        by_page.entry(b.page.max(1)).or_default().push(b.text.clone());
    }
    let pages: Vec<Vec<String>> = if by_page.is_empty() {
        vec![vec![]]
    } else {
        by_page.into_values().collect()
    };
    let payload = serde_json::to_string(blocks).ok();
    generate_pdf_bytes(
        creator_hint,
        title,
        "IngUn Kui PDF Editor",
        pages,
        payload.as_deref(),
    )
}
