pub mod docx;
pub mod docx_write;
pub mod fonts;
pub mod formats;
pub mod legacy;
pub mod models;
pub mod pdf_export;
pub mod pdf_inspect;
pub mod platform;
pub mod pptx;
pub mod suite;
pub mod xlsx;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;

    #[test]
    fn formats_cover_all_requested_extensions() {
        let exts: Vec<String> = formats::supported_formats()
            .into_iter()
            .map(|f| f.extension)
            .collect();
        for required in [
            "doc", "docx", "docm", "dotx", "dotm", "mdb", "sql", "xls", "xlsx", "xlsb", "xlsm",
            "xltx", "xltm", "ppt", "pptx", "pptm", "potx", "potm", "ppsx", "ppsm", "pdf",
        ] {
            assert!(exts.contains(&required.to_string()), "Missing .{}", required);
        }
    }

    #[test]
    fn docx_roundtrip_preserves_thai_and_distribute() {
        let doc = KeanDocument::default();
        let bytes = docx::write_docx(&doc).expect("write docx");
        let parsed = docx::read_docx(&bytes).expect("read docx");
        assert_eq!(parsed.title, doc.title);
        assert_eq!(parsed.paragraphs.len(), 1);
        assert_eq!(parsed.paragraphs[0].style.align, TextAlign::ThaiDistribute);
        assert!(parsed.paragraphs[0].text.contains("พจนานุกรมราชบัณฑิตยสถาน"));
    }

    #[test]
    fn xlsx_and_sql_roundtrip() {
        let mut cells = std::collections::BTreeMap::new();
        cells.insert(
            "A1".to_string(),
            KidCell {
                raw: "รายการ".into(),
                value: "รายการ".into(),
                bold: true,
                italic: false,
                color: None,
                bg: None,
                align: Some(TextAlign::Left),
                wrap_thai: true,
                num_fmt: None,
                font_size: Some(15.0),
                has_border: true,
                ..Default::default()
            },
        );
        cells.insert(
            "B1".to_string(),
            KidCell {
                raw: "ราคา".into(),
                value: "ราคา".into(),
                bold: true,
                italic: false,
                color: None,
                bg: None,
                align: Some(TextAlign::Right),
                wrap_thai: true,
                num_fmt: None,
                font_size: Some(15.0),
                has_border: true,
                ..Default::default()
            },
        );
        cells.insert(
            "A2".to_string(),
            KidCell {
                raw: "IngUn Kean".into(),
                value: "IngUn Kean".into(),
                bold: false,
                italic: false,
                color: None,
                bg: None,
                align: Some(TextAlign::Left),
                wrap_thai: true,
                num_fmt: None,
                font_size: None,
                has_border: true,
                ..Default::default()
            },
        );
        cells.insert(
            "B2".to_string(),
            KidCell {
                raw: "459".into(),
                value: "459".into(),
                bold: false,
                italic: false,
                color: None,
                bg: None,
                align: Some(TextAlign::Right),
                wrap_thai: false,
                num_fmt: Some("#,##0.00".into()),
                font_size: None,
                has_border: true,
                ..Default::default()
            },
        );
        let wb = KidWorkbook {
            title: "ราคา IngUn Office".into(),
            author: "Tester".into(),
            sheets: vec![KidSheet {
                name: "Prices".into(),
                cells,
                merges: vec![KidMerge {
                    start_row: 0,
                    start_col: 0,
                    end_row: 0,
                    end_col: 1,
                }],
                col_widths: std::collections::BTreeMap::new(),
                row_heights: std::collections::BTreeMap::new(),
                max_row: 2,
                max_col: 2,
            }],
            source_format: "xlsx".into(),
        };
        let bytes = xlsx::write_xlsx(&wb).expect("write xlsx");
        let read_back = xlsx::read_xlsx(&bytes).expect("read xlsx");
        // Number formats, fonts, alignment and borders come back as they were saved.
        let b2 = read_back.sheets[0].cells.get("B2").unwrap();
        assert_eq!(b2.raw, "459");
        assert_eq!(b2.num_fmt.as_deref(), Some("#,##0.00"));
        assert_eq!(b2.align, Some(TextAlign::Right));
        assert!(b2.has_border);
        let a1 = read_back.sheets[0].cells.get("A1").unwrap();
        assert!(a1.bold);
        assert_eq!(a1.font_size, Some(15.0));
        assert_eq!(read_back.sheets[0].cells.get("A1").unwrap().value, "รายการ");
        assert_eq!(read_back.sheets[0].merges.len(), 1);
        assert!(read_back.sheets[0].max_row >= 2);
        assert!(read_back.sheets[0].max_col >= 2);

        let sql = xlsx::export_sheet_to_sql(&wb.sheets[0], "products");
        assert!(sql.contains("CREATE TABLE"));
        let imported = xlsx::import_sql_to_workbook(&sql, "Imported");
        assert_eq!(imported.sheets[0].cells.get("A2").unwrap().value, "IngUn Kean");
    }

    #[test]
    fn real_world_docx_and_xlsx_samples_parse_richly() {
        let base = "/Users/playch/.gemini/antigravity/brain/95843146-5f03-4d0d-aabb-10bcbc8506ad/.user_uploaded";
        for (fn_name, expect_garuda, min_imgs) in [
            ("media_1798698088661_7d3dd8c5.docx", true, 3), // ต3346: Garuda + barcode/small img + photo
            ("media_1798698088661_e02ad3a1.docx", true, 3), // ผบE1571
            ("media_1798699882889_9fe7c1c6.docx", true, 3), // พ2387
            ("media_1798698841629_af32ed78.docx", true, 1), // บันทึกข้อความ: Garuda inline
        ] {
            let p = format!("{}/{}", base, fn_name);
            if let Ok(bytes) = std::fs::read(&p) {
                let doc = docx::read_docx(&bytes).expect("parse real court docx");
                println!(
                    "DOCX {} -> imgs={}, garuda={}, pages={}, type={:?}, margins=({:.2},{:.2},{:.2},{:.2}) cm",
                    fn_name, doc.image_count, doc.garuda_detected, doc.page_count_estimate,
                    doc.sarabun_type, doc.margins.top_cm, doc.margins.right_cm, doc.margins.bottom_cm, doc.margins.left_cm
                );
                assert!(!doc.blocks.is_empty(), "expected non-empty blocks in {}", fn_name);
                assert!(
                    doc.image_count >= min_imgs,
                    "expected >= {} images in {}, got {}",
                    min_imgs, fn_name, doc.image_count
                );
                assert_eq!(doc.garuda_detected, expect_garuda, "garuda_detected mismatch in {}", fn_name);
                let html = doc.rendered_html.as_deref().unwrap_or("");
                assert!(html.contains("data:image/"), "expected embedded base64 img in {}", fn_name);
                if fn_name == "media_1798698088661_7d3dd8c5.docx" {
                    // Verify ALL 4 layout tables in ต3346 have NO fake borders!
                    assert_eq!(doc.tables.len(), 4);
                    for tbl in &doc.tables {
                        assert!(!tbl.has_borders, "borderless court layout table should NOT have borders");
                    }
                    assert!(
                        !html.contains("border:1px solid #94a3b8"),
                        "rendered HTML must not inject fake gray table borders"
                    );
                    // Verify 'ศาลจังหวัดขอนแก่น' keeps its full 297.7pt (~10.5cm) first-line indent to the right of Garuda!
                    let kk = doc
                        .paragraphs
                        .iter()
                        .find(|p| p.text.contains("ศาลจังหวัดขอนแก่น"))
                        .expect("find ศาลจังหวัดขอนแก่น");
                    assert!(
                        kk.first_line_pt > 290.0,
                        "expected first_line_pt > 290pt (right of Garuda), got {}",
                        kk.first_line_pt
                    );
                    // Verify floating textbox 'ต๓๓๔๖/๒๕๖๙' was NOT concatenated onto '(๒๓)'
                    let p23 = doc
                        .paragraphs
                        .iter()
                        .find(|p| p.text.contains("(๒๓)"))
                        .expect("find (๒๓)");
                    assert!(
                        !p23.text.contains("ต๓๓๔๖"),
                        "floating textbox should not concatenate inline onto (๒๓): {}",
                        p23.text
                    );
                    assert!(!p23.floating_boxes.is_empty(), "expected floating textbox on p1");
                    assert!(doc.page_count_estimate >= 3, "expected multi-page A4 split, got {}", doc.page_count_estimate);
                    if let Ok(out_dir) = std::env::var("INGUN_PREVIEW_DIR") {
                        let _ = std::fs::create_dir_all(&out_dir);
                        let css = std::fs::read_to_string(
                            "/Users/playch/Documents/IngUn-Office/crates/ingun-kean-app/ui/styles.css",
                        )
                        .unwrap_or_default();
                        let full = format!(
                            r#"<!DOCTYPE html><html lang="th"><head><meta charset="utf-8"><style>{} html,body{{overflow:auto!important;background:#e6e6e6!important;}}</style></head><body><div class="pages-container">{}</div></body></html>"#,
                            css, html
                        );
                        let _ = std::fs::write(format!("{}/preview_3346.html", out_dir), full);
                    }
                }
            }
        }
        let xlsx_path = format!("{}/media_1798698841629_db4b5f1b.xlsx", base);
        if let Ok(bytes) = std::fs::read(&xlsx_path) {
            let wb = xlsx::read_xlsx(&bytes).expect("parse real court xlsx");
            let s = &wb.sheets[0];
            assert!(s.merges.len() >= 5, "expected >=5 merges, got {}", s.merges.len());
            assert!(s.max_col >= 12, "expected >=12 cols, got {}", s.max_col);
            assert!(s.max_row >= 43, "expected >=43 rows, got {}", s.max_row);
        }
    }

    #[test]
    fn pptx_roundtrip() {
        let deck = KuiDeck {
            title: "แนะนำ IngUn Kui".into(),
            author: "IngUn".into(),
            slides: vec![KuiSlide {
                id: "s1".into(),
                title: "สไลด์แรก".into(),
                background: "#fff7ed".into(),
                notes: "".into(),
                elements: vec![SlideElement {
                    id: "e1".into(),
                    kind: SlideElementKind::Text,
                    x: 40.0,
                    y: 40.0,
                    width: 400.0,
                    height: 60.0,
                    text: "ออกแบบสไลด์น่ารักสไตล์ Canva".into(),
                    bg_color: "transparent".into(),
                    text_color: "#c2410c".into(),
                    font_size: 28.0,
                    bold: true,
                    align: TextAlign::Left,
                    border_radius: 10.0,
                }],
            }],
            source_format: "pptx".into(),
        };
        let bytes = pptx::write_pptx(&deck).expect("write pptx");
        let parsed = pptx::read_pptx(&bytes).expect("read pptx");
        assert_eq!(parsed.slides.len(), 1);
        assert!(parsed.slides[0].elements[0].text.contains("Canva"));
    }

    #[test]
    fn pdf_export_and_source_app_detection() {
        let kean_pdf = pdf_export::export_kean_to_pdf(&KeanDocument::default()).expect("export pdf");
        let insp = pdf_inspect::inspect_pdf(&kean_pdf).expect("inspect pdf");
        assert_eq!(insp.source_app, PdfSourceApp::IngUnKean);
        assert_eq!(insp.recommended_editor, formats::AppId::Kean);

        let (ms_word, _, _) = pdf_inspect::detect_source_app(Some("Microsoft Word 365"), None, None, None);
        assert_eq!(ms_word, PdfSourceApp::MicrosoftWord);
        let (ms_excel, _, _) = pdf_inspect::detect_source_app(None, Some("Microsoft Excel"), None, None);
        assert_eq!(ms_excel, PdfSourceApp::MicrosoftExcel);
        let (ms_ppt, _, _) = pdf_inspect::detect_source_app(Some("Microsoft PowerPoint"), None, None, None);
        assert_eq!(ms_ppt, PdfSourceApp::MicrosoftPowerPoint);
    }

    #[test]
    fn version_comparison_and_pricing() {
        assert!(suite::is_newer_version("0.1.0", "0.1.1"));
        assert!(suite::is_newer_version("0.1.9", "0.2.0"));
        assert!(!suite::is_newer_version("0.2.0", "0.1.9"));
        let pricing = suite::default_pricing();
        assert_eq!(pricing.single_app_thb, 459);
        assert_eq!(pricing.bundle_all_three_thb, 1090);
        assert_eq!(pricing.savings_thb, 287);
        assert!(pricing.trial_active);
    }
}

