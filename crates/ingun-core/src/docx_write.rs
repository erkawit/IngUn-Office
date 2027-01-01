//! Writing `.docx` files that Microsoft Word opens exactly as intended.
//!
//! Two paths:
//!
//! * **Keep the original file** (`KeanDocument::source_docx_b64` is set, the document was
//!   opened from a .docx). Every part of the original package is copied unchanged
//!   (styles, numbering, headers and footers, theme, fonts, settings, comments, media).
//!   In `word/document.xml` only the top-level paragraphs and tables the user changed are
//!   rewritten; everything else, including section breaks, content controls and
//!   bookmarks between paragraphs, is copied byte for byte. An edited paragraph keeps its
//!   original paragraph properties (style, numbering, tabs, borders, section break) with
//!   only the alignment, indents and spacing the user changed patched in, and keeps
//!   floating pictures and shapes anchored to it (for example the Garuda emblem).
//!   An edited table keeps its table properties and every untouched cell.
//! * **New file** (no original): a complete package with Thai-ready defaults
//!   (TH SarabunPSK 16 pt, `w:lang w:bidi="th-TH"`), real runs (bold, italic, underline,
//!   colours, sizes, fonts, tabs, line breaks, pictures), tables with merged cells, borders
//!   and shading, page margins, and blocks in the order they appear on the page.
//!
//! Alignment is written as Word expects: `thaiDistribute` (จัดกระจายแบบไทย),
//! `distribute`, `both` (justify), `left`, `center`, `right`.

use crate::docx::{jc_value, read_docx};
use crate::models::{
    KeanBlock, KeanDocument, KeanPageMargins, KeanParagraph, KeanRun, KeanTable, KeanTableCell,
    TextAlign,
};
use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[path = "docx_picture.rs"]
mod docx_picture;
#[path = "docx_textbox.rs"]
mod textbox;

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_V: &str = "urn:schemas-microsoft-com:vml";
const NS_O: &str = "urn:schemas-microsoft-com:office:office";
const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

const TWIPS_PER_CM: f32 = 566.929;
const EMU_PER_PX: f32 = 9525.0;
/// The editor renders Thai fonts with line-height = (Word line / 240) × 1.08.
const HTML_LINE_FACTOR: f32 = 1.08;
const DEFAULT_FONT: &str = "TH SarabunPSK";

/// Entry point used by the apps and the web server.
pub fn write_docx(doc: &KeanDocument) -> Result<Vec<u8>> {
    if let Some(b64) = doc.source_docx_b64.as_deref().filter(|s| !s.trim().is_empty()) {
        let original = B64.decode(b64.trim()).context("ไฟล์ต้นฉบับ (base64) ไม่ถูกต้อง")?;
        match write_docx_keeping_original(doc, &original) {
            Ok(bytes) => return Ok(bytes),
            // A damaged or unusual original should not stop the user from saving.
            Err(_) => return write_docx_new(doc),
        }
    }
    write_docx_new(doc)
}

// ---------------------------------------------------------------------------------------
// Shared XML helpers
// ---------------------------------------------------------------------------------------

/// Escapes text for XML and drops characters XML 1.0 does not allow.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

fn has_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

fn twips(pt: f32) -> i64 {
    (pt * 20.0).round() as i64
}

/// `#rrggbb` / `rrggbb` / `rgb(r, g, b)` → `RRGGBB`. Black and the editor's default text
/// colour become `None` so Word keeps its automatic colour.
fn color_hex(css: &str) -> Option<String> {
    let s = css.trim();
    let hex = if let Some(h) = s.strip_prefix('#') {
        if h.len() == 3 {
            h.chars().flat_map(|c| [c, c]).collect::<String>()
        } else {
            h.to_string()
        }
    } else if let Some(inner) = s.strip_prefix("rgb(").or_else(|| s.strip_prefix("rgba(")) {
        let parts: Vec<f32> = inner
            .trim_end_matches(')')
            .split(',')
            .filter_map(|p| p.trim().parse::<f32>().ok())
            .collect();
        if parts.len() < 3 || parts.get(3).map(|a| *a == 0.0).unwrap_or(false) {
            return None;
        }
        format!("{:02x}{:02x}{:02x}", parts[0] as u8, parts[1] as u8, parts[2] as u8)
    } else {
        s.to_string()
    };
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let up = hex.to_ascii_uppercase();
    if up == "000000" || up == "111827" {
        return None;
    }
    Some(up)
}

fn css_to_highlight(css: &str) -> Option<&'static str> {
    let hex = color_hex(css).unwrap_or_else(|| "000000".into());
    Some(match hex.as_str() {
        "FFFF00" => "yellow",
        "00FF00" => "green",
        "00FFFF" => "cyan",
        "FF00FF" => "magenta",
        "0000FF" => "blue",
        "FF0000" => "red",
        "000080" => "darkBlue",
        "008080" => "darkCyan",
        "008000" => "darkGreen",
        "800080" => "darkMagenta",
        "800000" => "darkRed",
        "808000" => "darkYellow",
        "808080" => "darkGray",
        "C0C0C0" => "lightGray",
        "FFFFFF" => "white",
        _ => return None,
    })
}

/// Parsed CSS border like `1px solid #000000` → (val, eighths of a point, colour).
fn css_border_to_w(css: &str) -> Option<(&'static str, u32, String)> {
    let lower = css.to_ascii_lowercase();
    if lower.trim() == "none" || lower.contains("hidden") || lower.trim().is_empty() {
        return None;
    }
    let val = if lower.contains("dotted") {
        "dotted"
    } else if lower.contains("dashed") {
        "dashed"
    } else if lower.contains("double") {
        "double"
    } else {
        "single"
    };
    let mut width_px = 1.0f32;
    for tok in lower.split_whitespace() {
        if let Some(n) = tok.strip_suffix("px").and_then(|n| n.parse::<f32>().ok()) {
            width_px = n;
        } else if let Some(n) = tok.strip_suffix("pt").and_then(|n| n.parse::<f32>().ok()) {
            width_px = n / 0.75;
        }
    }
    let sz = ((width_px * 0.75 * 8.0).round() as u32).clamp(2, 96);
    let color = lower
        .split_whitespace()
        .find_map(|t| if t.starts_with('#') || t.starts_with("rgb") { color_hex(t) } else { None })
        .unwrap_or_else(|| "000000".into());
    Some((val, sz, color))
}

// ---------------------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------------------

struct NewImage {
    rid: String,
    part_name: String, // e.g. "media/ingun_image1.png" (relative to word/)
    bytes: Vec<u8>,
    ext: &'static str,
}

struct MediaSink {
    images: Vec<NewImage>,
    by_url: HashMap<String, usize>,
    rid_prefix: &'static str,
    next_docpr: u32,
}

impl MediaSink {
    fn new(rid_prefix: &'static str, next_docpr: u32) -> Self {
        Self { images: Vec::new(), by_url: HashMap::new(), rid_prefix, next_docpr }
    }

    fn docpr_id(&mut self) -> u32 {
        self.next_docpr += 1;
        self.next_docpr
    }

    /// Stores a `data:` URL picture and returns (relationship id, pixel width, pixel height
    /// from the file).
    fn add(&mut self, data_url: &str) -> Option<(String, Option<(u32, u32)>)> {
        if let Some(&i) = self.by_url.get(data_url) {
            let img = &self.images[i];
            return Some((img.rid.clone(), image_size(&img.bytes)));
        }
        let (meta, data) = data_url.strip_prefix("data:")?.split_once(',')?;
        if !meta.ends_with(";base64") {
            return None;
        }
        let mime = meta.trim_end_matches(";base64");
        let ext = match mime {
            "image/png" => "png",
            "image/jpeg" | "image/jpg" => "jpeg",
            "image/gif" => "gif",
            "image/bmp" => "bmp",
            _ => return None, // webp and svg are not supported inside .docx by older Word
        };
        let bytes = B64.decode(data.trim()).ok()?;
        let n = self.images.len() + 1;
        let rid = format!("{}{}", self.rid_prefix, n);
        let size = image_size(&bytes);
        self.images.push(NewImage {
            rid: rid.clone(),
            part_name: format!("media/ingun_image{}.{}", n, ext),
            bytes,
            ext,
        });
        self.by_url.insert(data_url.to_string(), self.images.len() - 1);
        Some((rid, size))
    }
}

/// Pixel size read from PNG, GIF or JPEG headers.
fn image_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() > 24 && &b[..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
        let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
        return Some((w, h));
    }
    if b.len() > 10 && (&b[..6] == b"GIF87a" || &b[..6] == b"GIF89a") {
        return Some((u16::from_le_bytes([b[6], b[7]]) as u32, u16::from_le_bytes([b[8], b[9]]) as u32));
    }
    if b.len() > 4 && b[0] == 0xFF && b[1] == 0xD8 {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = b[i + 1];
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
                let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
                return Some((w, h));
            }
            i += 2 + len;
        }
    }
    None
}

