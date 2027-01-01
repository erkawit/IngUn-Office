use crate::models::{
    KeanBlock, KeanDocument, KeanFloatingBox, KeanPageMargins, KeanParagraph, KeanRun, KeanTabStop,
    KeanTable, KeanTableCell, ParagraphStyle, TextAlign,
};
use anyhow::{Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes a `.docx` package. See `docx_write` for how the original file is kept.
pub fn write_docx(doc: &KeanDocument) -> Result<Vec<u8>> {
    crate::docx_write::write_docx(doc)
}

#[derive(Default, Clone)]
struct StyleDef {
    based_on: Option<String>,
    font_family: Option<String>,
    font_size: Option<f32>,
    bold: Option<bool>,
    italic: Option<bool>,
    align: Option<TextAlign>,
    tbl_border_css: Option<String>,
}

#[derive(Default, Clone)]
struct DocStyles {
    default_font_family: Option<String>,
    default_font_size: Option<f32>,
    styles: HashMap<String, StyleDef>,
}

impl DocStyles {
    fn resolve_font_size(&self, style_id: Option<&str>) -> f32 {
        let mut cur = style_id.or(Some("Normal"));
        let mut visited = 0;
        while let Some(id) = cur {
            if visited > 6 {
                break;
            }
            visited += 1;
            if let Some(st) = self.styles.get(id) {
                if let Some(sz) = st.font_size {
                    return sz;
                }
                cur = st.based_on.as_deref();
            } else {
                break;
            }
        }
        if let Some(st) = self.styles.get("Normal") {
            if let Some(sz) = st.font_size {
                return sz;
            }
        }
        self.default_font_size.unwrap_or(16.0)
    }

    fn resolve_font_family(&self, style_id: Option<&str>) -> Option<String> {
        let mut cur = style_id.or(Some("Normal"));
        let mut visited = 0;
        while let Some(id) = cur {
            if visited > 6 {
                break;
            }
            visited += 1;
            if let Some(st) = self.styles.get(id) {
                if let Some(ff) = &st.font_family {
                    return Some(ff.clone());
                }
                cur = st.based_on.as_deref();
            } else {
                break;
            }
        }
        self.default_font_family.clone()
    }

    fn resolve_tbl_border(&self, style_id: Option<&str>) -> Option<String> {
        let mut cur = style_id;
        let mut visited = 0;
        while let Some(id) = cur {
            if visited > 6 {
                break;
            }
            visited += 1;
            if let Some(st) = self.styles.get(id) {
                if let Some(b) = &st.tbl_border_css {
                    return Some(b.clone());
                }
                cur = st.based_on.as_deref();
            } else {
                break;
            }
        }
        None
    }
}

fn read_styles_xml(archive: &mut ZipArchive<Cursor<&[u8]>>) -> DocStyles {
    let mut out = DocStyles::default();
    let Ok(mut f) = archive.by_name("word/styles.xml") else {
        return out;
    };
    let mut xml = String::new();
    if f.read_to_string(&mut xml).is_err() {
        return out;
    }
    let mut reader = Reader::from_str(&xml);
    let mut in_doc_defaults = false;
    let mut cur_style_id: Option<String> = None;
    let mut cur_style = StyleDef::default();
    let mut in_tbl_borders = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_name_owned(e.name().as_ref());
                match tag.as_str() {
                    "docDefaults" => in_doc_defaults = true,
                    "style" => {
                        cur_style_id = get_attr(&e, "styleId");
                        cur_style = StyleDef::default();
                    }
                    "tblBorders" if cur_style_id.is_some() => in_tbl_borders = true,
                    _ => {
                        apply_style_atom(&tag, &e, in_doc_defaults, &mut out, cur_style_id.is_some(), &mut cur_style, in_tbl_borders);
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = local_name_owned(e.name().as_ref());
                apply_style_atom(&tag, &e, in_doc_defaults, &mut out, cur_style_id.is_some(), &mut cur_style, in_tbl_borders);
            }
            Ok(Event::End(e)) => {
                let tag = local_name_owned(e.name().as_ref());
                match tag.as_str() {
                    "docDefaults" => in_doc_defaults = false,
                    "tblBorders" => in_tbl_borders = false,
                    "style" => {
                        if let Some(id) = cur_style_id.take() {
                            out.styles.insert(id, cur_style.clone());
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
    }
    out
}

fn apply_style_atom(
    tag: &str,
    e: &BytesStart<'_>,
    in_doc_defaults: bool,
    out: &mut DocStyles,
    in_style: bool,
    cur_style: &mut StyleDef,
    in_tbl_borders: bool,
) {
    match tag {
        "basedOn" if in_style => cur_style.based_on = get_attr(e, "val"),
        "sz" | "szCs" => {
            if let Some(v) = get_attr(e, "val").and_then(|s| s.parse::<f32>().ok()) {
                let pt = v / 2.0;
                if in_doc_defaults {
                    // Prefer szCs for Thai documents if present
                    if tag == "szCs" || out.default_font_size.is_none() {
                        out.default_font_size = Some(pt);
                    }
                } else if in_style && (tag == "szCs" || cur_style.font_size.is_none()) {
                    cur_style.font_size = Some(pt);
                }
            }
        }
        "rFonts" => {
            if let Some(f) = get_attr(e, "cs").or_else(|| get_attr(e, "ascii")) {
                if in_doc_defaults {
                    out.default_font_family = Some(f);
                } else if in_style {
                    cur_style.font_family = Some(f);
                }
            }
        }
        "b" | "bCs" if in_style => {
            let v = get_attr(e, "val").unwrap_or_default();
            cur_style.bold = Some(v != "0" && v != "false");
        }
        "i" | "iCs" if in_style => {
            let v = get_attr(e, "val").unwrap_or_default();
            cur_style.italic = Some(v != "0" && v != "false");
        }
        "jc" if in_style => {
            if let Some(val) = get_attr(e, "val") {
                cur_style.align = Some(match val.as_str() {
                    "center" => TextAlign::Center,
                    "right" | "end" => TextAlign::Right,
                    "both" | "justify" => TextAlign::Justify,
                    "distribute" => TextAlign::Distribute,
                    "thaiDistribute" => TextAlign::ThaiDistribute,
                    _ => TextAlign::Left,
                });
            }
        }
        "top" | "bottom" | "left" | "right" | "insideH" | "insideV" if in_tbl_borders && in_style => {
            if let Some(css) = parse_border_css(e) {
                if css != "none" {
                    cur_style.tbl_border_css = Some(css);
                }
            }
        }
        _ => {}
    }
}

/// ECMA-376 faithful OOXML `.docx` reader for Microsoft Word & Thai official/court documents.
pub fn read_docx(bytes: &[u8]) -> Result<KeanDocument> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).context("เปิดไฟล์ ZIP ของ DOCX ไม่สำเร็จ")?;
    let mut title = "เอกสารที่นำเข้า".to_string();
    let mut author = "ไม่ระบุ".to_string();

    if let Ok(mut core_file) = archive.by_name("docProps/core.xml") {
        let mut core_xml = String::new();
        let _ = core_file.read_to_string(&mut core_xml);
        if let Some(t) = extract_tag_text(&core_xml, "title") {
            if !t.trim().is_empty() {
                title = t;
            }
        }
        if let Some(a) = extract_tag_text(&core_xml, "creator") {
            if !a.trim().is_empty() {
                author = a;
            }
        }
    }

    let doc_styles = read_styles_xml(&mut archive);
    let rels = read_rels_map(&mut archive);
    let mut media_map: HashMap<String, String> = HashMap::new();
    for (rid, target) in &rels {
        let normalized = if target.starts_with('/') {
            target.trim_start_matches('/').to_string()
        } else if target.starts_with("word/") {
            target.clone()
        } else {
            format!("word/{}", target)
        };
        let lower = normalized.to_ascii_lowercase();
        let mime = if lower.ends_with(".png") {
            "image/png"
        } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            "image/jpeg"
        } else if lower.ends_with(".gif") {
            "image/gif"
        } else if lower.ends_with(".webp") {
            "image/webp"
        } else {
            continue;
        };
        if let Ok(mut f) = archive.by_name(&normalized) {
            let mut img_bytes = Vec::new();
            if f.read_to_end(&mut img_bytes).is_ok() && img_bytes.len() <= 10 * 1024 * 1024 {
                media_map.insert(rid.clone(), format!("data:{};base64,{}", mime, B64.encode(&img_bytes)));
            }
        }
    }

    let mut doc_xml = String::new();
    archive
        .by_name("word/document.xml")
        .context("ไม่พบ word/document.xml ในไฟล์")?
        .read_to_string(&mut doc_xml)?;

    let (blocks, paragraphs, tables, image_count, margins) =
        parse_body_blocks(&doc_xml, &media_map, &doc_styles)?;

    let full_text: String = paragraphs.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
    let garuda_detected = image_count > 0
        && (full_text.contains("บันทึกข้อความ")
            || full_text.contains("ศาล")
            || full_text.contains("รายงาน")
            || full_text.contains("ส่วนราชการ")
            || full_text.contains("หนังสือ"));
    let sarabun_type = if full_text.contains("บันทึกข้อความ") && image_count > 0 {
        Some("บันทึกข้อความ (หนังสือภายใน • ตราครุฑ 1.5 ซม.)".to_string())
    } else if full_text.contains("รายงาน") && full_text.contains("ศาล") {
        Some("แบบฟอร์มศาล / รายงานเจ้าหน้าที่ (ตราครุฑ 3 ซม.)".to_string())
    } else if garuda_detected {
        Some("หนังสือราชการตราครุฑ (ระเบียบงานสารบรรณ)".to_string())
    } else {
        Some("เอกสารทั่วไป".to_string())
    };

    let (rendered_html, page_count_estimate) = render_blocks_to_html(&blocks, &margins);

    Ok(KeanDocument {
        title,
        author,
        page_size: "A4".to_string(),
        margins,
        sarabun_type,
        paragraphs,
        tables,
        blocks,
        rendered_html: Some(rendered_html),
        page_count_estimate,
        image_count,
        garuda_detected,
        source_format: "docx".to_string(),
        source_docx_b64: None,
    })
}

fn read_rels_map(archive: &mut ZipArchive<Cursor<&[u8]>>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(mut f) = archive.by_name("word/_rels/document.xml.rels") else {
        return map;
    };
    let mut xml = String::new();
    if f.read_to_string(&mut xml).is_err() {
        return map;
    }
    let mut reader = Reader::from_str(&xml);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e))
                if local_name_owned(e.name().as_ref()) == "Relationship" =>
            {
                let mut id = String::new();
                let mut target = String::new();
                for attr in e.attributes().flatten() {
                    match local_name_owned(attr.key.as_ref()).as_str() {
                        "Id" => id = String::from_utf8_lossy(&attr.value).to_string(),
                        "Target" => target = String::from_utf8_lossy(&attr.value).to_string(),
                        _ => {}
                    }
                }
                if !id.is_empty() && !target.is_empty() {
                    map.insert(id, target);
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
    }
    map
}

#[derive(Default, Clone)]
struct AnchorState {
    active: bool,
    behind_doc: bool,
    rel_h: Option<String>,
    offset_x_px: Option<f32>,
    offset_y_px: Option<f32>,
    width_px: Option<f32>,
    height_px: Option<f32>,
    in_pos_h: bool,
    in_pos_v: bool,
    in_pos_offset: bool,
    prst_geom: Option<String>,
    in_ln: bool,
    has_visible_stroke: bool,
    stroke_no_fill: bool,
    had_blip: bool,
    /// A VML shape (`v:shape`, `v:rect` …) placed with `position:absolute`, as older
    /// Word files store text boxes. It becomes `active` once its `v:textbox` starts.
    vml: bool,
    txbx_paras: Vec<KeanParagraph>,
    /// Which text box of the paragraph this is, counted like the writer counts them.
    txbx_ord: Option<usize>,
}

#[derive(Default, Clone)]
struct TableBorders {
    top: Option<String>,
    right: Option<String>,
    bottom: Option<String>,
    left: Option<String>,
    inside_h: Option<String>,
    inside_v: Option<String>,
}

impl TableBorders {
    fn any_visible(&self) -> bool {
        [&self.top, &self.right, &self.bottom, &self.left, &self.inside_h, &self.inside_v]
            .iter()
            .any(|o| o.as_deref().map(|s| s != "none").unwrap_or(false))
    }
}

#[derive(Default, Clone)]
struct CellBorders {
    top: Option<String>,
    right: Option<String>,
    bottom: Option<String>,
    left: Option<String>,
}

#[derive(Clone)]
struct ParaFrame {
    para: KeanParagraph,
    style_id: Option<String>,
    p_default_rpr: KeanRun,
}

fn parse_body_blocks(
    doc_xml: &str,
    media_map: &HashMap<String, String>,
    doc_styles: &DocStyles,
) -> Result<(
    Vec<KeanBlock>,
    Vec<KeanParagraph>,
    Vec<KeanTable>,
    usize,
    KeanPageMargins,
)> {
    let mut reader = Reader::from_str(doc_xml);
    reader.config_mut().trim_text(false);

    let mut blocks: Vec<KeanBlock> = Vec::new();
    let mut flat_paragraphs: Vec<KeanParagraph> = Vec::new();
    let mut flat_tables: Vec<KeanTable> = Vec::new();
    let mut image_count = 0usize;
    let mut margins = KeanPageMargins::default();

    let mut fallback_depth = 0usize;
    let mut txbx_depth = 0usize;
    // Text boxes seen so far in the current outer paragraph (Fallback copies skipped).
    let mut txbx_ord = 0usize;

    let mut tbl_depth = 0usize;
    let mut in_tbl_pr = false;
    let mut in_tbl_borders = false;
    let mut cur_tbl_borders = TableBorders::default();
    let mut cur_tbl_width_pt: Option<f32> = None;
    let mut cur_tbl_indent_pt = 0.0f32;
    let mut cur_grid_cols: Vec<f32> = Vec::new();
    let mut cur_table_rows: Vec<Vec<KeanTableCell>> = Vec::new();
    let mut cur_row_cells: Vec<KeanTableCell> = Vec::new();
    let mut cur_cell_paras: Vec<KeanParagraph> = Vec::new();
    let mut cur_cell_span = 1usize;
    let mut cur_cell_vmerge_start = false;
    let mut cur_cell_vmerge_cont = false;
    let mut cur_cell_bg: Option<String> = None;
    let mut cur_cell_borders = CellBorders::default();
    let mut in_tc_borders = false;

    let mut p_stack: Vec<ParaFrame> = Vec::new();
    let mut r_stack: Vec<KeanRun> = Vec::new();
    let mut in_t = false;
    let mut in_tabs = false;
    let mut ppr_depth = 0usize;
    let mut rpr_depth = 0usize;
    let mut anchor = AnchorState::default();
    let mut p_counter = 0usize;
    let mut t_counter = 0usize;
    // Position among top-level <w:p>/<w:tbl> of <w:body>; must follow the same rules as
    // `docx_write::top_level_body_elements` so saved edits land on the right element.
    let mut top_counter = 0usize;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_name_owned(e.name().as_ref());
                if tag == "Fallback" {
                    fallback_depth += 1;
                    continue;
                }
                if fallback_depth > 0 {
                    continue;
                }
                match tag.as_str() {
                    "txbxContent" => {
                        if txbx_depth == 0 {
                            anchor.txbx_ord = Some(txbx_ord);
                            txbx_ord += 1;
                        }
                        txbx_depth += 1;
                    }
                    "tbl" => {
                        tbl_depth += 1;
                        if tbl_depth == 1 && txbx_depth == 0 {
                            cur_table_rows.clear();
                            cur_grid_cols.clear();
                            cur_tbl_borders = TableBorders::default();
                            cur_tbl_width_pt = None;
                            cur_tbl_indent_pt = 0.0;
                        }
                    }
                    "tblPr" if tbl_depth == 1 && txbx_depth == 0 => {
                        in_tbl_pr = true;
                    }
                    "tblBorders" if in_tbl_pr && tbl_depth == 1 && txbx_depth == 0 => {
                        in_tbl_borders = true;
                    }
                    "gridCol" if tbl_depth == 1 && txbx_depth == 0 => {
                        if let Some(w) = get_attr(&e, "w").and_then(|s| s.parse::<f32>().ok()) {
                            cur_grid_cols.push(w);
                        }
                    }
                    "tr" if tbl_depth == 1 && txbx_depth == 0 => {
                        cur_row_cells.clear();
                    }
                    "tc" if tbl_depth == 1 && txbx_depth == 0 => {
                        cur_cell_paras.clear();
                        cur_cell_span = 1;
                        cur_cell_vmerge_start = false;
                        cur_cell_vmerge_cont = false;
                        cur_cell_bg = None;
                        cur_cell_borders = CellBorders::default();
                    }
                    "tcBorders" if tbl_depth == 1 && txbx_depth == 0 => {
                        in_tc_borders = true;
                    }
                    "p" => {
                        if p_stack.is_empty() {
                            txbx_ord = 0;
                        }
                        p_counter += 1;
                        let mut pf = ParaFrame {
                            para: new_empty_paragraph(p_counter),
                            style_id: None,
                            p_default_rpr: new_empty_run(),
                        };
                        pf.para.style.font_size = doc_styles.resolve_font_size(None);
                        if let Some(ff) = doc_styles.resolve_font_family(None) {
                            pf.para.style.font_family = ff;
                        }
                        p_stack.push(pf);
                    }
                    "pPr" if !p_stack.is_empty() => ppr_depth += 1,
                    "tabs" if ppr_depth > 0 => in_tabs = true,
                    "r" if !p_stack.is_empty() => {
                        // Seed new run from paragraph's <w:pPr><w:rPr> defaults!
                        let base_run = p_stack
                            .last()
                            .map(|pf| {
                                let mut r = pf.p_default_rpr.clone();
                                r.text.clear();
                                r
                            })
                            .unwrap_or_else(new_empty_run);
                        r_stack.push(base_run);
                    }
                    "rPr" if !r_stack.is_empty() || ppr_depth > 0 => rpr_depth += 1,
                    "t" if !r_stack.is_empty() => in_t = true,
                    "anchor" => {
                        anchor = AnchorState {
                            active: true,
                            behind_doc: get_attr(&e, "behindDoc").as_deref() == Some("1"),
                            ..Default::default()
                        };
                    }
                    "inline" => {
                        anchor = AnchorState {
                            active: false,
                            ..Default::default()
                        };
                    }
                    "shape" | "rect" | "roundrect" | "oval"
                        if !anchor.active && e.name().as_ref().starts_with(b"v:") =>
                    {
                        if let Some(g) = get_attr(&e, "style").as_deref().and_then(parse_vml_position) {
                            let stroked = get_attr(&e, "stroked")
                                .map(|v| !matches!(v.as_str(), "f" | "false"))
                                .unwrap_or(true);
                            anchor = AnchorState {
                                vml: true,
                                behind_doc: g.z_index < 0,
                                offset_x_px: Some(g.left_px),
                                offset_y_px: Some(g.top_px),
                                width_px: g.width_px,
                                height_px: g.height_px,
                                has_visible_stroke: stroked,
                                ..Default::default()
                            };
                        }
                    }
                    "textbox" if anchor.vml => anchor.active = true,
                    "positionH" => {
                        anchor.in_pos_h = true;
                        anchor.rel_h = get_attr(&e, "relativeFrom");
                    }
                    "positionV" => anchor.in_pos_v = true,
                    "posOffset" => anchor.in_pos_offset = true,
                    "extent" => {
                        let (w, h) = parse_extent_px(&e);
                        anchor.width_px = w;
                        anchor.height_px = h;
                    }
                    "prstGeom" if anchor.active => {
                        anchor.prst_geom = get_attr(&e, "prst");
                    }
                    "ln" if anchor.active => {
                        anchor.in_ln = true;
                        anchor.stroke_no_fill = false;
                        anchor.has_visible_stroke = true;
                    }
                    "blip" | "imagedata" => {
                        anchor.had_blip = true;
                        push_image_if_found(&e, media_map, &mut anchor, &mut p_stack, &mut image_count);
                    }
                    _ => {
                        if ppr_depth > 0 && rpr_depth == 0 {
                            if let Some(pf) = p_stack.last_mut() {
                                apply_ppr_tag(&tag, &e, pf, doc_styles);
                            }
                        } else if rpr_depth > 0 {
                            if let Some(r) = r_stack.last_mut() {
                                apply_rpr_tag(&tag, &e, r);
                            } else if ppr_depth > 0 {
                                if let Some(pf) = p_stack.last_mut() {
                                    apply_rpr_tag(&tag, &e, &mut pf.p_default_rpr);
                                }
                            }
                        }
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = local_name_owned(e.name().as_ref());
                if fallback_depth > 0 || tag == "Fallback" {
                    continue;
                }
                if tag == "p" && txbx_depth == 0 {
                    // `<w:p/>`: an empty paragraph (a blank line). Count it like `<w:p></w:p>`.
                    p_counter += 1;
                    let mut para = new_empty_paragraph(p_counter);
                    para.style.font_size = doc_styles.resolve_font_size(None);
                    if let Some(ff) = doc_styles.resolve_font_family(None) {
                        para.style.font_family = ff;
                    }
                    if tbl_depth == 1 {
                        cur_cell_paras.push(para);
                    } else if tbl_depth == 0 && p_stack.is_empty() {
                        para.source_index = Some(top_counter);
                        top_counter += 1;
                        flat_paragraphs.push(para.clone());
                        blocks.push(KeanBlock::Paragraph(para));
                    }
                    continue;
                }
                match tag.as_str() {
                    "pgMar" => {
                        const TWIPS_PER_CM: f32 = 566.9291;
                        if let Some(v) = get_attr(&e, "top").and_then(|s| s.parse::<f32>().ok()) {
                            margins.top_cm = (v / TWIPS_PER_CM).clamp(0.2, 5.0);
                        }
                        if let Some(v) = get_attr(&e, "right").and_then(|s| s.parse::<f32>().ok()) {
                            margins.right_cm = (v / TWIPS_PER_CM).clamp(0.2, 5.0);
                        }
                        if let Some(v) = get_attr(&e, "bottom").and_then(|s| s.parse::<f32>().ok()) {
                            margins.bottom_cm = (v / TWIPS_PER_CM).clamp(0.0, 5.0);
                        }
                        if let Some(v) = get_attr(&e, "left").and_then(|s| s.parse::<f32>().ok()) {
                            margins.left_cm = (v / TWIPS_PER_CM).clamp(0.2, 5.0);
                        }
                    }
                    "tblStyle" if in_tbl_pr && tbl_depth == 1 && txbx_depth == 0 => {
                        if let Some(sid) = get_attr(&e, "val") {
                            if let Some(bcss) = doc_styles.resolve_tbl_border(Some(&sid)) {
                                cur_tbl_borders = TableBorders {
                                    top: Some(bcss.clone()),
                                    right: Some(bcss.clone()),
                                    bottom: Some(bcss.clone()),
                                    left: Some(bcss.clone()),
                                    inside_h: Some(bcss.clone()),
                                    inside_v: Some(bcss),
                                };
                            }
                        }
                    }
                    "tblW" if in_tbl_pr && tbl_depth == 1 && txbx_depth == 0 => {
                        if get_attr(&e, "type").as_deref() == Some("dxa") {
                            if let Some(w) = get_attr(&e, "w").and_then(|s| s.parse::<f32>().ok()) {
                                if w > 100.0 {
                                    cur_tbl_width_pt = Some(w / 20.0);
                                }
                            }
                        }
                    }
                    "tblInd" if in_tbl_pr && tbl_depth == 1 && txbx_depth == 0 => {
                        if let Some(w) = get_attr(&e, "w").and_then(|s| s.parse::<f32>().ok()) {
                            cur_tbl_indent_pt = w / 20.0;
                        }
                    }
                    "top" | "right" | "bottom" | "left" | "start" | "end" | "insideH" | "insideV"
                        if in_tbl_borders && tbl_depth == 1 && txbx_depth == 0 =>
                    {
                        let css = parse_border_css(&e);
                        match tag.as_str() {
                            "top" => cur_tbl_borders.top = css,
                            "right" | "end" => cur_tbl_borders.right = css,
                            "bottom" => cur_tbl_borders.bottom = css,
                            "left" | "start" => cur_tbl_borders.left = css,
                            "insideH" => cur_tbl_borders.inside_h = css,
                            "insideV" => cur_tbl_borders.inside_v = css,
                            _ => {}
                        }
                    }
                    "tcBorders" if tbl_depth == 1 && txbx_depth == 0 => {
                        // Self-closing <w:tcBorders/> explicitly means zero cell-level border overrides!
                    }
                    "gridCol" if tbl_depth == 1 && txbx_depth == 0 => {
                        if let Some(w) = get_attr(&e, "w").and_then(|s| s.parse::<f32>().ok()) {
                            cur_grid_cols.push(w);
                        }
                    }
                    "gridSpan" if tbl_depth == 1 && txbx_depth == 0 => {
                        if let Some(v) = get_attr(&e, "val").and_then(|s| s.parse::<usize>().ok()) {
                            cur_cell_span = v.max(1);
                        }
                    }
                    "vMerge" if tbl_depth == 1 && txbx_depth == 0 => {
                        if get_attr(&e, "val").as_deref() == Some("restart") {
                            cur_cell_vmerge_start = true;
                        } else {
                            cur_cell_vmerge_cont = true;
                        }
                    }
                    "shd" if tbl_depth == 1 && txbx_depth == 0 && p_stack.is_empty() => {
                        if let Some(fill) = get_attr(&e, "fill") {
                            if fill.len() == 6
                                && !fill.eq_ignore_ascii_case("auto")
                                && !fill.eq_ignore_ascii_case("ffffff")
                            {
                                cur_cell_bg = Some(format!("#{}", fill));
                            }
                        }
                    }
                    "top" | "right" | "bottom" | "left" | "start" | "end"
                        if in_tc_borders && tbl_depth == 1 && txbx_depth == 0 =>
                    {
                        let css = parse_border_css(&e);
                        match tag.as_str() {
                            "top" => cur_cell_borders.top = css,
                            "right" | "end" => cur_cell_borders.right = css,
                            "bottom" => cur_cell_borders.bottom = css,
                            "left" | "start" => cur_cell_borders.left = css,
                            _ => {}
                        }
                    }
                    "tab" if in_tabs && ppr_depth > 0 => {
                        // Paragraph tab stop definition: <w:tab w:val="left|center|right|clear" w:pos="3718" w:leader="dot"/>
                        let kind = get_attr(&e, "val").unwrap_or_else(|| "left".to_string());
                        if kind != "clear" {
                            if let Some(pos_tw) = get_attr(&e, "pos").and_then(|s| s.parse::<f32>().ok()) {
                                if pos_tw > 0.0 {
                                    if let Some(pf) = p_stack.last_mut() {
                                        pf.para.tab_stops.push(KeanTabStop {
                                            pos_pt: pos_tw / 20.0,
                                            align: kind,
                                            leader: get_attr(&e, "leader").filter(|l| l != "none"),
                                        });
                                    }
                                }
                            }
                        }
                    }
                    "tab" if !r_stack.is_empty() && !in_tabs => {
                        // Run-level <w:tab/> — preserve run's underline / dotted underline / font size!
                        if let (Some(r), Some(pf)) = (r_stack.last_mut(), p_stack.last_mut()) {
                            flush_run_text(r, &mut pf.para);
                            let mut tab_run = r.clone();
                            tab_run.text.clear();
                            tab_run.is_tab = true;
                            pf.para.runs.push(tab_run);
                        }
                    }
                    "br" if !r_stack.is_empty() => {
                        if let (Some(r), Some(pf)) = (r_stack.last_mut(), p_stack.last_mut()) {
                            flush_run_text(r, &mut pf.para);
                            let br_type = get_attr(&e, "type").unwrap_or_default();
                            if br_type == "page" {
                                pf.para.page_break_before = true;
                                if tbl_depth == 0 && txbx_depth == 0 {
                                    blocks.push(KeanBlock::SoftPageBreak);
                                }
                            } else {
                                pf.para.runs.push(KeanRun {
                                    is_break: true,
                                    ..new_empty_run()
                                });
                            }
                        }
                    }
                    "lastRenderedPageBreak" if tbl_depth == 0 && txbx_depth == 0 => {
                        if !blocks.is_empty() {
                            blocks.push(KeanBlock::SoftPageBreak);
                        }
                    }
                    "prstGeom" if anchor.active => {
                        anchor.prst_geom = get_attr(&e, "prst");
                    }
                    "noFill" if anchor.in_ln => {
                        anchor.stroke_no_fill = true;
                        anchor.has_visible_stroke = false;
                    }
                    "extent" => {
                        let (w, h) = parse_extent_px(&e);
                        anchor.width_px = w;
                        anchor.height_px = h;
                    }
                    "blip" | "imagedata" => {
                        anchor.had_blip = true;
                        push_image_if_found(&e, media_map, &mut anchor, &mut p_stack, &mut image_count);
                    }
                    "sym" if !r_stack.is_empty() => {
                        if let Some(ch) = get_attr(&e, "char") {
                            let sym = match ch.to_ascii_uppercase().as_str() {
                                "F06F" | "006F" | "F0A8" => "☐",
                                "F0FE" | "F052" | "F0FC" => "☑",
                                _ => "",
                            };
                            if !sym.is_empty() {
                                if let (Some(r), Some(pf)) = (r_stack.last_mut(), p_stack.last_mut()) {
                                    r.text.push_str(sym);
                                    pf.para.text.push_str(sym);
                                }
                            }
                        }
                    }
                    _ => {
                        if ppr_depth > 0 && rpr_depth == 0 {
                            if let Some(pf) = p_stack.last_mut() {
                                apply_ppr_tag(&tag, &e, pf, doc_styles);
                            }
                        } else if rpr_depth > 0 {
                            if let Some(r) = r_stack.last_mut() {
                                apply_rpr_tag(&tag, &e, r);
                            } else if ppr_depth > 0 {
                                if let Some(pf) = p_stack.last_mut() {
                                    apply_rpr_tag(&tag, &e, &mut pf.p_default_rpr);
                                }
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if fallback_depth > 0 {
                    continue;
                }
                if anchor.in_pos_offset {
                    if let Ok(s) = t.unescape() {
                        if let Ok(emu) = s.trim().parse::<f32>() {
                            let px = emu / 9525.0;
                            if anchor.in_pos_h {
                                anchor.offset_x_px = Some(px);
                            } else if anchor.in_pos_v {
                                anchor.offset_y_px = Some(px);
                            }
                        }
                    }
                } else if in_t {
                    if let Ok(s) = t.unescape() {
                        if let (Some(r), Some(pf)) = (r_stack.last_mut(), p_stack.last_mut()) {
                            let normalized = normalize_wingdings(&s, r.font_family.as_deref());
                            r.text.push_str(&normalized);
                            pf.para.text.push_str(&normalized);
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = local_name_owned(e.name().as_ref());
                if tag == "Fallback" {
                    fallback_depth = fallback_depth.saturating_sub(1);
                    continue;
                }
                if fallback_depth > 0 {
                    continue;
                }
                match tag.as_str() {
                    "posOffset" => anchor.in_pos_offset = false,
                    "positionH" => anchor.in_pos_h = false,
                    "positionV" => anchor.in_pos_v = false,
                    "ln" => anchor.in_ln = false,
                    "anchor" => {
                        emit_floating_box(&mut anchor, &mut p_stack);
                        anchor = AnchorState::default();
                    }
                    "shape" | "rect" | "roundrect" | "oval"
                        if anchor.vml && e.name().as_ref().starts_with(b"v:") =>
                    {
                        emit_floating_box(&mut anchor, &mut p_stack);
                        anchor = AnchorState::default();
                    }
                    "inline" => anchor = AnchorState::default(),
                    "t" => in_t = false,
                    "tabs" => in_tabs = false,
                    "rPr" => rpr_depth = rpr_depth.saturating_sub(1),
                    "pPr" => ppr_depth = ppr_depth.saturating_sub(1),
                    "tblPr" => in_tbl_pr = false,
                    "tblBorders" => in_tbl_borders = false,
                    "tcBorders" => in_tc_borders = false,
                    "r" => {
                        if let Some(mut r) = r_stack.pop() {
                            if let Some(pf) = p_stack.last_mut() {
                                flush_run_text(&mut r, &mut pf.para);
                            }
                        }
                    }
                    "p" => {
                        if let Some(mut pf) = p_stack.pop() {
                            // Apply paragraph-default rPr font/size if not overridden by style
                            if let Some(fs) = pf.p_default_rpr.font_size {
                                pf.para.style.font_size = fs;
                            }
                            if let Some(ff) = &pf.p_default_rpr.font_family {
                                pf.para.style.font_family = ff.clone();
                            }
                            if let Some(r0) = pf.para.runs.iter().find(|r| !r.text.is_empty()) {
                                if let Some(ff) = &r0.font_family {
                                    pf.para.style.font_family = ff.clone();
                                }
                                if let Some(fs) = r0.font_size {
                                    pf.para.style.font_size = fs;
                                }
                                if let Some(c) = &r0.color {
                                    pf.para.style.color = c.clone();
                                }
                            }
                            pf.para.tab_stops.sort_by(|a, b| a.pos_pt.partial_cmp(&b.pos_pt).unwrap_or(std::cmp::Ordering::Equal));

                            if txbx_depth > 0 {
                                if anchor.active {
                                    anchor.txbx_paras.push(pf.para);
                                } else if let Some(outer) = p_stack.first_mut() {
                                    // Inline textbox: keep as subtle inline box without wiping images
                                    if !pf.para.text.trim().is_empty() {
                                        outer.para.floating_boxes.push(KeanFloatingBox {
                                            offset_x_px: 0.0,
                                            offset_y_px: 0.0,
                                            width_px: 200.0,
                                            height_px: 30.0,
                                            is_line: false,
                                            has_border: false,
                                            behind_doc: false,
                                            paragraphs: vec![pf.para],
                                            // Inline boxes are shown, not edited as boxes.
                                            source_box: None,
                                            changed: false,
                                        });
                                    }
                                }
                            } else if tbl_depth == 1 {
                                cur_cell_paras.push(pf.para);
                            } else if tbl_depth == 0 {
                                if p_stack.is_empty() {
                                    pf.para.source_index = Some(top_counter);
                                    top_counter += 1;
                                }
                                flat_paragraphs.push(pf.para.clone());
                                if pf.para.page_break_before {
                                    blocks.push(KeanBlock::SoftPageBreak);
                                }
                                blocks.push(KeanBlock::Paragraph(pf.para));
                            }
                        }
                    }
                    "txbxContent" => {
                        txbx_depth = txbx_depth.saturating_sub(1);
                    }
                    "tc" if tbl_depth == 1 && txbx_depth == 0 => {
                        cur_row_cells.push(KeanTableCell {
                            source_row: None,
                            source_col: None,
                            source_unchanged: false,
                            paragraphs: cur_cell_paras.clone(),
                            colspan: cur_cell_span,
                            rowspan: if cur_cell_vmerge_start { 1 } else { 1 },
                            vmerge_continue: cur_cell_vmerge_cont,
                            bg: cur_cell_bg.clone(),
                            // STRICT ECMA-376: NO fake default borders when none are specified!
                            border_all: false,
                            border_top: cur_cell_borders.top.clone(),
                            border_right: cur_cell_borders.right.clone(),
                            border_bottom: cur_cell_borders.bottom.clone(),
                            border_left: cur_cell_borders.left.clone(),
                            width_pct: None,
                        });
                    }
                    "tr" if tbl_depth == 1 && txbx_depth == 0 => {
                        cur_table_rows.push(cur_row_cells.clone());
                    }
                    "tbl" => {
                        if tbl_depth == 1 && txbx_depth == 0 {
                            t_counter += 1;
                            let nrows = cur_table_rows.len();
                            for r in 0..nrows {
                                let ncols = cur_table_rows[r].len();
                                for c in 0..ncols {
                                    // Inherit table-level borders where cell borders were not explicitly set
                                    if cur_table_rows[r][c].border_top.is_none() {
                                        cur_table_rows[r][c].border_top = if r == 0 {
                                            cur_tbl_borders.top.clone()
                                        } else {
                                            cur_tbl_borders.inside_h.clone()
                                        };
                                    }
                                    if cur_table_rows[r][c].border_bottom.is_none() {
                                        cur_table_rows[r][c].border_bottom = if r + 1 == nrows {
                                            cur_tbl_borders.bottom.clone()
                                        } else {
                                            cur_tbl_borders.inside_h.clone()
                                        };
                                    }
                                    if cur_table_rows[r][c].border_left.is_none() {
                                        cur_table_rows[r][c].border_left = if c == 0 {
                                            cur_tbl_borders.left.clone()
                                        } else {
                                            cur_tbl_borders.inside_v.clone()
                                        };
                                    }
                                    if cur_table_rows[r][c].border_right.is_none() {
                                        cur_table_rows[r][c].border_right = if c + 1 == ncols {
                                            cur_tbl_borders.right.clone()
                                        } else {
                                            cur_tbl_borders.inside_v.clone()
                                        };
                                    }

                                    if !cur_table_rows[r][c].vmerge_continue {
                                        let mut span = 1usize;
                                        for nr in (r + 1)..nrows {
                                            if c < cur_table_rows[nr].len()
                                                && cur_table_rows[nr][c].vmerge_continue
                                            {
                                                span += 1;
                                            } else {
                                                break;
                                            }
                                        }
                                        cur_table_rows[r][c].rowspan = span;
                                    }
                                }
                            }
                            let total_w: f32 = cur_grid_cols.iter().sum();
                            let col_widths_pct: Vec<f32> = if total_w > 0.0 {
                                cur_grid_cols.iter().map(|w| (w / total_w) * 100.0).collect()
                            } else {
                                Vec::new()
                            };
                            let plain_rows: Vec<Vec<String>> = cur_table_rows
                                .iter()
                                .map(|row| {
                                    row.iter()
                                        .map(|cell| {
                                            cell.paragraphs
                                                .iter()
                                                .map(|p| p.text.as_str())
                                                .collect::<Vec<_>>()
                                                .join("\n")
                                        })
                                        .collect()
                                })
                                .collect();
                            let source_index = Some(top_counter);
                            top_counter += 1;
                            let tbl = KeanTable {
                                source_index,
                                source_unchanged: false,
                                id: format!("tbl{}", t_counter),
                                rows: plain_rows,
                                rich_rows: cur_table_rows.clone(),
                                col_widths_pct,
                                width_pt: cur_tbl_width_pt,
                                indent_pt: cur_tbl_indent_pt,
                                has_borders: cur_tbl_borders.any_visible(),
                            };
                            flat_tables.push(tbl.clone());
                            blocks.push(KeanBlock::Table(tbl));
                        }
                        tbl_depth = tbl_depth.saturating_sub(1);
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(err.into()),
            _ => {}
        }
    }

    Ok((blocks, flat_paragraphs, flat_tables, image_count, margins))
}


/// Puts an anchored text box or drawn line on the outermost open paragraph.
fn emit_floating_box(anchor: &mut AnchorState, p_stack: &mut [ParaFrame]) {
    if !anchor.had_blip {
        let w = anchor.width_px.unwrap_or(140.0);
        let h = anchor.height_px.unwrap_or(0.0);
        let x = anchor.offset_x_px.unwrap_or(0.0);
        let y = anchor.offset_y_px.unwrap_or(0.0);
        let is_line = matches!(
            anchor.prst_geom.as_deref(),
            Some("line") | Some("straightConnector1")
        ) || (h <= 2.5 && anchor.has_visible_stroke && anchor.txbx_paras.is_empty());
        if !anchor.txbx_paras.is_empty() || is_line {
            if let Some(outer) = p_stack.first_mut() {
                outer.para.floating_boxes.push(KeanFloatingBox {
                    offset_x_px: x,
                    offset_y_px: y,
                    width_px: w,
                    height_px: h,
                    is_line,
                    has_border: anchor.has_visible_stroke && !anchor.stroke_no_fill,
                    behind_doc: anchor.behind_doc,
                    source_box: if anchor.txbx_paras.is_empty() { None } else { anchor.txbx_ord },
                    paragraphs: std::mem::take(&mut anchor.txbx_paras),
                    changed: false,
                });
            }
        }
    }
}

struct VmlPosition {
    left_px: f32,
    top_px: f32,
    width_px: Option<f32>,
    height_px: Option<f32>,
    z_index: i64,
}

/// Reads the CSS-like `style` of a VML shape. Only absolutely placed shapes count:
/// inline VML pictures keep flowing with the text.
fn parse_vml_position(style: &str) -> Option<VmlPosition> {
    let mut absolute = false;
    let (mut left, mut top, mut width, mut height, mut z) = (0.0f32, 0.0f32, None, None, 0i64);
    for part in style.split(';') {
        let Some((k, v)) = part.split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "position" => absolute = v == "absolute",
            "margin-left" => left = css_len_px(v).unwrap_or(0.0),
            "margin-top" => top = css_len_px(v).unwrap_or(0.0),
            "width" => width = css_len_px(v),
            "height" => height = css_len_px(v),
            "z-index" => z = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    absolute.then_some(VmlPosition { left_px: left, top_px: top, width_px: width, height_px: height, z_index: z })
}

/// CSS length in VML (pt, in, cm, mm, px, or bare EMU-free numbers as px) to 96-dpi px.
fn css_len_px(v: &str) -> Option<f32> {
    let v = v.trim();
    let (num, unit) = match v.find(|c: char| c.is_ascii_alphabetic()) {
        Some(i) => (&v[..i], &v[i..]),
        None => (v, "px"),
    };
    let n: f32 = num.trim().parse().ok()?;
    Some(match unit {
        "pt" => n * 96.0 / 72.0,
        "in" => n * 96.0,
        "cm" => n * 96.0 / 2.54,
        "mm" => n * 96.0 / 25.4,
        _ => n,
    })
}

fn push_image_if_found(
    e: &BytesStart<'_>,
    media_map: &HashMap<String, String>,
    anchor: &mut AnchorState,
    p_stack: &mut Vec<ParaFrame>,
    image_count: &mut usize,
) {
    let Some(rid) = get_embed_rid(e) else { return };
    let Some(url) = media_map.get(&rid) else { return };
    *image_count += 1;
    let run = KeanRun {
        text: String::new(),
        image_data_url: Some(url.clone()),
        image_width_px: anchor.width_px,
        image_height_px: anchor.height_px,
        image_floating: anchor.active,
        image_offset_x_px: anchor.offset_x_px,
        image_offset_y_px: anchor.offset_y_px,
        image_behind_doc: anchor.behind_doc,
        image_rel_h: anchor.rel_h.clone(),
        ..new_empty_run()
    };
    if let Some(pf) = p_stack.first_mut() {
        pf.para.runs.push(run);
    }
}

fn normalize_wingdings(s: &str, font: Option<&str>) -> String {
    if !font.map(|f| f.eq_ignore_ascii_case("Wingdings")).unwrap_or(false) {
        return s.to_string();
    }
    s.chars()
        .map(|c| match c {
            'o' | 'q' | '\u{F06F}' | '\u{F0A8}' => '☐',
            'þ' | 'ü' | '\u{F0FE}' | '\u{F0FC}' | '\u{F052}' => '☑',
            _ => c,
        })
        .collect()
}

fn parse_border_css(e: &BytesStart<'_>) -> Option<String> {
    let val = get_attr(e, "val").unwrap_or_default();
    if val == "none" || val == "nil" || val.is_empty() {
        return Some("none".to_string());
    }
    let sz_eighth_pt = get_attr(e, "sz")
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(4.0);
    let px = (sz_eighth_pt / 6.0).clamp(0.75, 3.0);
    let color = get_attr(e, "color")
        .filter(|c| c.len() == 6 && c != "auto")
        .map(|c| format!("#{}", c))
        .unwrap_or_else(|| "#1e293b".to_string());
    let style = if val.contains("dot") {
        "dotted"
    } else if val.contains("dash") {
        "dashed"
    } else if val == "double" {
        "double"
    } else {
        "solid"
    };
    Some(format!("{:.2}px {} {}", px, style, color))
}

/// Estimates block vertical height in `pt` so multi-page `.docx` files without `<w:lastRenderedPageBreak/>`
/// split cleanly across A4 sheets (841.9 pt total height minus top & bottom margins).
fn estimate_block_height_pt(blk: &KeanBlock, content_width_pt: f32) -> f32 {
    match blk {
        KeanBlock::PageBreak | KeanBlock::SoftPageBreak => 9999.0,
        KeanBlock::Paragraph(p) => {
            let mut max_inline_img_pt = 0.0f32;
            for r in &p.runs {
                if !r.image_floating && r.image_data_url.is_some() {
                    let h_px = r.image_height_px.unwrap_or(120.0);
                    max_inline_img_pt = max_inline_img_pt.max(h_px * 0.75);
                }
            }
            let base_char_count = p.text.chars().filter(|c| !is_thai_combining(*c)).count();
            let avail_w = (content_width_pt - p.indent_left_pt.max(0.0)).max(120.0);
            let approx_text_w = (base_char_count as f32 * p.style.font_size * 0.40)
                + p.first_line_pt.max(0.0);
            let lines = (approx_text_w / avail_w).ceil().max(1.0);
            let line_pt = p.style.font_size * p.style.line_height.max(1.05);
            let text_h = lines * line_pt + p.style.space_before + p.style.space_after;
            text_h.max(max_inline_img_pt)
        }
        KeanBlock::Table(tbl) => {
            let mut h = 4.0f32;
            let cols = tbl.rich_rows.first().map(|r| r.len().max(1)).unwrap_or(1) as f32;
            let cell_w = (content_width_pt / cols).max(80.0);
            for row in &tbl.rich_rows {
                let mut row_h = 18.0f32;
                for cell in row {
                    if cell.vmerge_continue {
                        continue;
                    }
                    let ch: f32 = cell
                        .paragraphs
                        .iter()
                        .map(|cp| estimate_block_height_pt(&KeanBlock::Paragraph(cp.clone()), cell_w))
                        .sum();
                    if cell.rowspan <= 1 {
                        row_h = row_h.max(ch + 3.0);
                    }
                }
                h += row_h;
            }
            h
        }
    }
}

fn is_thai_combining(c: char) -> bool {
    matches!(
        c as u32,
        0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
    )
}

fn estimate_text_width_pt(text: &str, font_size_pt: f32) -> f32 {
    let mut w = 0.0f32;
    for ch in text.chars() {
        if is_thai_combining(ch) {
            continue;
        }
        w += if ch == ' ' {
            font_size_pt * 0.26
        } else if ch.is_ascii() {
            font_size_pt * 0.50
        } else {
            // Thai Sarabun base glyph average width (~0.45 em so tabs never overflow line end)
            font_size_pt * 0.45
        };
    }
    w
}

fn render_blocks_to_html(blocks: &[KeanBlock], margins: &KeanPageMargins) -> (String, usize) {
    const CM_TO_PT: f32 = 28.3465;
    let page_h_pt = 29.7 * CM_TO_PT;
    let page_w_pt = 21.0 * CM_TO_PT;
    let usable_h_pt = (page_h_pt - (margins.top_cm + margins.bottom_cm) * CM_TO_PT - 14.0).max(360.0);
    let content_w_pt = (page_w_pt - (margins.left_cm + margins.right_cm) * CM_TO_PT).max(240.0);

    let mut pages: Vec<String> = vec![String::new()];
    let mut cur_y_pt = 0.0f32;

    for blk in blocks {
        match blk {
            KeanBlock::PageBreak | KeanBlock::SoftPageBreak => {
                if !pages.last().map(|s| s.is_empty()).unwrap_or(true) {
                    pages.push(String::new());
                    cur_y_pt = 0.0;
                }
            }
            KeanBlock::Paragraph(p) => {
                let est_h = estimate_block_height_pt(blk, content_w_pt);
                if cur_y_pt > 60.0 && cur_y_pt + est_h > usable_h_pt {
                    pages.push(String::new());
                    cur_y_pt = 0.0;
                }
                pages
                    .last_mut()
                    .unwrap()
                    .push_str(&render_paragraph_html(p, content_w_pt));
                cur_y_pt += est_h;
            }
            KeanBlock::Table(tbl) => {
                let est_h = estimate_block_height_pt(blk, content_w_pt);
                if cur_y_pt > 80.0 && cur_y_pt + est_h > usable_h_pt {
                    pages.push(String::new());
                    cur_y_pt = 0.0;
                }
                pages
                    .last_mut()
                    .unwrap()
                    .push_str(&render_table_html(tbl, content_w_pt));
                cur_y_pt += est_h;
            }
        }
    }
    if pages.len() > 1 && pages.last().map(|s| s.trim().is_empty()).unwrap_or(false) {
        pages.pop();
    }
    let count = pages.len().max(1);
    let pad_style = format!(
        "padding:{:.2}cm {:.2}cm {:.2}cm {:.2}cm;",
        margins.top_cm, margins.right_cm, margins.bottom_cm, margins.left_cm
    );
    let html = pages
        .into_iter()
        .enumerate()
        .map(|(i, inner)| {
            format!(
                r#"<div class="doc-page" data-page="{}"><div class="doc-watermark" hidden></div><div class="doc-page-inner" style="{}">{}</div><div class="doc-page-num">หน้า {} / {}</div></div>"#,
                i + 1,
                pad_style,
                if inner.is_empty() { "<p>&nbsp;</p>".to_string() } else { inner },
                i + 1,
                count
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    (html, count)
}

fn render_paragraph_html(p: &KeanParagraph, content_w_pt: f32) -> String {
    let align_css = match p.style.align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
        TextAlign::Justify => "justify",
        // The editor script (thai-layout.js) spreads the spare space over every character of
        // each line, as Word does; `justify` is only the fallback before it runs.
        TextAlign::ThaiDistribute | TextAlign::Distribute => "justify",
    };
    let mut inner = String::new();
    let mut has_floating = !p.floating_boxes.is_empty();

    // Emit anchored lines & textboxes first (positioned relative to paragraph origin)
    for fb in &p.floating_boxes {
        let z = if fb.behind_doc { 0 } else { 2 };
        if fb.is_line {
            inner.push_str(&format!(
                r#"<span class="doc-float-line" contenteditable="false" style="left:{:.1}px;top:{:.1}px;width:{:.1}px;z-index:{};"></span>"#,
                fb.offset_x_px,
                fb.offset_y_px,
                fb.width_px.max(12.0),
                z
            ));
        } else {
            let border_css = if fb.has_border {
                "border:1px solid #1e293b;background:#ffffff;padding:3px 6px;"
            } else {
                "border:0;background:transparent;padding:0;"
            };
            let box_w = if !fb.has_border && fb.paragraphs.len() == 1 && fb.paragraphs[0].text.trim().chars().count() <= 8 {
                // Short label textbox (e.g., 'ระหว่าง' = 7 chars beside '{'): don't let oversized 250px frame center-shift it into next column
                fb.width_px.min(72.0).max(24.0)
            } else {
                fb.width_px.max(24.0)
            };
            let box_inner: String = fb
                .paragraphs
                .iter()
                .enumerate()
                .map(|(ti, tp)| {
                    let p_html = render_paragraph_html(tp, (box_w * 0.75).max(48.0));
                    p_html
                        .replacen("<p style=\"", &format!("<span data-tp=\"{}\" style=\"display:block;", ti), 1)
                        .trim_end_matches("</p>")
                        .to_string()
                        + "</span>"
                })
                .collect::<Vec<_>>()
                .join("");
            // `data-tb` names the box for saving; boxes without one (inline text boxes)
            // are shown but not edited.
            let tb_attrs = match fb.source_box {
                Some(k) => format!(r#" data-tb="{}" data-w="{:.1}" data-h="{:.1}""#, k, fb.width_px, fb.height_px),
                None => r#" contenteditable="false""#.to_string(),
            };
            inner.push_str(&format!(
                r#"<span class="doc-float-txbx"{} style="display:block;left:{:.1}px;top:{:.1}px;width:{:.1}px;min-height:{:.1}px;z-index:{};{}">{}</span>"#,
                tb_attrs,
                fb.offset_x_px,
                fb.offset_y_px,
                box_w,
                fb.height_px.max(14.0),
                z,
                border_css,
                box_inner
            ));
        }
    }

    let mut cursor_x_pt = (p.indent_left_pt + p.first_line_pt).max(0.0);

    if p.runs.is_empty() {
        if p.text.is_empty() {
            inner.push_str("&nbsp;");
        } else {
            inner.push_str(&html_escape(&p.text));
        }
    } else {
        let mut any_visible_content = false;
        // Each picture carries its place among the paragraph's pictures (data-img), so
        // the editor's changes to it can be written back into its own XML.
        let mut img_k = 0usize;
        for r in &p.runs {
            if let Some(url) = &r.image_data_url {
                let k = img_k;
                img_k += 1;
                let w_px = r.image_width_px.unwrap_or(112.0).min(640.0);
                if r.image_floating && w_px <= 240.0 {
                    has_floating = true;
                    let left = r.image_offset_x_px.unwrap_or(230.0).clamp(-30.0, 560.0);
                    let top = r.image_offset_y_px.unwrap_or(0.0).clamp(-20.0, 320.0);
                    let z = if r.image_behind_doc { 0 } else { 2 };
                    let h_est = r.image_height_px.unwrap_or(w_px);
                    let is_tall_brace = w_px < 36.0 && h_est > 60.0;
                    if is_tall_brace {
                        inner.push_str(&format!(
                            r#"<img data-img="{k}" src="{}" class="doc-float-img" style="left:{:.1}px;top:{:.1}px;width:{:.1}px;height:{:.1}px;object-fit:fill;z-index:{};" alt="วงเล็บ"/>"#,
                            url, left, (top * 0.2).max(0.0), w_px.max(12.0), (h_est * 0.68).clamp(44.0, 72.0), z
                        ));
                    } else {
                        inner.push_str(&format!(
                            r#"<img data-img="{k}" src="{}" class="doc-float-img" style="left:{:.1}px;top:{:.1}px;width:{:.1}px;height:auto;z-index:{};" alt="ตราครุฑ/รูปภาพประกอบ"/>"#,
                            url, left, top, w_px, z
                        ));
                    }
                } else {
                    any_visible_content = true;
                    cursor_x_pt += w_px * 0.75;
                    inner.push_str(&format!(
                        r#"<img data-img="{k}" src="{}" style="width:{:.0}px;max-width:100%;height:auto;vertical-align:middle;" alt="รูปภาพในเอกสาร"/>"#,
                        url, w_px
                    ));
                }
                continue;
            }
            if r.is_tab {
                let (next_x_pt, stop_leader) = next_tab_stop_pt(cursor_x_pt, &p.tab_stops, content_w_pt);
                let raw_w = next_x_pt - cursor_x_pt;
                // Leave slight breathing room on tabs so trailing Thai words ('ผู้รับเงิน') don't wrap onto line 2
                let tab_w_pt = (raw_w * 0.88).clamp(10.0, (content_w_pt - 24.0).max(80.0));
                cursor_x_pt = next_x_pt;

                let mut tab_st = format!("display:inline-block;width:{:.1}pt;", tab_w_pt);
                // Never draw a dotted underline on a leading indent tab before any text on the line!
                let is_leading_indent_tab = !any_visible_content;
                any_visible_content = true;
                if !is_leading_indent_tab && (r.underline_dotted || stop_leader.as_deref() == Some("dot")) {
                    tab_st.push_str("border-bottom:1px dotted #1e293b;height:0.92em;vertical-align:baseline;");
                } else if !is_leading_indent_tab && (r.underline || stop_leader.as_deref() == Some("underscore")) {
                    tab_st.push_str("border-bottom:1px solid #1e293b;height:0.92em;vertical-align:baseline;");
                }
                // Not editable: the caret cannot land inside a tab and lose what is typed there.
                inner.push_str(&format!(r#"<span class="doc-tab" contenteditable="false" style="{}">&nbsp;</span>"#, tab_st));
                continue;
            }
            if r.is_break {
                cursor_x_pt = p.indent_left_pt.max(0.0);
                inner.push_str("<br/>");
                continue;
            }

            if !r.text.is_empty() {
                any_visible_content = true;
            }
            let run_fs = r.font_size.unwrap_or(p.style.font_size);
            cursor_x_pt += estimate_text_width_pt(&r.text, run_fs);
            if cursor_x_pt > content_w_pt {
                cursor_x_pt = p.indent_left_pt.max(0.0) + (cursor_x_pt % content_w_pt.max(120.0));
            }

            let mut st = String::new();
            if r.bold {
                st.push_str("font-weight:700;");
            }
            if r.italic {
                st.push_str("font-style:italic;");
            }
            if r.underline_dotted {
                st.push_str("border-bottom:1px dotted #1e293b;");
            } else if r.underline {
                st.push_str("text-decoration:underline;");
            }
            if let Some(fs) = r.font_size {
                st.push_str(&format!("font-size:{:.1}pt;", fs.clamp(4.0, 72.0)));
            }
            if let Some(c) = &r.color {
                st.push_str(&format!("color:{};", c));
            }
            if let Some(ls) = r.letter_spacing_pt {
                st.push_str(&format!("letter-spacing:{:.2}pt;", ls));
            }
            if let Some(ff) = &r.font_family {
                let esc = html_escape(ff);
                st.push_str(&format!(
                    "font-family:'{}','TH SarabunIT๙','THSarabunIT๙','TH SarabunPSK','TH Sarabun New','Sarabun',sans-serif;",
                    esc
                ));
            }
            if st.is_empty() {
                inner.push_str(&html_escape(&r.text));
            } else {
                inner.push_str(&format!(r#"<span style="{}">{}</span>"#, st, html_escape(&r.text)));
            }
        }
        if !any_visible_content {
            // Preserve exact single-line vertical step for empty/anchor-only paragraphs without giant min-height!
            inner.push_str("&nbsp;");
        }
    }

    // IMPORTANT: Do NOT set min-height:112px for behindDoc Garuda! In Word, wrapNone/behindDoc takes ZERO vertical flow space.
    let pos_css = if has_floating { "position:relative;" } else { "" };
    let font_esc = html_escape(&p.style.font_family);
    let style = format!(
        "{}white-space:pre-wrap;margin:{:.1}pt 0 {:.1}pt 0;padding-left:{:.1}pt;padding-right:{:.1}pt;text-indent:{:.1}pt;text-align:{};line-height:{:.2};font-size:{:.1}pt;font-family:'{}','TH SarabunIT๙','THSarabunIT๙','TH SarabunPSK','TH Sarabun New','Sarabun',sans-serif;",
        pos_css,
        p.style.space_before.clamp(0.0, 60.0),
        p.style.space_after.clamp(0.0, 36.0),
        p.indent_left_pt.clamp(0.0, 480.0),
        p.indent_right_pt.clamp(0.0, 240.0),
        p.first_line_pt.clamp(-180.0, 520.0),
        align_css,
        p.style.line_height.clamp(0.95, 2.2),
        p.style.font_size.clamp(6.0, 72.0),
        font_esc,
    );
    format!(r#"<p style="{}"{}>{}</p>"#, style, paragraph_data_attrs(p), inner)
}

/// Word alignment value for the `data-jc` attribute and the writer.
pub(crate) fn jc_value(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
        TextAlign::Justify => "both",
        TextAlign::ThaiDistribute => "thaiDistribute",
        TextAlign::Distribute => "distribute",
    }
}

/// Attributes the editor needs to keep Word's alignment exactly and to tell the writer
/// which original paragraph a `<p>` came from. They go after `style` on purpose: textbox
/// rendering rewrites the leading `<p style="` into a `<span>`.
fn paragraph_data_attrs(p: &KeanParagraph) -> String {
    let mut out = format!(r#" data-jc="{}""#, jc_value(p.style.align));
    if matches!(p.style.align, TextAlign::ThaiDistribute | TextAlign::Distribute) {
        out.push_str(r#" class="thai-dist""#);
    }
    if let Some(i) = p.source_index {
        out.push_str(&format!(r#" data-src="{}""#, i));
    }
    if p.page_break_before {
        out.push_str(r#" data-pbb="1""#);
    }
    out
}

fn next_tab_stop_pt(
    cursor_x_pt: f32,
    stops: &[KeanTabStop],
    content_w_pt: f32,
) -> (f32, Option<String>) {
    for st in stops {
        let target = st.pos_pt.min(content_w_pt);
        if target > cursor_x_pt + 2.0 {
            return (target, st.leader.clone());
        }
    }
    // Default Word tab stop interval: every 0.5 inch = 36 pt (720 twips)
    let next_default = ((cursor_x_pt / 36.0).floor() + 1.0) * 36.0;
    (next_default.min(content_w_pt), None)
}

fn render_table_html(tbl: &KeanTable, content_w_pt: f32) -> String {
    let mut tbl_style = String::from("border-collapse:collapse;");
    if let Some(w_pt) = tbl.width_pt {
        let pct = ((w_pt / content_w_pt) * 100.0).clamp(25.0, 100.0);
        tbl_style.push_str(&format!("width:{:.2}%;", pct));
    } else {
        tbl_style.push_str("width:100%;");
    }
    if tbl.indent_pt.abs() > 0.5 {
        tbl_style.push_str(&format!("margin-left:{:.1}pt;", tbl.indent_pt.clamp(-36.0, 240.0)));
    }
    let borderless_cls = if tbl.has_borders {
        "doc-table"
    } else {
        "doc-table doc-table-noborder"
    };
    let src_attr = tbl
        .source_index
        .map(|i| format!(r#" data-src="{}""#, i))
        .unwrap_or_default();
    let mut out = format!(r#"<table class="{}" style="{}"{}>"#, borderless_cls, tbl_style, src_attr);
    if !tbl.col_widths_pct.is_empty() {
        out.push_str("<colgroup>");
        for w in &tbl.col_widths_pct {
            out.push_str(&format!(r#"<col style="width:{:.2}%">"#, w));
        }
        out.push_str("</colgroup>");
    }
    let ncols_est = tbl.col_widths_pct.len().max(1);
    for (ri, row) in tbl.rich_rows.iter().enumerate() {
        out.push_str("<tr>");
        for (ci, cell) in row.iter().enumerate() {
            if cell.vmerge_continue {
                continue;
            }
            let mut st = String::from("vertical-align:top;padding:0.5pt 4pt;");
            if let Some(bg) = &cell.bg {
                st.push_str(&format!("background:{};", bg));
            }
            let mut any_cell_b = false;
            if let Some(b) = &cell.border_top {
                st.push_str(&format!("border-top:{};", b));
                any_cell_b = true;
            }
            if let Some(b) = &cell.border_right {
                st.push_str(&format!("border-right:{};", b));
                any_cell_b = true;
            }
            if let Some(b) = &cell.border_bottom {
                st.push_str(&format!("border-bottom:{};", b));
                any_cell_b = true;
            }
            if let Some(b) = &cell.border_left {
                st.push_str(&format!("border-left:{};", b));
                any_cell_b = true;
            }
            if !any_cell_b && !cell.border_all {
                st.push_str("border:none;");
            }
            let rs = if cell.rowspan > 1 {
                format!(r#" rowspan="{}""#, cell.rowspan)
            } else {
                String::new()
            };
            let cell_w_pt = if !tbl.col_widths_pct.is_empty() && ci < tbl.col_widths_pct.len() {
                let pct_sum: f32 = tbl.col_widths_pct[ci..(ci + cell.colspan).min(tbl.col_widths_pct.len())]
                    .iter()
                    .sum();
                (content_w_pt * pct_sum / 100.0).max(40.0)
            } else {
                (content_w_pt / ncols_est as f32 * cell.colspan as f32).max(40.0)
            };
            out.push_str(&format!(
                r#"<td colspan="{}"{} style="{}" data-cell="{},{}">"#,
                cell.colspan, rs, st, ri, ci
            ));
            for p in &cell.paragraphs {
                out.push_str(&render_paragraph_html(p, cell_w_pt));
            }
            out.push_str("</td>");
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
    out
}

fn new_empty_paragraph(idx: usize) -> KeanParagraph {
    KeanParagraph {
        id: format!("p{}", idx),
        text: String::new(),
        style: ParagraphStyle {
            align: TextAlign::Left,
            ..ParagraphStyle::default()
        },
        indent_left_pt: 0.0,
        indent_right_pt: 0.0,
        first_line_pt: 0.0,
        tab_stops: Vec::new(),
        floating_boxes: Vec::new(),
        runs: Vec::new(),
        page_break_before: false,
        source_index: None,
        source_unchanged: false,
        deleted_boxes: Vec::new(),
        image_edits: Vec::new(),
    }
}

fn new_empty_run() -> KeanRun {
    KeanRun {
        text: String::new(),
        bold: false,
        italic: false,
        underline: false,
        underline_dotted: false,
        font_family: None,
        font_size: None,
        color: None,
        letter_spacing_pt: None,
        is_tab: false,
        is_break: false,
        image_data_url: None,
        image_width_px: None,
        image_height_px: None,
        image_floating: false,
        image_offset_x_px: None,
        image_offset_y_px: None,
        image_behind_doc: false,
        image_rel_h: None,
        image_wrap: None,
        strike: false,
        highlight: None,
        vert_align: None,
    }
}

#[cfg(test)]
pub(crate) fn empty_run_for_tests() -> KeanRun {
    new_empty_run()
}

fn flush_run_text(run: &mut KeanRun, p: &mut KeanParagraph) {
    if !run.text.is_empty() {
        p.runs.push(run.clone());
        run.text.clear();
    }
}

fn local_name_owned(raw: &[u8]) -> String {
    let slice = if let Some(pos) = raw.iter().rposition(|b| *b == b':') {
        &raw[pos + 1..]
    } else {
        raw
    };
    String::from_utf8_lossy(slice).to_string()
}

fn get_attr(e: &BytesStart<'_>, target: &str) -> Option<String> {
    for attr in e.attributes().flatten() {
        if local_name_owned(attr.key.as_ref()) == target {
            return Some(String::from_utf8_lossy(&attr.value).to_string());
        }
    }
    None
}

fn get_embed_rid(e: &BytesStart<'_>) -> Option<String> {
    get_attr(e, "embed").or_else(|| get_attr(e, "id"))
}

fn parse_extent_px(e: &BytesStart<'_>) -> (Option<f32>, Option<f32>) {
    let cx = get_attr(e, "cx")
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| v / 9525.0);
    let cy = get_attr(e, "cy")
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| v / 9525.0);
    (cx, cy)
}

fn apply_ppr_tag(tag: &str, e: &BytesStart<'_>, pf: &mut ParaFrame, doc_styles: &DocStyles) {
    match tag {
        "pStyle" => {
            if let Some(sid) = get_attr(e, "val") {
                pf.para.style.font_size = doc_styles.resolve_font_size(Some(&sid));
                if let Some(ff) = doc_styles.resolve_font_family(Some(&sid)) {
                    pf.para.style.font_family = ff;
                }
                if let Some(st) = doc_styles.styles.get(&sid) {
                    if let Some(al) = st.align {
                        pf.para.style.align = al;
                    }
                    if let Some(b) = st.bold {
                        pf.para.style.bold = b;
                        pf.p_default_rpr.bold = b;
                    }
                    if let Some(i) = st.italic {
                        pf.para.style.italic = i;
                        pf.p_default_rpr.italic = i;
                    }
                }
                pf.style_id = Some(sid);
            }
        }
        "jc" => apply_jc(e, &mut pf.para.style),
        "ind" => apply_ind(e, &mut pf.para),
        "spacing" => apply_spacing(e, &mut pf.para.style),
        "pageBreakBefore" => pf.para.page_break_before = true,
        _ => {}
    }
}

fn apply_rpr_tag(tag: &str, e: &BytesStart<'_>, r: &mut KeanRun) {
    match tag {
        "b" | "bCs" => {
            let val = get_attr(e, "val").unwrap_or_default();
            r.bold = val != "0" && val != "false";
        }
        "i" | "iCs" => {
            let val = get_attr(e, "val").unwrap_or_default();
            r.italic = val != "0" && val != "false";
        }
        "u" => apply_u(e, r),
        "sz" | "szCs" => {
            if let Some(v) = get_attr(e, "val").and_then(|s| s.parse::<f32>().ok()) {
                // For Thai documents, szCs takes priority when both sz and szCs exist
                if tag == "szCs" || r.font_size.is_none() {
                    r.font_size = Some(v / 2.0);
                }
            }
        }
        "rFonts" => {
            if let Some(f) = get_attr(e, "cs").or_else(|| get_attr(e, "ascii")) {
                r.font_family = Some(f);
            }
        }
        "color" => {
            if let Some(val) = get_attr(e, "val") {
                if val.len() == 6 && val != "auto" {
                    r.color = Some(format!("#{}", val));
                }
            }
        }
        "spacing" => {
            if let Some(val) = get_attr(e, "val").and_then(|s| s.parse::<f32>().ok()) {
                r.letter_spacing_pt = Some((val / 20.0).clamp(-2.0, 4.0));
            }
        }
        "strike" | "dstrike" => {
            let val = get_attr(e, "val").unwrap_or_default();
            r.strike = val != "0" && val != "false";
        }
        "highlight" => {
            r.highlight = get_attr(e, "val").and_then(|v| highlight_to_css(&v));
        }
        "vertAlign" => {
            r.vert_align = get_attr(e, "val").filter(|v| v == "superscript" || v == "subscript");
        }
        _ => {}
    }
}

/// Word's named highlight colours (ST_HighlightColor) as CSS hex.
pub(crate) fn highlight_to_css(name: &str) -> Option<String> {
    let hex = match name {
        "yellow" => "#ffff00",
        "green" => "#00ff00",
        "cyan" => "#00ffff",
        "magenta" => "#ff00ff",
        "blue" => "#0000ff",
        "red" => "#ff0000",
        "darkBlue" => "#000080",
        "darkCyan" => "#008080",
        "darkGreen" => "#008000",
        "darkMagenta" => "#800080",
        "darkRed" => "#800000",
        "darkYellow" => "#808000",
        "darkGray" => "#808080",
        "lightGray" => "#c0c0c0",
        "black" => "#000000",
        "white" => "#ffffff",
        _ => return None,
    };
    Some(hex.to_string())
}

fn apply_u(e: &BytesStart<'_>, r: &mut KeanRun) {
    let val = get_attr(e, "val").unwrap_or_else(|| "single".to_string());
    if val == "none" {
        r.underline = false;
        r.underline_dotted = false;
    } else if val.contains("dot") || val.contains("dash") {
        r.underline_dotted = true;
        r.underline = false;
    } else {
        r.underline = true;
        r.underline_dotted = false;
    }
}

fn apply_jc(e: &BytesStart<'_>, style: &mut ParagraphStyle) {
    if let Some(val) = get_attr(e, "val") {
        style.align = match val.as_str() {
            "center" => TextAlign::Center,
            "right" | "end" => TextAlign::Right,
            "both" | "justify" => TextAlign::Justify,
            "distribute" | "lowKashida" | "mediumKashida" | "highKashida" => TextAlign::Distribute,
            "thaiDistribute" => TextAlign::ThaiDistribute,
            _ => TextAlign::Left,
        };
    }
}

fn apply_ind(e: &BytesStart<'_>, p: &mut KeanParagraph) {
    if let Some(left) = get_attr(e, "left").or_else(|| get_attr(e, "start")) {
        if let Ok(twips) = left.parse::<f32>() {
            p.indent_left_pt = twips / 20.0;
        }
    }
    if let Some(right) = get_attr(e, "right").or_else(|| get_attr(e, "end")) {
        if let Ok(twips) = right.parse::<f32>() {
            if twips > 0.0 {
                p.indent_right_pt = twips / 20.0;
            }
        }
    }
    if let Some(fl) = get_attr(e, "firstLine") {
        if let Ok(twips) = fl.parse::<f32>() {
            p.first_line_pt = twips / 20.0;
        }
    } else if let Some(hang) = get_attr(e, "hanging") {
        if let Ok(twips) = hang.parse::<f32>() {
            p.first_line_pt = -(twips / 20.0);
        }
    }
}

fn apply_spacing(e: &BytesStart<'_>, style: &mut ParagraphStyle) {
    if let Some(before) = get_attr(e, "before").and_then(|s| s.parse::<f32>().ok()) {
        style.space_before = before / 20.0;
    }
    if let Some(after) = get_attr(e, "after").and_then(|s| s.parse::<f32>().ok()) {
        style.space_after = after / 20.0;
    }
    if let Some(line) = get_attr(e, "line").and_then(|s| s.parse::<f32>().ok()) {
        let rule = get_attr(e, "lineRule").unwrap_or_else(|| "auto".to_string());
        if rule == "exact" || rule == "atLeast" {
            let pt = line / 20.0;
            style.line_height = (pt / style.font_size.max(10.0)).clamp(0.95, 2.2);
        } else if line >= 100.0 && line <= 600.0 {
            style.line_height = ((line / 240.0) * 1.08).clamp(0.98, 2.2);
        }
    }
}

fn extract_tag_text(xml: &str, target: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let mut inside = false;
    let mut out = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if local_name_owned(e.name().as_ref()) == target => inside = true,
            Ok(Event::Text(t)) if inside => {
                if let Ok(s) = t.unescape() {
                    out.push_str(&s);
                }
            }
            Ok(Event::End(e)) if local_name_owned(e.name().as_ref()) == target => return Some(out),
            Ok(Event::Eof) => break,
            _ => {}
        }
    }
    None
}