fn drawing_xml(run: &KeanRun, media: &mut MediaSink) -> Option<String> {
    let url = run.image_data_url.as_deref()?;
    let (rid, natural) = media.add(url)?;
    let (nat_w, nat_h) = natural.map(|(w, h)| (w as f32, h as f32)).unwrap_or((120.0, 120.0));
    let w_px = run.image_width_px.unwrap_or(nat_w.min(600.0)).max(1.0);
    let h_px = run
        .image_height_px
        .unwrap_or(if nat_w > 0.0 { w_px * nat_h / nat_w } else { w_px })
        .max(1.0);
    let cx = (w_px * EMU_PER_PX).round() as i64;
    let cy = (h_px * EMU_PER_PX).round() as i64;
    let id = media.docpr_id();
    let graphic = format!(
        r#"<a:graphic xmlns:a="{a}"><a:graphicData uri="{pic}"><pic:pic xmlns:pic="{pic}"><pic:nvPicPr><pic:cNvPr id="{id}" name="Picture {id}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"#,
        a = NS_A,
        pic = NS_PIC,
        id = id,
        rid = rid,
        cx = cx,
        cy = cy
    );
    if run.image_floating {
        let x = (run.image_offset_x_px.unwrap_or(0.0) * EMU_PER_PX).round() as i64;
        let y = (run.image_offset_y_px.unwrap_or(0.0) * EMU_PER_PX).round() as i64;
        let rel_h = run.image_rel_h.as_deref().unwrap_or("column");
        Some(format!(
            r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="{rh}" behindDoc="{bd}" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="{relh}"><wp:posOffset>{x}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>{y}</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/>{wrap}<wp:docPr id="{id}" name="Picture {id}"/><wp:cNvGraphicFramePr/>{g}</wp:anchor></w:drawing></w:r>"#,
            wrap = match run.image_wrap.as_deref() {
                Some("square") => r#"<wp:wrapSquare wrapText="bothSides"/>"#,
                Some("topbottom") => "<wp:wrapTopAndBottom/>",
                _ => "<wp:wrapNone/>",
            },
            rh = 251658240u32 + id,
            bd = if run.image_behind_doc { 1 } else { 0 },
            relh = esc(rel_h),
            x = x,
            y = y,
            cx = cx,
            cy = cy,
            id = id,
            g = graphic
        ))
    } else {
        Some(format!(
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="{id}" name="Picture {id}"/><wp:cNvGraphicFramePr/>{g}</wp:inline></w:drawing></w:r>"#,
            cx = cx,
            cy = cy,
            id = id,
            g = graphic
        ))
    }
}

// ---------------------------------------------------------------------------------------
// Runs and paragraphs (shared by both paths)
// ---------------------------------------------------------------------------------------

/// `<w:rPr>` in schema order. `text` decides whether to add the complex-script hint.
fn rpr_xml(
    font: Option<&str>,
    size_pt: Option<f32>,
    bold: bool,
    italic: bool,
    underline: bool,
    underline_dotted: bool,
    strike: bool,
    color: Option<&str>,
    highlight: Option<&str>,
    letter_spacing_pt: Option<f32>,
    vert_align: Option<&str>,
    text: &str,
) -> String {
    let mut x = String::new();
    if let Some(f) = font.filter(|f| !f.trim().is_empty()) {
        let f = esc(f.trim());
        let hint = if has_thai(text) { r#" w:hint="cs""# } else { "" };
        x.push_str(&format!(
            r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"{hint}/>"#,
            f = f,
            hint = hint
        ));
    }
    if bold {
        x.push_str("<w:b/><w:bCs/>");
    }
    if italic {
        x.push_str("<w:i/><w:iCs/>");
    }
    if strike {
        x.push_str("<w:strike/>");
    }
    if let Some(c) = color.and_then(color_hex) {
        x.push_str(&format!(r#"<w:color w:val="{}"/>"#, c));
    }
    if let Some(ls) = letter_spacing_pt.filter(|v| v.abs() > 0.01) {
        x.push_str(&format!(r#"<w:spacing w:val="{}"/>"#, twips(ls)));
    }
    if let Some(sz) = size_pt.filter(|v| *v > 0.0) {
        let hp = (sz * 2.0).round() as i64;
        x.push_str(&format!(r#"<w:sz w:val="{hp}"/><w:szCs w:val="{hp}"/>"#, hp = hp));
    }
    if let Some(h) = highlight.and_then(css_to_highlight) {
        x.push_str(&format!(r#"<w:highlight w:val="{}"/>"#, h));
    }
    if underline_dotted {
        x.push_str(r#"<w:u w:val="dotted"/>"#);
    } else if underline {
        x.push_str(r#"<w:u w:val="single"/>"#);
    }
    if let Some(v) = vert_align.filter(|v| *v == "superscript" || *v == "subscript") {
        x.push_str(&format!(r#"<w:vertAlign w:val="{}"/>"#, v));
    }
    if x.is_empty() {
        String::new()
    } else {
        format!("<w:rPr>{}</w:rPr>", x)
    }
}

/// Text with line breaks and tabs turned into `<w:br/>` and `<w:tab/>`.
fn text_runs(text: &str, rpr: &str) -> String {
    let mut out = String::new();
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut String| {
        if !buf.is_empty() {
            out.push_str(&format!(r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#, rpr, esc(buf)));
            buf.clear();
        }
    };
    for c in text.chars() {
        match c {
            '\n' => {
                flush(&mut buf, &mut out);
                out.push_str(&format!("<w:r>{}<w:br/></w:r>", rpr));
            }
            '\t' => {
                flush(&mut buf, &mut out);
                out.push_str(&format!("<w:r>{}<w:tab/></w:r>", rpr));
            }
            '\r' => {}
            _ => buf.push(c),
        }
    }
    flush(&mut buf, &mut out);
    out
}

fn paragraph_runs_xml(p: &KeanParagraph, media: &mut MediaSink) -> String {
    let st = &p.style;
    if p.runs.is_empty() {
        let rpr = rpr_xml(
            Some(&st.font_family),
            Some(st.font_size),
            st.bold,
            st.italic,
            st.underline,
            false,
            false,
            Some(&st.color),
            None,
            None,
            None,
            &p.text,
        );
        return text_runs(&p.text, &rpr);
    }
    let mut out = String::new();
    for r in &p.runs {
        if r.image_data_url.is_some() {
            if let Some(x) = drawing_xml(r, media) {
                out.push_str(&x);
            }
            continue;
        }
        let font = r.font_family.as_deref().unwrap_or(&st.font_family);
        let size = r.font_size.unwrap_or(st.font_size);
        let color = r.color.as_deref();
        let rpr = rpr_xml(
            Some(font),
            Some(size),
            r.bold,
            r.italic,
            r.underline,
            r.underline_dotted,
            r.strike,
            color,
            r.highlight.as_deref(),
            r.letter_spacing_pt,
            r.vert_align.as_deref(),
            &r.text,
        );
        if r.is_tab {
            out.push_str(&format!("<w:r>{}<w:tab/></w:r>", rpr));
        } else if r.is_break {
            out.push_str(&format!("<w:r>{}<w:br/></w:r>", rpr));
        } else if !r.text.is_empty() {
            out.push_str(&text_runs(&r.text, &rpr));
        }
    }
    out
}

fn spacing_attrs(p: &KeanParagraph) -> String {
    let line = ((p.style.line_height / HTML_LINE_FACTOR) * 240.0).round().clamp(120.0, 1200.0) as i64;
    format!(
        r#"w:before="{}" w:after="{}" w:line="{}" w:lineRule="auto""#,
        twips(p.style.space_before.max(0.0)),
        twips(p.style.space_after.max(0.0)),
        line
    )
}

fn ind_attrs(p: &KeanParagraph) -> String {
    let mut a = format!(r#"w:left="{}" w:right="{}""#, twips(p.indent_left_pt), twips(p.indent_right_pt));
    if p.first_line_pt < 0.0 {
        a.push_str(&format!(r#" w:hanging="{}""#, twips(-p.first_line_pt)));
    } else {
        a.push_str(&format!(r#" w:firstLine="{}""#, twips(p.first_line_pt)));
    }
    a
}

fn tabs_xml(p: &KeanParagraph) -> String {
    if p.tab_stops.is_empty() {
        return String::new();
    }
    let mut x = String::from("<w:tabs>");
    for t in &p.tab_stops {
        let val = match t.align.as_str() {
            "center" | "right" | "decimal" | "bar" => t.align.as_str(),
            "end" => "right",
            _ => "left",
        };
        let leader = match t.leader.as_deref() {
            Some("dot") => r#" w:leader="dot""#,
            Some("hyphen") => r#" w:leader="hyphen""#,
            Some("underscore") => r#" w:leader="underscore""#,
            _ => "",
        };
        x.push_str(&format!(r#"<w:tab w:val="{}"{} w:pos="{}"/>"#, val, leader, twips(t.pos_pt)));
    }
    x.push_str("</w:tabs>");
    x
}

/// A complete paragraph written from the model (new paragraphs, new files).
fn new_paragraph_xml(p: &KeanParagraph, media: &mut MediaSink) -> String {
    let mut ppr = String::new();
    if p.style.heading_level == 1 || p.style.heading_level == 2 {
        ppr.push_str(&format!(r#"<w:pStyle w:val="Heading{}"/>"#, p.style.heading_level));
    }
    if p.page_break_before {
        ppr.push_str("<w:pageBreakBefore/>");
    }
    ppr.push_str(&tabs_xml(p));
    ppr.push_str(&format!("<w:spacing {}/>", spacing_attrs(p)));
    ppr.push_str(&format!("<w:ind {}/>", ind_attrs(p)));
    ppr.push_str(&format!(r#"<w:jc w:val="{}"/>"#, jc_value(p.style.align)));
    let mark_rpr = rpr_xml(
        Some(&p.style.font_family),
        Some(p.style.font_size),
        false,
        false,
        false,
        false,
        false,
        None,
        None,
        None,
        None,
        &p.text,
    );
    ppr.push_str(&mark_rpr);
    format!("<w:p><w:pPr>{}</w:pPr>{}</w:p>", ppr, paragraph_runs_xml(p, media))
}

// ---------------------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------------------

/// Grid columns in twips for a table that should span `content_tw`.
fn grid_twips(tbl: &KeanTable, ncols: usize, content_tw: i64) -> Vec<i64> {
    let total = tbl.width_pt.map(|w| twips(w)).unwrap_or(content_tw).max(600);
    if tbl.col_widths_pct.len() == ncols && ncols > 0 {
        let sum: f32 = tbl.col_widths_pct.iter().sum::<f32>().max(1.0);
        tbl.col_widths_pct.iter().map(|p| ((p / sum) * total as f32).round() as i64).collect()
    } else {
        vec![total / ncols.max(1) as i64; ncols.max(1)]
    }
}

/// Rows with continuation cells for row spans filled in (`vmerge_continue`), so each row
/// covers the whole grid. Rows from the reader already have them.
fn normalized_rows(tbl: &KeanTable) -> Vec<Vec<KeanTableCell>> {
    let rows: Vec<Vec<KeanTableCell>> = if !tbl.rich_rows.is_empty() {
        tbl.rich_rows.clone()
    } else {
        tbl.rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|t| KeanTableCell {
                        paragraphs: t.split('\n').map(|line| plain_paragraph(line)).collect(),
                        colspan: 1,
                        rowspan: 1,
                        vmerge_continue: false,
                        bg: None,
                        border_all: tbl.has_borders,
                        border_top: None,
                        border_right: None,
                        border_bottom: None,
                        border_left: None,
                        width_pct: None,
                        source_row: None,
                        source_col: None,
                        source_unchanged: false,
                    })
                    .collect()
            })
            .collect()
    };
    if rows.iter().flatten().any(|c| c.vmerge_continue) {
        return rows;
    }
    // Insert continuation cells below every cell with rowspan > 1.
    let mut pending: Vec<(usize, usize, usize, usize)> = Vec::new(); // (grid col, colspan, rows left, src row)
    let mut out = Vec::with_capacity(rows.len());
    for (ri, row) in rows.into_iter().enumerate() {
        let mut new_row: Vec<KeanTableCell> = Vec::new();
        let mut grid = 0usize;
        let mut cells = row.into_iter().peekable();
        loop {
            if let Some(pos) = pending.iter().position(|p| p.0 == grid && p.2 > 0 && p.3 < ri) {
                let span = pending[pos].1;
                pending[pos].2 -= 1;
                new_row.push(KeanTableCell {
                    paragraphs: vec![plain_paragraph("")],
                    colspan: span,
                    rowspan: 1,
                    vmerge_continue: true,
                    bg: None,
                    border_all: false,
                    border_top: None,
                    border_right: None,
                    border_bottom: None,
                    border_left: None,
                    width_pct: None,
                    source_row: None,
                    source_col: None,
                    source_unchanged: false,
                });
                grid += span;
                continue;
            }
            match cells.next() {
                Some(c) => {
                    let span = c.colspan.max(1);
                    if c.rowspan > 1 {
                        pending.push((grid, span, c.rowspan - 1, ri));
                    }
                    grid += span;
                    new_row.push(c);
                }
                None => break,
            }
        }
        pending.retain(|p| p.2 > 0);
        out.push(new_row);
    }
    out
}

fn plain_paragraph(text: &str) -> KeanParagraph {
    let mut p = KeanParagraph {
        id: String::new(),
        text: text.to_string(),
        style: Default::default(),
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
    };
    p.style.align = TextAlign::Left;
    p
}

fn tc_borders_xml(c: &KeanTableCell) -> String {
    let mut x = String::new();
    for (side, css) in [("top", &c.border_top), ("left", &c.border_left), ("bottom", &c.border_bottom), ("right", &c.border_right)] {
        match css.as_deref() {
            Some(v) => match css_border_to_w(v) {
                Some((val, sz, color)) => {
                    x.push_str(&format!(r#"<w:{} w:val="{}" w:sz="{}" w:space="0" w:color="{}"/>"#, side, val, sz, color))
                }
                None => x.push_str(&format!(r#"<w:{} w:val="nil"/>"#, side)),
            },
            None => {}
        }
    }
    if x.is_empty() {
        x
    } else {
        format!("<w:tcBorders>{}</w:tcBorders>", x)
    }
}

fn cell_xml(c: &KeanTableCell, width_tw: i64, media: &mut MediaSink) -> String {
    let mut tcpr = format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#, width_tw);
    if c.colspan > 1 {
        tcpr.push_str(&format!(r#"<w:gridSpan w:val="{}"/>"#, c.colspan));
    }
    if c.vmerge_continue {
        tcpr.push_str("<w:vMerge/>");
    } else if c.rowspan > 1 {
        tcpr.push_str(r#"<w:vMerge w:val="restart"/>"#);
    }
    tcpr.push_str(&tc_borders_xml(c));
    if let Some(fill) = c.bg.as_deref().and_then(color_hex) {
        tcpr.push_str(&format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, fill));
    }
    let mut body = String::new();
    if !c.vmerge_continue {
        for p in &c.paragraphs {
            body.push_str(&new_paragraph_xml(p, media));
        }
    }
    if body.is_empty() {
        body.push_str("<w:p/>");
    }
    format!("<w:tc><w:tcPr>{}</w:tcPr>{}</w:tc>", tcpr, body)
}

/// `tblpr_override`: original `<w:tblPr>…</w:tblPr>` to keep when rebuilding an edited
/// table whose shape changed.
fn new_table_xml(tbl: &KeanTable, content_tw: i64, tblpr_override: Option<&str>, media: &mut MediaSink) -> String {
    let rows = normalized_rows(tbl);
    let ncols = rows
        .iter()
        .map(|r| r.iter().map(|c| c.colspan.max(1)).sum::<usize>())
        .max()
        .unwrap_or(1)
        .max(1);
    let grid = grid_twips(tbl, ncols, content_tw);
    let total: i64 = grid.iter().sum();
    let mut x = String::from("<w:tbl>");
    match tblpr_override {
        Some(pr) => x.push_str(pr),
        None => {
            x.push_str(&format!(r#"<w:tblPr><w:tblW w:w="{}" w:type="dxa"/>"#, total));
            if tbl.indent_pt.abs() > 0.5 {
                x.push_str(&format!(r#"<w:tblInd w:w="{}" w:type="dxa"/>"#, twips(tbl.indent_pt)));
            }
            if tbl.has_borders {
                x.push_str("<w:tblBorders>");
                for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                    x.push_str(&format!(r#"<w:{} w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#, side));
                }
                x.push_str("</w:tblBorders>");
            }
            x.push_str(r#"<w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr>"#);
        }
    }
    x.push_str("<w:tblGrid>");
    for g in &grid {
        x.push_str(&format!(r#"<w:gridCol w:w="{}"/>"#, g));
    }
    x.push_str("</w:tblGrid>");
    for row in &rows {
        x.push_str("<w:tr>");
        let mut gi = 0usize;
        for c in row {
            let span = c.colspan.max(1);
            let w: i64 = grid[gi.min(grid.len() - 1)..(gi + span).min(grid.len())].iter().sum();
            x.push_str(&cell_xml(c, w.max(200), media));
            gi += span;
        }
        x.push_str("</w:tr>");
    }
    x.push_str("</w:tbl>");
    x
}

// ---------------------------------------------------------------------------------------
// New package
// ---------------------------------------------------------------------------------------

/// Blocks in page order. Callers that only fill `paragraphs`/`tables` (older code) get
/// paragraphs first, then tables, as before.
fn ordered_blocks(doc: &KeanDocument) -> Vec<KeanBlock> {
    if !doc.blocks.is_empty() {
        return doc.blocks.clone();
    }
    let mut v: Vec<KeanBlock> = doc.paragraphs.iter().cloned().map(KeanBlock::Paragraph).collect();
    v.extend(doc.tables.iter().cloned().map(KeanBlock::Table));
    v
}

fn content_width_twips(m: &KeanPageMargins) -> i64 {
    ((21.0 - m.left_cm - m.right_cm).max(5.0) * TWIPS_PER_CM).round() as i64
}

fn sect_pr_xml(m: &KeanPageMargins) -> String {
    format!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="709" w:footer="709" w:gutter="0"/><w:cols w:space="708"/><w:docGrid w:linePitch="360"/></w:sectPr>"#,
        (m.top_cm * TWIPS_PER_CM).round() as i64,
        (m.right_cm * TWIPS_PER_CM).round() as i64,
        (m.bottom_cm * TWIPS_PER_CM).round() as i64,
        (m.left_cm * TWIPS_PER_CM).round() as i64
    )
}

fn styles_xml(font: &str, size_pt: f32) -> String {
    let f = esc(font);
    let hp = (size_pt * 2.0).round() as i64;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{w}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/><w:sz w:val="{hp}"/><w:szCs w:val="{hp}"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="th-TH"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="60"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="40"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val="36"/><w:szCs w:val="36"/></w:rPr></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#,
        w = NS_W,
        f = f,
        hp = hp
    )
}

fn settings_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="{w}"><w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat><w:themeFontLang w:val="en-US" w:bidi="th-TH"/></w:settings>"#,
        w = NS_W
    )
}

fn font_table_xml(fonts: &[String]) -> String {
    let mut x = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:fonts xmlns:w="{}">"#, NS_W);
    for f in fonts {
        x.push_str(&format!(r#"<w:font w:name="{}"><w:charset w:val="DE"/><w:family w:val="swiss"/><w:pitch w:val="variable"/></w:font>"#, esc(f)));
    }
    x.push_str("</w:fonts>");
    x
}

fn collect_fonts(blocks: &[KeanBlock]) -> Vec<String> {
    let mut v: Vec<String> = vec![DEFAULT_FONT.to_string()];
    let mut add = |f: &str| {
        let f = f.trim().to_string();
        if !f.is_empty() && !v.contains(&f) {
            v.push(f);
        }
    };
    fn walk_p(p: &KeanParagraph, add: &mut dyn FnMut(&str)) {
        add(&p.style.font_family);
        for r in &p.runs {
            if let Some(f) = &r.font_family {
                add(f);
            }
        }
    }
    for b in blocks {
        match b {
            KeanBlock::Paragraph(p) => walk_p(p, &mut add),
            KeanBlock::Table(t) => {
                for c in t.rich_rows.iter().flatten() {
                    for p in &c.paragraphs {
                        walk_p(p, &mut add);
                    }
                }
            }
            _ => {}
        }
    }
    v
}

fn write_docx_new(doc: &KeanDocument) -> Result<Vec<u8>> {
    let blocks = ordered_blocks(doc);
    let content_tw = content_width_twips(&doc.margins);
    let mut media = MediaSink::new("rIdImg", 0);
    let mut body = String::new();
    for (bi, b) in blocks.iter().enumerate() {
        match b {
            KeanBlock::Paragraph(p) => body.push_str(&new_paragraph_xml(p, &mut media)),
            KeanBlock::Table(t) => {
                body.push_str(&new_table_xml(t, content_tw, None, &mut media));
                // Word needs a paragraph between two tables and after a table at the end.
                let next_real = blocks[bi + 1..].iter().find(|b| !matches!(b, KeanBlock::SoftPageBreak));
                if matches!(next_real, None | Some(KeanBlock::Table(_))) {
                    body.push_str("<w:p/>");
                }
            }
            KeanBlock::PageBreak => body.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#),
            KeanBlock::SoftPageBreak => {}
        }
    }
    if body.is_empty() {
        body.push_str("<w:p/>");
    }
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{w}" xmlns:r="{r}" xmlns:wp="{wp}"><w:body>{body}{sect}</w:body></w:document>"#,
        w = NS_W,
        r = NS_R,
        wp = NS_WP,
        body = body,
        sect = sect_pr_xml(&doc.margins)
    );

    let base_font = blocks
        .iter()
        .find_map(|b| match b {
            KeanBlock::Paragraph(p) if !p.style.font_family.trim().is_empty() => Some(p.style.font_family.clone()),
            _ => None,
        })
        .unwrap_or_else(|| DEFAULT_FONT.to_string());
    let base_size = blocks
        .iter()
        .find_map(|b| match b {
            KeanBlock::Paragraph(p) if p.style.font_size > 0.0 => Some(p.style.font_size),
            _ => None,
        })
        .unwrap_or(16.0);

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut ct = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#,
    );
    let mut exts: Vec<&str> = media.images.iter().map(|i| i.ext).collect();
    exts.sort();
    exts.dedup();
    // media is filled while the body is built, which already happened above.
    for e in exts {
        ct.push_str(&format!(r#"<Default Extension="{}" ContentType="{}"/>"#, e, mime_for_ext(e)));
    }
    ct.push_str(r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/><Override PartName="/word/fontTable.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/></Types>"#);
    zip.start_file("[Content_Types].xml", opts)?;
    zip.write_all(ct.as_bytes())?;

    zip.start_file("_rels/.rels", opts)?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#)?;

    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    zip.start_file("docProps/core.xml", opts)?;
    zip.write_all(format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dcterms:created xsi:type="dcterms:W3CDTF">{}</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">{}</dcterms:modified></cp:coreProperties>"#,
        esc(&doc.title), esc(&doc.author), now, now
    ).as_bytes())?;
    zip.start_file("docProps/app.xml", opts)?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>IngUn Kean</Application></Properties>"#)?;

    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rIdSettings" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/><Relationship Id="rIdFonts" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable" Target="fontTable.xml"/>"#);
    for img in &media.images {
        rels.push_str(&format!(r#"<Relationship Id="{}" Type="{}" Target="{}"/>"#, img.rid, REL_IMAGE, img.part_name));
    }
    rels.push_str("</Relationships>");
    zip.start_file("word/_rels/document.xml.rels", opts)?;
    zip.write_all(rels.as_bytes())?;

    zip.start_file("word/document.xml", opts)?;
    zip.write_all(document.as_bytes())?;
    zip.start_file("word/styles.xml", opts)?;
    zip.write_all(styles_xml(&base_font, base_size).as_bytes())?;
    zip.start_file("word/settings.xml", opts)?;
    zip.write_all(settings_xml().as_bytes())?;
    zip.start_file("word/fontTable.xml", opts)?;
    zip.write_all(font_table_xml(&collect_fonts(&blocks)).as_bytes())?;
    for img in &media.images {
        zip.start_file(format!("word/{}", img.part_name), SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored))?;
        zip.write_all(&img.bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn mime_for_ext(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpeg" | "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}

// ---------------------------------------------------------------------------------------
// Keeping the original package
// ---------------------------------------------------------------------------------------

/// An element found while scanning XML, with its byte range in the scanned string.
#[derive(Debug, Clone)]
pub(crate) struct XmlChild {
    pub name: String,
    pub start: usize,
    pub end: usize,
}

fn local(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw);
    match s.rfind(':') {
        Some(i) => s[i + 1..].to_string(),
        None => s.to_string(),
    }
}

/// Elements we look through to find the paragraphs and tables they hold, the same way the
/// reader does (content controls, custom XML, Office compatibility wrappers).
const TRANSPARENT: [&str; 5] = ["sdt", "sdtContent", "customXml", "AlternateContent", "Choice"];

/// Lists the elements inside `xml[range]`. Transparent wrappers are looked through and
/// `mc:Fallback` is skipped. With `transparent == false` only direct children are listed.
pub(crate) fn scan_children(xml: &str, start: usize, end: usize, transparent: bool) -> Result<Vec<XmlChild>> {
    let frag = &xml[start..end];
    let mut reader = Reader::from_str(frag);
    reader.config_mut().trim_text(false);
    let mut out = Vec::new();
    let mut wrappers: Vec<String> = Vec::new();
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = local(e.name().as_ref());
                if transparent && TRANSPARENT.contains(&name.as_str()) {
                    wrappers.push(name);
                    continue;
                }
                if name == "Fallback" || (transparent && name == "sdtPr") || (transparent && name == "sdtEndPr") {
                    reader.read_to_end(e.name())?;
                    continue;
                }
                let qn = e.name().as_ref().to_vec();
                reader.read_to_end(quick_xml::name::QName(&qn))?;
                let after = reader.buffer_position() as usize;
                out.push(XmlChild { name, start: start + before, end: start + after });
            }
            Ok(Event::Empty(e)) => {
                let name = local(e.name().as_ref());
                let after = reader.buffer_position() as usize;
                out.push(XmlChild { name, start: start + before, end: start + after });
            }
            Ok(Event::End(_)) => {
                wrappers.pop();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => bail!("XML error at {}: {}", start + before, e),
        }
    }
    Ok(out)
}

/// Byte range of the content between `<tag …>` and `</tag>` for the first element with
/// local name `tag` inside `xml[start..end]`.
fn inner_range(xml: &str, start: usize, end: usize, tag: &str) -> Option<(usize, usize)> {
    let frag = &xml[start..end];
    let mut reader = Reader::from_str(frag);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if local(e.name().as_ref()) == tag => {
                let inner_start = reader.buffer_position() as usize;
                let qn = e.name().as_ref().to_vec();
                let span = reader.read_to_end(quick_xml::name::QName(&qn)).ok()?;
                let inner_end = span.end as usize;
                return Some((start + inner_start, start + inner_end));
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

/// Top-level paragraphs and tables of `<w:body>`, in the same order the reader numbers
/// them (`KeanParagraph::source_index`).
pub(crate) fn top_level_body_elements(doc_xml: &str) -> Result<(usize, usize, Vec<XmlChild>)> {
    let (bs, be) = inner_range(doc_xml, 0, doc_xml.len(), "body").ok_or_else(|| anyhow!("ไม่พบ <w:body>"))?;
    let kids = scan_children(doc_xml, bs, be, true)?;
    Ok((bs, be, kids.into_iter().filter(|k| k.name == "p" || k.name == "tbl").collect()))
}

/// Paragraph property children in the order the schema (CT_PPr) requires.
const PPR_ORDER: [&str; 36] = [
    "pStyle", "keepNext", "keepLines", "pageBreakBefore", "framePr", "widowControl", "numPr",
    "suppressLineNumbers", "pBdr", "shd", "tabs", "suppressAutoHyphens", "kinsoku", "wordWrap",
    "overflowPunct", "topLinePunct", "autoSpaceDE", "autoSpaceDN", "bidi", "adjustRightInd",
    "snapToGrid", "spacing", "ind", "contextualSpacing", "mirrorIndents", "suppressOverlap", "jc",
    "textDirection", "textAlignment", "textboxTightWrap", "outlineLvl", "divId", "cnfStyle", "rPr",
    "sectPr", "pPrChange",
];

fn order_of(name: &str) -> usize {
    PPR_ORDER.iter().position(|n| *n == name).unwrap_or(PPR_ORDER.len())
}

/// A `<w:pPr>` split into its children so single properties can be replaced.
struct PPr {
    children: Vec<(String, String)>,
}

impl PPr {
    fn parse(xml: &str) -> Self {
        let mut children = Vec::new();
        if let Some((s, e)) = inner_range(xml, 0, xml.len(), "pPr") {
            if let Ok(kids) = scan_children(xml, s, e, false) {
                for k in kids {
                    children.push((k.name.clone(), xml[k.start..k.end].to_string()));
                }
            }
        }
        Self { children }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.children.iter().find(|c| c.0 == name).map(|c| c.1.as_str())
    }

    fn set(&mut self, name: &str, xml: String) {
        if let Some(c) = self.children.iter_mut().find(|c| c.0 == name) {
            c.1 = xml;
            return;
        }
        let ord = order_of(name);
        let pos = self.children.iter().position(|c| order_of(&c.0) > ord).unwrap_or(self.children.len());
        self.children.insert(pos, (name.to_string(), xml));
    }

    fn remove(&mut self, name: &str) {
        self.children.retain(|c| c.0 != name);
    }

    fn to_xml(&self) -> String {
        if self.children.is_empty() {
            return String::new();
        }
        let mut s = String::from("<w:pPr>");
        for c in &self.children {
            s.push_str(&c.1);
        }
        s.push_str("</w:pPr>");
        s
    }
}

/// Replaces or adds attributes on a single empty element such as `<w:spacing …/>`.
fn with_attrs(existing: Option<&str>, tag: &str, attrs: &[(&str, String)]) -> String {
    let mut pairs: Vec<(String, String)> = Vec::new();
    if let Some(x) = existing {
        let mut reader = Reader::from_str(x);
        if let Ok(Event::Empty(e)) | Ok(Event::Start(e)) = reader.read_event() {
            for a in e.attributes().flatten() {
                let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
                let v = a.unescape_value().map(|v| v.to_string()).unwrap_or_default();
                pairs.push((k, v));
            }
        }
    }
    for (k, v) in attrs {
        let key = format!("w:{}", k);
        // A first-line indent and a hanging indent cannot both be set.
        if *k == "firstLine" {
            pairs.retain(|p| p.0 != "w:hanging");
        }
        if *k == "hanging" {
            pairs.retain(|p| p.0 != "w:firstLine");
        }
        if *k == "left" {
            pairs.retain(|p| p.0 != "w:start");
        }
        if *k == "right" {
            pairs.retain(|p| p.0 != "w:end");
        }
        match pairs.iter_mut().find(|p| p.0 == key) {
            Some(p) => p.1 = v.clone(),
            None => pairs.push((key, v.clone())),
        }
    }
    let mut s = format!("<w:{}", tag);
    for (k, v) in pairs {
        s.push_str(&format!(r#" {}="{}""#, k, esc(&v)));
    }
    s.push_str("/>");
    s
}

fn approx(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

/// Paragraph properties of the original paragraph with only what the user changed
/// patched in.
fn patched_ppr(orig_xml: &str, orig: Option<&KeanParagraph>, edited: &KeanParagraph) -> String {
    let mut ppr = PPr::parse(orig_xml);
    let Some(o) = orig else {
        return ppr.to_xml();
    };
    if o.style.align != edited.style.align {
        ppr.set("jc", format!(r#"<w:jc w:val="{}"/>"#, jc_value(edited.style.align)));
    }
    let mut ind: Vec<(&str, String)> = Vec::new();
    if !approx(o.indent_left_pt, edited.indent_left_pt, 0.5) {
        ind.push(("left", twips(edited.indent_left_pt).to_string()));
    }
    if !approx(o.indent_right_pt, edited.indent_right_pt, 0.5) {
        ind.push(("right", twips(edited.indent_right_pt).to_string()));
    }
    if !approx(o.first_line_pt, edited.first_line_pt, 0.5) {
        if edited.first_line_pt < 0.0 {
            ind.push(("hanging", twips(-edited.first_line_pt).to_string()));
        } else {
            ind.push(("firstLine", twips(edited.first_line_pt).to_string()));
        }
    }
    if !ind.is_empty() {
        let x = with_attrs(ppr.get("ind"), "ind", &ind);
        ppr.set("ind", x);
    }
    let mut sp: Vec<(&str, String)> = Vec::new();
    if !approx(o.style.space_before, edited.style.space_before, 0.5) {
        sp.push(("before", twips(edited.style.space_before.max(0.0)).to_string()));
    }
    if !approx(o.style.space_after, edited.style.space_after, 0.5) {
        sp.push(("after", twips(edited.style.space_after.max(0.0)).to_string()));
    }
    if !approx(o.style.line_height, edited.style.line_height, 0.03) {
        let line = ((edited.style.line_height / HTML_LINE_FACTOR) * 240.0).round().clamp(120.0, 1200.0) as i64;
        sp.push(("line", line.to_string()));
        sp.push(("lineRule", "auto".to_string()));
    }
    if !sp.is_empty() {
        let x = with_attrs(ppr.get("spacing"), "spacing", &sp);
        ppr.set("spacing", x);
    }
    if edited.page_break_before && !o.page_break_before {
        ppr.set("pageBreakBefore", "<w:pageBreakBefore/>".to_string());
    } else if !edited.page_break_before && o.page_break_before && ppr.get("pageBreakBefore").is_some() {
        ppr.remove("pageBreakBefore");
    }
    ppr.to_xml()
}

/// Pieces of an original paragraph that the editor does not model but must survive an
/// edit: floating pictures, shapes and text boxes anchored to it, and bookmarks.
/// Returns (pieces to put first, a page break `<w:r>` and whether it came after the text).
fn kept_original_pieces(p_xml: &str) -> (String, Option<(String, bool)>) {
    let mut keep = String::new();
    let mut page_break: Option<(String, bool)> = None;
    let Some((s, e)) = inner_range(p_xml, 0, p_xml.len(), "p") else {
        return (keep, None);
    };
    let Ok(kids) = scan_children(p_xml, s, e, false) else {
        return (keep, None);
    };
    let mut seen_text = false;
    for k in kids {
        let x = &p_xml[k.start..k.end];
        match k.name.as_str() {
            "bookmarkStart" | "bookmarkEnd" => keep.push_str(x),
            "r" | "AlternateContent" => {
                let floating = x.contains("anchor") || x.contains("<w:pict") || x.contains("<w:object") || x.contains("txbxContent");
                if floating {
                    keep.push_str(x);
                } else if x.contains(r#"w:type="page""#) && x.contains("<w:br") {
                    page_break = Some((r#"<w:r><w:br w:type="page"/></w:r>"#.to_string(), seen_text));
                } else if x.contains("<w:t") {
                    seen_text = true;
                }
            }
            _ => {}
        }
    }
    (keep, page_break)
}

fn regenerated_paragraph(orig_xml: &str, orig: Option<&KeanParagraph>, edited: &KeanParagraph, media: &mut MediaSink) -> String {
    // Pictures the user moved, resized or rewrapped are patched in their own XML first.
    let patched = docx_picture::patch_pictures(orig_xml, &edited.image_edits);
    let orig_xml = patched.as_str();
    let ppr = patched_ppr(orig_xml, orig, edited);
    let (kept, page_break) = kept_original_pieces(orig_xml);
    let runs = paragraph_runs_xml(edited, media);
    let mut body = kept;
    match page_break {
        Some((br, false)) => {
            body.push_str(&br);
            body.push_str(&runs);
        }
        Some((br, true)) => {
            body.push_str(&runs);
            body.push_str(&br);
        }
        None => body.push_str(&runs),
    }
    format!("<w:p>{}{}</w:p>", ppr, body)
}

/// Cells of an original table as (row, col) → byte range, plus the original row count and
/// per-row cell counts.
fn table_cells(xml: &str, tbl: &XmlChild) -> Option<Vec<Vec<XmlChild>>> {
    let (s, e) = inner_range(xml, tbl.start, tbl.end, "tbl")?;
    let rows = scan_children(xml, s, e, true).ok()?;
    let mut out = Vec::new();
    for r in rows.into_iter().filter(|r| r.name == "tr") {
        let (rs, re) = inner_range(xml, r.start, r.end, "tr")?;
        let cells: Vec<XmlChild> = scan_children(xml, rs, re, true).ok()?.into_iter().filter(|c| c.name == "tc").collect();
        out.push(cells);
    }
    Some(out)
}

/// Rewrites only the edited cells of an original table. Returns None if the table's shape
/// changed (rows or cells added or removed), so the caller rebuilds it.
fn patched_table(xml: &str, tbl: &XmlChild, orig: Option<&KeanTable>, edited: &KeanTable, media: &mut MediaSink) -> Option<String> {
    let cells = table_cells(xml, tbl)?;
    let orig = orig?;
    if edited.rich_rows.len() != cells.len() {
        return None;
    }
    // Every visible original cell must still be there, each exactly once.
    let mut seen = std::collections::HashSet::new();
    for row in &edited.rich_rows {
        for c in row {
            let (Some(r), Some(col)) = (c.source_row, c.source_col) else { return None };
            if r >= cells.len() || col >= cells[r].len() || !seen.insert((r, col)) {
                return None;
            }
        }
    }
    let expected: usize = orig
        .rich_rows
        .iter()
        .map(|row| row.iter().filter(|c| !c.vmerge_continue).count())
        .sum();
    if seen.len() != expected {
        return None;
    }
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    for row in &edited.rich_rows {
        for c in row {
            if c.source_unchanged {
                continue;
            }
            let (r, col) = (c.source_row?, c.source_col?);
            let cell = &cells[r][col];
            let orig_cell = orig.rich_rows.get(r).and_then(|row| row.get(col));
            let (cs, ce) = inner_range(xml, cell.start, cell.end, "tc")?;
            let kids = scan_children(xml, cs, ce, true).ok()?;
            let tcpr = kids.iter().find(|k| k.name == "tcPr").map(|k| &xml[k.start..k.end]).unwrap_or("");
            let orig_ps: Vec<&XmlChild> = kids.iter().filter(|k| k.name == "p").collect();
            let nested: String = kids.iter().filter(|k| k.name == "tbl").map(|k| &xml[k.start..k.end]).collect();
            let mut inner = String::from(tcpr);
            for (i, p) in c.paragraphs.iter().enumerate() {
                match orig_ps.get(i) {
                    Some(op) => {
                        let op_xml = &xml[op.start..op.end];
                        let op_model = orig_cell.and_then(|oc| oc.paragraphs.get(i));
                        inner.push_str(&regenerated_paragraph(op_xml, op_model, p, media));
                    }
                    None => inner.push_str(&new_paragraph_xml(p, media)),
                }
            }
            inner.push_str(&nested);
            if c.paragraphs.is_empty() || !nested.is_empty() {
                inner.push_str("<w:p/>");
            }
            replacements.push((cell.start, cell.end, format!("<w:tc>{}</w:tc>", inner)));
        }
    }
    replacements.sort_by_key(|r| r.0);
    let mut out = String::new();
    let mut pos = tbl.start;
    for (s, e, x) in replacements {
        out.push_str(&xml[pos..s]);
        out.push_str(&x);
        pos = e;
    }
    out.push_str(&xml[pos..tbl.end]);
    Some(out)
}

/// Adds namespace declarations the rewritten paragraphs use to the root element.
fn ensure_root_namespaces(doc_xml: &str) -> Result<String> {
    ensure_root_namespaces_with(doc_xml, &[])
}

/// Like `ensure_root_namespaces`, also declaring `extra` prefixes.
fn ensure_root_namespaces_with(doc_xml: &str, extra: &[(&str, &str)]) -> Result<String> {
    let root_start = doc_xml.find("<w:document").ok_or_else(|| anyhow!("ไม่พบ <w:document>"))?;
    let root_end = root_start + doc_xml[root_start..].find('>').ok_or_else(|| anyhow!("root"))?;
    let root = &doc_xml[root_start..root_end];
    if !root.contains(&format!(r#"xmlns:w="{}""#, NS_W)) {
        bail!("main namespace is not bound to the w prefix");
    }
    let mut add = String::new();
    for &(p, ns) in [("r", NS_R), ("wp", NS_WP)].iter().chain(extra.iter()) {
        let decl = format!("xmlns:{}=", p);
        if !root.contains(&decl) {
            add.push_str(&format!(r#" xmlns:{}="{}""#, p, ns));
        } else if !root.contains(&format!(r#"xmlns:{}="{}""#, p, ns)) {
            bail!("prefix {} is bound to another namespace", p);
        }
    }
    let insert_at = if doc_xml[..root_end].ends_with('/') { root_end - 1 } else { root_end };
    Ok(format!("{}{}{}", &doc_xml[..insert_at], add, &doc_xml[insert_at..]))
}

fn max_docpr_id(xml: &str) -> u32 {
    let mut max = 0u32;
    let mut rest = xml;
    while let Some(i) = rest.find("docPr id=\"") {
        let after = &rest[i + 10..];
        let num: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = num.parse::<u32>() {
            max = max.max(n);
        }
        rest = after;
    }
    max
}

pub(crate) fn write_docx_keeping_original(doc: &KeanDocument, original: &[u8]) -> Result<Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(original)).context("ไฟล์ต้นฉบับไม่ใช่ .docx")?;
    let mut doc_xml = String::new();
    archive.by_name("word/document.xml")?.read_to_string(&mut doc_xml)?;
    // Fails early if the file binds the usual prefixes to other namespaces.
    ensure_root_namespaces(&doc_xml)?;

    // The original as the reader sees it, to tell what the user changed.
    let orig_doc = read_docx(original)?;
    let mut orig_paras: HashMap<usize, &KeanParagraph> = HashMap::new();
    let mut orig_tables: HashMap<usize, &KeanTable> = HashMap::new();
    for b in &orig_doc.blocks {
        match b {
            KeanBlock::Paragraph(p) => {
                if let Some(i) = p.source_index {
                    orig_paras.insert(i, p);
                }
            }
            KeanBlock::Table(t) => {
                if let Some(i) = t.source_index {
                    orig_tables.insert(i, t);
                }
            }
            _ => {}
        }
    }

    let (body_start, body_end, elems) = top_level_body_elements(&doc_xml)?;
    if elems.len() != orig_paras.len() + orig_tables.len() {
        bail!("paragraph count mismatch: {} elements, {} parsed", elems.len(), orig_paras.len() + orig_tables.len());
    }
    let content_tw = content_width_twips(&orig_doc.margins);
    let mut media = MediaSink::new("rIdIngunImg", max_docpr_id(&doc_xml) + 100);

    let blocks = ordered_blocks(doc);
    let mut out = String::with_capacity(doc_xml.len() + 1024);
    out.push_str(&doc_xml[..body_start]);
    // `gap_start` is where the text before the next original element begins.
    let mut gap_start = body_start;
    let mut next_orig = 0usize; // first original element not yet passed
    let mut used = vec![false; elems.len()];
    let mut new_box_id = 0u32;

    // Emits the text between elements up to element `i` (wrappers, bookmarks), dropping
    // any original elements before `i` that the user deleted.
    let advance_to = |out: &mut String, gap_start: &mut usize, next_orig: &mut usize, i: usize| {
        while *next_orig < i {
            let el = &elems[*next_orig];
            out.push_str(&doc_xml[*gap_start..el.start]);
            *gap_start = el.end;
            *next_orig += 1;
        }
        out.push_str(&doc_xml[*gap_start..elems[i].start]);
        *gap_start = elems[i].end;
        *next_orig = i + 1;
    };

    for (bi, b) in blocks.iter().enumerate() {
        match b {
            KeanBlock::Paragraph(p) => {
                let src = p.source_index.filter(|&i| i < elems.len() && elems[i].name == "p");
                match src {
                    Some(i) if i >= next_orig && !used[i] => {
                        advance_to(&mut out, &mut gap_start, &mut next_orig, i);
                        used[i] = true;
                        let el = &elems[i];
                        let orig_xml = &doc_xml[el.start..el.end];
                        let px = if p.source_unchanged {
                            orig_xml.to_string()
                        } else {
                            regenerated_paragraph(orig_xml, orig_paras.get(&i).copied(), p, &mut media)
                        };
                        out.push_str(&textbox::apply_box_edits(px, orig_paras.get(&i).copied(), p, &mut media, &mut new_box_id));
                    }
                    Some(i) => {
                        // A copy of an original paragraph (for example after pressing Enter
                        // at its start): reuse its XML if untouched, otherwise its style.
                        let el = &elems[i];
                        let orig_xml = &doc_xml[el.start..el.end];
                        let px = if p.source_unchanged {
                            orig_xml.to_string()
                        } else {
                            regenerated_paragraph(orig_xml, orig_paras.get(&i).copied(), p, &mut media)
                        };
                        out.push_str(&textbox::apply_box_edits(px, orig_paras.get(&i).copied(), p, &mut media, &mut new_box_id));
                    }
                    None => {
                        let px = new_paragraph_xml(p, &mut media);
                        out.push_str(&textbox::apply_box_edits(px, None, p, &mut media, &mut new_box_id));
                    }
                }
            }
            KeanBlock::Table(t) => {
                let src = t.source_index.filter(|&i| i < elems.len() && elems[i].name == "tbl");
                match src {
                    Some(i) if i >= next_orig && !used[i] => {
                        advance_to(&mut out, &mut gap_start, &mut next_orig, i);
                        used[i] = true;
                        let el = elems[i].clone();
                        if t.source_unchanged {
                            out.push_str(&doc_xml[el.start..el.end]);
                        } else if let Some(x) = patched_table(&doc_xml, &el, orig_tables.get(&i).copied(), t, &mut media) {
                            out.push_str(&x);
                        } else {
                            let tblpr = inner_range(&doc_xml, el.start, el.end, "tbl")
                                .and_then(|(s, e)| scan_children(&doc_xml, s, e, false).ok())
                                .and_then(|kids| kids.into_iter().find(|k| k.name == "tblPr"))
                                .map(|k| doc_xml[k.start..k.end].to_string());
                            out.push_str(&new_table_xml(t, content_tw, tblpr.as_deref(), &mut media));
                        }
                    }
                    _ => out.push_str(&new_table_xml(t, content_tw, None, &mut media)),
                }
                // Two tables in a row need a paragraph between them.
                if matches!(blocks.get(bi + 1), Some(KeanBlock::Table(_))) {
                    out.push_str("<w:p/>");
                }
            }
            KeanBlock::PageBreak => {
                // Breaks that belong to original paragraphs are already in their XML.
                let next_is_original = blocks[bi + 1..]
                    .iter()
                    .find(|b| !matches!(b, KeanBlock::PageBreak | KeanBlock::SoftPageBreak))
                    .map(|b| match b {
                        KeanBlock::Paragraph(p) => p.source_index.is_some(),
                        KeanBlock::Table(t) => t.source_index.is_some(),
                        _ => false,
                    })
                    .unwrap_or(false);
                if !next_is_original {
                    out.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
                }
            }
            KeanBlock::SoftPageBreak => {}
        }
    }
    // Drop the remaining (deleted) originals but keep the text between them, including the
    // final section properties of the body.
    while next_orig < elems.len() {
        out.push_str(&doc_xml[gap_start..elems[next_orig].start]);
        gap_start = elems[next_orig].end;
        next_orig += 1;
    }
    let tail = &doc_xml[gap_start..body_end];
    // The body must not end with a table: Word wants a paragraph before the last sectPr.
    if out.trim_end().ends_with("</w:tbl>") && !tail.contains("<w:p") {
        out.push_str("<w:p/>");
    }
    out.push_str(tail);
    out.push_str(&doc_xml[body_end..]);

    // New pictures use the r: and wp: prefixes; declare them if the original did not.
    if !media.images.is_empty() || textbox::uses_new_vml(&out) {
        let extra: &[(&str, &str)] = if textbox::uses_new_vml(&out) { &[("v", NS_V), ("o", NS_O)] } else { &[] };
        out = ensure_root_namespaces_with(&out, extra)?;
    }

    // Sanity check: the result must still be well-formed XML.
    {
        let mut r = Reader::from_str(&out);
        loop {
            match r.read_event() {
                Ok(Event::Eof) => break,
                Err(e) => bail!("rewritten document.xml is not well-formed: {}", e),
                _ => {}
            }
        }
    }

    // Rebuild the package: every entry copied as is, except the parts we changed.
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let deflate = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let names: Vec<String> = archive.file_names().map(|s| s.to_string()).collect();
    let mut wrote_rels = false;
    for i in 0..archive.len() {
        let name = archive.by_index_raw(i)?.name().to_string();
        match name.as_str() {
            "word/document.xml" => {
                zip.start_file(name.as_str(), deflate)?;
                zip.write_all(out.as_bytes())?;
            }
            "word/_rels/document.xml.rels" if !media.images.is_empty() => {
                let mut rels = String::new();
                archive.by_index(i)?.read_to_string(&mut rels)?;
                let mut add = String::new();
                for img in &media.images {
                    add.push_str(&format!(r#"<Relationship Id="{}" Type="{}" Target="{}"/>"#, img.rid, REL_IMAGE, img.part_name));
                }
                let at = rels.rfind("</Relationships>").ok_or_else(|| anyhow!("rels"))?;
                rels.insert_str(at, &add);
                zip.start_file(name.as_str(), deflate)?;
                zip.write_all(rels.as_bytes())?;
                wrote_rels = true;
            }
            "[Content_Types].xml" if !media.images.is_empty() => {
                let mut ct = String::new();
                archive.by_index(i)?.read_to_string(&mut ct)?;
                let mut add = String::new();
                let mut exts: Vec<&str> = media.images.iter().map(|i| i.ext).collect();
                exts.sort();
                exts.dedup();
                for e in exts {
                    let probe = format!(r#"Extension="{}""#, e);
                    if !ct.to_ascii_lowercase().contains(&probe) {
                        add.push_str(&format!(r#"<Default Extension="{}" ContentType="{}"/>"#, e, mime_for_ext(e)));
                    }
                }
                let at = ct.find("<Default").or_else(|| ct.rfind("</Types>")).ok_or_else(|| anyhow!("content types"))?;
                ct.insert_str(at, &add);
                zip.start_file(name.as_str(), deflate)?;
                zip.write_all(ct.as_bytes())?;
            }
            _ => {
                let f = archive.by_index_raw(i)?;
                zip.raw_copy_file(f)?;
            }
        }
    }
    if !media.images.is_empty() && !wrote_rels {
        let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
        for img in &media.images {
            rels.push_str(&format!(r#"<Relationship Id="{}" Type="{}" Target="{}"/>"#, img.rid, REL_IMAGE, img.part_name));
        }
        rels.push_str("</Relationships>");
        zip.start_file("word/_rels/document.xml.rels", deflate)?;
        zip.write_all(rels.as_bytes())?;
    }
    for img in &media.images {
        let path = format!("word/{}", img.part_name);
        if names.contains(&path) {
            continue;
        }
        zip.start_file(path, SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored))?;
        zip.write_all(&img.bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docx::read_docx;
    use crate::models::*;

    const THAI_1: &str = "ด้วยสำนักงานได้รับแจ้งว่าการเบิกจ่ายเงินค่าตอบแทนประจำปีงบประมาณจะต้องดำเนินการให้แล้วเสร็จภายในเดือนธันวาคม";
    const THAI_2: &str = "จึงเรียนมาเพื่อโปรดทราบและพิจารณา";

    fn para(text: &str, align: TextAlign) -> KeanParagraph {
        let mut p = plain_paragraph(text);
        p.style.align = align;
        p
    }

    fn part(bytes: &[u8], name: &str) -> String {
        let mut z = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut s = String::new();
        z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    /// 1×1 red PNG.
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/q842iQAAAABJRU5ErkJggg==";

    fn sample_doc() -> KeanDocument {
        let mut p1 = para(THAI_1, TextAlign::ThaiDistribute);
        p1.first_line_pt = 70.9;
        p1.runs = vec![
            KeanRun { text: "ด้วย".into(), bold: true, ..run() },
            KeanRun { text: THAI_1.trim_start_matches("ด้วย").into(), ..run() },
            KeanRun { is_tab: true, ..run() },
            KeanRun { text: "IngUn Kean".into(), italic: true, color: Some("#c00000".into()), ..run() },
        ];
        let mut img = para("", TextAlign::Center);
        img.runs = vec![KeanRun {
            image_data_url: Some(format!("data:image/png;base64,{}", PNG)),
            image_width_px: Some(40.0),
            ..run()
        }];
        let cell = |t: &str| KeanTableCell {
            paragraphs: vec![para(t, TextAlign::Left)],
            colspan: 1,
            rowspan: 1,
            vmerge_continue: false,
            bg: None,
            border_all: true,
            border_top: Some("1px solid #000000".into()),
            border_right: None,
            border_bottom: None,
            border_left: None,
            width_pct: None,
            source_row: None,
            source_col: None,
            source_unchanged: false,
        };
        let mut merged = cell("รายการ");
        merged.rowspan = 2;
        let table = KeanTable {
            id: "t1".into(),
            rows: vec![],
            rich_rows: vec![vec![merged, cell("จำนวนเงิน")], vec![cell("๓,๖๐๐ บาท")]],
            col_widths_pct: vec![60.0, 40.0],
            width_pt: None,
            indent_pt: 0.0,
            has_borders: true,
            source_index: None,
            source_unchanged: false,
        };
        KeanDocument {
            blocks: vec![
                KeanBlock::Paragraph(img),
                KeanBlock::Paragraph(p1),
                KeanBlock::Table(table),
                KeanBlock::Paragraph(para("", TextAlign::Left)),
                KeanBlock::Paragraph(para(THAI_2, TextAlign::Distribute)),
            ],
            paragraphs: vec![],
            tables: vec![],
            ..KeanDocument::default()
        }
    }

    fn run() -> KeanRun {
        crate::docx::empty_run_for_tests()
    }

    #[test]
    fn new_file_keeps_order_runs_alignment_tables_and_pictures() {
        let bytes = write_docx(&sample_doc()).unwrap();
        let xml = part(&bytes, "word/document.xml");
        assert!(xml.contains(r#"<w:jc w:val="thaiDistribute"/>"#));
        assert!(xml.contains(r#"<w:jc w:val="distribute"/>"#));
        assert!(xml.contains("<w:b/><w:bCs/>"));
        assert!(xml.contains(r#"w:hint="cs""#));
        assert!(xml.contains(r#"<w:color w:val="C00000"/>"#));
        assert!(xml.contains("<w:tab/>"));
        assert!(xml.contains(r#"<w:vMerge w:val="restart"/>"#) && xml.contains("<w:vMerge/>"));
        assert!(xml.find("<w:drawing>").unwrap() < xml.find(THAI_2).unwrap());
        assert!(xml.find("<w:tbl>").unwrap() < xml.find(THAI_2).unwrap(), "table must stay before the last paragraph");
        let styles = part(&bytes, "word/styles.xml");
        assert!(styles.contains(r#"w:bidi="th-TH""#));
        assert!(part(&bytes, "[Content_Types].xml").contains(r#"Extension="png""#));

        let back = read_docx(&bytes).unwrap();
        let texts: Vec<&str> = back.paragraphs.iter().map(|p| p.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.starts_with(THAI_1)));
        assert_eq!(back.tables.len(), 1);
        assert_eq!(back.tables[0].rich_rows[0][0].rowspan, 2);
        assert_eq!(back.image_count, 1);
        let p1 = back.paragraphs.iter().find(|p| p.text.starts_with(THAI_1)).unwrap();
        assert_eq!(p1.style.align, TextAlign::ThaiDistribute);
        assert!((p1.first_line_pt - 70.9).abs() < 0.1);
        assert!(p1.runs.iter().any(|r| r.bold && r.text == "ด้วย"));
        assert!(back.paragraphs.iter().any(|p| p.text.is_empty()), "blank lines must survive");
    }

    /// A small file shaped like one Word saves: header part, a content control around a
    /// paragraph, a bookmark between paragraphs and a section break inside a paragraph.
    fn word_like_original() -> Vec<u8> {
        let doc = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{w}" xmlns:r="{r}" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:body><w:p w14:paraId="1A2B3C4D"><w:pPr><w:pStyle w:val="Title"/><w:jc w:val="center"/></w:pPr><w:r><w:t>บันทึกข้อความ</w:t></w:r></w:p><w:sdt><w:sdtPr><w:alias w:val="เนื้อหา"/></w:sdtPr><w:sdtContent><w:p><w:pPr><w:ind w:firstLine="1418"/><w:jc w:val="thaiDistribute"/></w:pPr><w:r><w:rPr><w:rFonts w:cs="TH SarabunIT๙"/><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t xml:space="preserve">{t1}</w:t></w:r></w:p></w:sdtContent></w:sdt><w:bookmarkStart w:id="0" w:name="_GoBack"/><w:bookmarkEnd w:id="0"/><w:p><w:pPr><w:jc w:val="thaiDistribute"/><w:sectPr><w:headerReference w:type="default" r:id="rId9"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:pPr><w:r><w:t>{t2}</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="D9D9D9"/></w:tcPr><w:p><w:r><w:t>ก</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>ข</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1418" w:right="1134" w:bottom="1134" w:left="1701" w:header="709" w:footer="709" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
            w = NS_W,
            r = NS_R,
            t1 = THAI_1,
            t2 = THAI_2
        );
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/></Types>"#.to_string()),
            ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_string()),
            ("word/_rels/document.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#.to_string()),
            ("word/header1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:hdr xmlns:w="{}"><w:p><w:r><w:t>ลับ</w:t></w:r></w:p></w:hdr>"#, NS_W)),
            ("word/document.xml", doc),
        ] {
            zip.start_file(name, o).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn vml_box_docx() -> Vec<u8> {
        let doc = format!(
            r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{w}" xmlns:r="{r}" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p><w:r><w:pict><v:shape id="box1" type="#_x0000_t202" style="position:absolute;margin-left:128.25pt;margin-top:1.25pt;width:370.1pt;height:174.05pt;z-index:-251622912" stroked="f"><v:textbox><w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>หนึ่ง</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>สอง</w:t></w:r></w:p><w:p><w:r><w:t>สาม</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"##,
            w = NS_W,
            r = NS_R,
        );
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_string()),
            ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_string()),
            ("word/document.xml", doc),
        ] {
            zip.start_file(name, o).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        bytes
    }

    fn para_with_box(d: &mut KeanDocument) -> &mut KeanParagraph {
        d.blocks
            .iter_mut()
            .find_map(|b| match b {
                KeanBlock::Paragraph(p) if !p.floating_boxes.is_empty() => Some(p),
                _ => None,
            })
            .unwrap()
    }

    /// Text, position and border edits in a Word text box reach the saved file.
    #[test]
    fn text_box_edits_are_saved() {
        let original = vml_box_docx();
        let mut d = opened(&original);
        {
            let p = para_with_box(&mut d);
            let b = &mut p.floating_boxes[0];
            assert_eq!(b.source_box, Some(0));
            for (i, tp) in b.paragraphs.iter_mut().enumerate() {
                tp.source_index = Some(i);
                tp.source_unchanged = true;
            }
            b.paragraphs[1].source_unchanged = false;
            b.paragraphs[1].text = "สองแก้แล้ว".into();
            b.paragraphs[1].runs = vec![KeanRun { text: "สองแก้แล้ว".into(), ..b.paragraphs[1].runs[0].clone() }];
            b.offset_x_px += 20.0;
            b.width_px = 300.0;
            b.has_border = true;
            b.behind_doc = false;
            b.changed = true;
        }
        let saved = write_docx(&d).unwrap();
        let xml = part(&saved, "word/document.xml");
        assert!(xml.contains("สองแก้แล้ว") && xml.contains("หนึ่ง") && xml.contains("สาม"), "{}", xml);
        assert!(xml.contains("margin-left:143.25pt") && xml.contains("width:225pt"), "{}", xml);
        let again = read_docx(&saved).unwrap();
        let b = again.paragraphs.iter().flat_map(|p| p.floating_boxes.iter()).next().unwrap();
        assert_eq!(b.paragraphs.len(), 3);
        assert_eq!(b.paragraphs[1].text, "สองแก้แล้ว");
        assert!((b.offset_x_px - 191.0).abs() < 0.5, "x {}", b.offset_x_px);
        assert!(b.has_border && !b.behind_doc);
    }

    /// A deleted box goes; a new box is written as a VML text box Word can read.
    #[test]
    fn text_boxes_can_be_deleted_and_added() {
        let original = vml_box_docx();
        let mut d = opened(&original);
        para_with_box(&mut d).deleted_boxes = vec![0];
        let xml = part(&write_docx(&d).unwrap(), "word/document.xml");
        assert!(!xml.contains("txbxContent") && !xml.contains("หนึ่ง"), "{}", xml);

        let mut d = opened(&original);
        let p = para_with_box(&mut d);
        let mut nb = p.floating_boxes[0].clone();
        nb.source_box = None;
        nb.offset_x_px = 40.0;
        nb.offset_y_px = 10.0;
        nb.width_px = 160.0;
        nb.height_px = 40.0;
        nb.has_border = true;
        nb.behind_doc = false;
        nb.paragraphs.truncate(1);
        nb.paragraphs[0].source_index = None;
        nb.paragraphs[0].source_unchanged = false;
        nb.paragraphs[0].text = "กล่องใหม่".into();
        nb.paragraphs[0].runs = vec![KeanRun { text: "กล่องใหม่".into(), ..nb.paragraphs[0].runs[0].clone() }];
        p.floating_boxes.push(nb);
        let saved = write_docx(&d).unwrap();
        let again = read_docx(&saved).unwrap();
        let boxes: Vec<_> = again.paragraphs.iter().flat_map(|p| p.floating_boxes.iter()).collect();
        assert_eq!(boxes.len(), 2);
        assert_eq!(boxes[1].paragraphs[0].text, "กล่องใหม่");
        assert!((boxes[1].offset_x_px - 40.0).abs() < 0.5 && boxes[1].has_border);
        assert_eq!(boxes[1].source_box, Some(1));
    }

    /// Word 2003-style text box: a VML `v:shape` placed with `position:absolute` whose
    /// `v:textbox` holds several paragraphs. They must stay together in one box at the
    /// shape's position, not become one box per line stacked at the same spot.
    #[test]
    fn vml_textbox_is_one_box_at_its_position() {
        let bytes = vml_box_docx();
        let d = read_docx(&bytes).unwrap();
        let boxes: Vec<_> = d.paragraphs.iter().flat_map(|p| p.floating_boxes.iter()).collect();
        assert_eq!(boxes.len(), 1, "one box, not one per line");
        let b = boxes[0];
        assert_eq!(b.paragraphs.len(), 3);
        assert!((b.offset_x_px - 171.0).abs() < 0.5, "x {}", b.offset_x_px);
        assert!((b.width_px - 493.5).abs() < 0.5, "w {}", b.width_px);
        assert!(b.behind_doc && !b.has_border);
    }

    fn opened(original: &[u8]) -> KeanDocument {
        let mut d = read_docx(original).unwrap();
        d.source_docx_b64 = Some(B64.encode(original));
        for b in d.blocks.iter_mut() {
            match b {
                KeanBlock::Paragraph(p) => p.source_unchanged = true,
                KeanBlock::Table(t) => {
                    t.source_unchanged = true;
                    for (ri, row) in t.rich_rows.iter_mut().enumerate() {
                        for (ci, c) in row.iter_mut().enumerate() {
                            c.source_row = Some(ri);
                            c.source_col = Some(ci);
                            c.source_unchanged = true;
                        }
                    }
                }
                _ => {}
            }
        }
        d
    }

    #[test]
    fn reader_numbers_top_level_blocks_like_the_writer_scans_them() {
        let original = word_like_original();
        let d = read_docx(&original).unwrap();
        let idx: Vec<usize> = d
            .blocks
            .iter()
            .filter_map(|b| match b {
                KeanBlock::Paragraph(p) => p.source_index,
                KeanBlock::Table(t) => t.source_index,
                _ => None,
            })
            .collect();
        assert_eq!(idx, vec![0, 1, 2, 3, 4], "empty <w:p/> and paragraphs inside content controls count too");
        let xml = part(&original, "word/document.xml");
        let (_, _, elems) = top_level_body_elements(&xml).unwrap();
        assert_eq!(elems.len(), 5);
    }

    #[test]
    fn untouched_document_is_saved_byte_for_byte() {
        let original = word_like_original();
        let out = write_docx(&opened(&original)).unwrap();
        assert_eq!(part(&out, "word/document.xml"), part(&original, "word/document.xml"));
        assert_eq!(part(&out, "word/header1.xml"), part(&original, "word/header1.xml"));
    }

    #[test]
    fn editing_one_paragraph_keeps_everything_else() {
        let original = word_like_original();
        let mut d = opened(&original);
        if let KeanBlock::Paragraph(p) = &mut d.blocks[1] {
            p.source_unchanged = false;
            p.runs[0].text = format!("{} (แก้ไข)", THAI_1);
            p.indent_left_pt = 36.0;
        }
        // Change the alignment of the paragraph that ends the first section.
        if let KeanBlock::Paragraph(p) = &mut d.blocks[2] {
            p.source_unchanged = false;
            p.style.align = TextAlign::Left;
        }
        // Edit one table cell.
        if let KeanBlock::Table(t) = &mut d.blocks[3] {
            t.source_unchanged = false;
            let c = &mut t.rich_rows[0][1];
            c.source_unchanged = false;
            c.paragraphs[0].runs[0].text = "ข (แก้)".into();
        }
        let out = write_docx(&d).unwrap();
        let xml = part(&out, "word/document.xml");
        assert!(xml.contains("(แก้ไข)"));
        assert!(xml.contains(r#"<w:sdt><w:sdtPr><w:alias w:val="เนื้อหา"/></w:sdtPr><w:sdtContent><w:p><w:pPr><w:ind w:firstLine="1418" w:left="720"/><w:jc w:val="thaiDistribute"/></w:pPr>"#), "{}", xml);
        assert!(xml.contains(r#"<w:bookmarkStart w:id="0" w:name="_GoBack"/>"#));
        assert!(xml.contains(r#"<w:pPr><w:jc w:val="left"/><w:sectPr><w:headerReference w:type="default" r:id="rId9"/>"#), "section break must stay: {}", xml);
        assert!(xml.contains(r#"w:fill="D9D9D9"/></w:tcPr><w:p><w:r><w:t>ก</w:t></w:r></w:p>"#), "untouched cell unchanged");
        assert!(xml.contains("ข (แก้)"));
        assert!(xml.contains(r#"<w:pStyle w:val="Title"/>"#));
        assert_eq!(part(&out, "word/header1.xml"), part(&original, "word/header1.xml"));
        let back = read_docx(&out).unwrap();
        assert_eq!(back.blocks.iter().filter(|b| matches!(b, KeanBlock::Paragraph(_) | KeanBlock::Table(_))).count(), 5);
    }

    #[test]
    fn deleting_and_inserting_paragraphs() {
        let original = word_like_original();
        let mut d = opened(&original);
        d.blocks.remove(1); // delete the paragraph inside the content control
        let mut np = para("ย่อหน้าใหม่", TextAlign::ThaiDistribute);
        np.runs.clear();
        d.blocks.insert(1, KeanBlock::Paragraph(np));
        d.blocks.push(KeanBlock::PageBreak);
        d.blocks.push(KeanBlock::Paragraph(para("หน้าใหม่", TextAlign::Left)));
        let out = write_docx(&d).unwrap();
        let xml = part(&out, "word/document.xml");
        assert!(!xml.contains(THAI_1));
        assert!(xml.contains("ย่อหน้าใหม่"));
        assert!(xml.find("ย่อหน้าใหม่").unwrap() < xml.find(THAI_2).unwrap());
        assert!(xml.contains(r#"<w:br w:type="page"/>"#));
        assert!(xml.rfind("หน้าใหม่").unwrap() < xml.rfind("<w:sectPr>").unwrap(), "new text goes before the final section properties");
        Reader::from_str(&xml);
        assert!(read_docx(&out).is_ok());
    }

    #[test]
    fn new_picture_in_an_opened_file_gets_its_own_part() {
        let original = word_like_original();
        let mut d = opened(&original);
        let mut p = para("", TextAlign::Center);
        p.runs = vec![KeanRun { image_data_url: Some(format!("data:image/png;base64,{}", PNG)), ..run() }];
        d.blocks.push(KeanBlock::Paragraph(p));
        let out = write_docx(&d).unwrap();
        assert!(part(&out, "word/_rels/document.xml.rels").contains("media/ingun_image1.png"));
        assert!(part(&out, "word/_rels/document.xml.rels").contains("header1.xml"));
        assert!(part(&out, "[Content_Types].xml").contains(r#"Extension="png""#));
        assert_eq!(read_docx(&out).unwrap().image_count, 1);
    }
}
