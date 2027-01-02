use crate::models::{KidCell, KidMerge, KidSheet, KidWorkbook, TextAlign};
use anyhow::{Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn col_index_to_letters(mut idx: usize) -> String {
    let mut s = String::new();
    idx += 1;
    while idx > 0 {
        let rem = (idx - 1) % 26;
        s.insert(0, (b'A' + rem as u8) as char);
        idx = (idx - 1) / 26;
    }
    s
}

pub fn parse_cell_ref(cell_ref: &str) -> Option<(usize, usize)> {
    let s = cell_ref.trim().to_ascii_uppercase();
    let split = s.find(|c: char| c.is_ascii_digit())?;
    let col_str = &s[..split];
    let row_str = &s[split..];
    if col_str.is_empty() || row_str.is_empty() {
        return None;
    }
    let mut col = 0usize;
    for ch in col_str.chars() {
        if !ch.is_ascii_uppercase() {
            return None;
        }
        col = col * 26 + (ch as usize - 'A' as usize + 1);
    }
    let row: usize = row_str.parse().ok()?;
    if row == 0 {
        return None;
    }
    Some((row - 1, col - 1))
}

#[derive(Default, Clone)]
struct XfStyle {
    bold: bool,
    italic: bool,
    underline: bool,
    font_size: Option<f32>,
    font_name: Option<String>,
    color: Option<String>,
    align: Option<TextAlign>,
    valign: Option<String>,
    wrap_thai: bool,
    num_fmt: Option<String>,
    has_border: bool,
    bg: Option<String>,
}

#[derive(Default, Clone)]
struct FontInfo {
    bold: bool,
    italic: bool,
    underline: bool,
    size: Option<f32>,
    name: Option<String>,
    color: Option<String>,
}

fn rgb_attr(e: &quick_xml::events::BytesStart<'_>) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref() == b"rgb" {
            let rgb = String::from_utf8_lossy(&attr.value).to_string();
            if rgb.len() == 8 {
                return Some(format!("#{}", &rgb[2..]));
            }
            if rgb.len() == 6 {
                return Some(format!("#{rgb}"));
            }
        }
    }
    None
}

/// Styles of a workbook being written: each different look gets one `xf` entry.
#[derive(Default)]
struct StyleTable {
    num_fmts: Vec<String>,
    fonts: Vec<String>,
    fills: Vec<String>,
    xfs: Vec<String>,
}

impl StyleTable {
    fn new() -> Self {
        let mut t = StyleTable::default();
        t.fonts.push(r#"<font><sz val="11"/><name val="Calibri"/><family val="2"/></font>"#.into());
        t.fills.push(r#"<fill><patternFill patternType="none"/></fill>"#.into());
        t.fills.push(r#"<fill><patternFill patternType="gray125"/></fill>"#.into());
        t.xfs.push(r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#.into());
        t
    }

    fn index_of(list: &mut Vec<String>, item: String) -> usize {
        if let Some(i) = list.iter().position(|x| *x == item) {
            return i;
        }
        list.push(item);
        list.len() - 1
    }

    fn num_fmt_id(&mut self, code: &str) -> usize {
        match code {
            "0" => 1,
            "0.00" => 2,
            "#,##0" => 3,
            "#,##0.00" => 4,
            "0%" => 9,
            "0.00%" => 10,
            "0.00E+00" => 11,
            "@" => 49,
            "General" | "general" | "" => 0,
            _ => 164 + Self::index_of(&mut self.num_fmts, code.to_string()),
        }
    }

    fn xf_for(&mut self, c: &KidCell) -> usize {
        let plain = !c.bold && !c.italic && !c.underline && c.font_size.is_none() && c.font_family.is_none() && c.color.is_none() && c.bg.is_none() && !c.has_border
            && c.num_fmt.is_none() && c.align.is_none() && c.valign.is_none() && !c.wrap_thai;
        if plain {
            return 0;
        }
        let mut font = String::from("<font>");
        if c.bold {
            font.push_str("<b/>");
        }
        if c.italic {
            font.push_str("<i/>");
        }
        if c.underline {
            font.push_str("<u/>");
        }
        // Kid sizes are screen pixels; Excel's are points.
        font.push_str(&format!(r#"<sz val="{}"/>"#, c.font_size.map(|px| (px * 75.0).round() / 100.0).unwrap_or(11.0)));
        if let Some(col) = c.color.as_deref().and_then(hex_rgb) {
            font.push_str(&format!(r#"<color rgb="FF{col}"/>"#));
        }
        font.push_str(&format!(r#"<name val="{}"/>"#, xml_escape(c.font_family.as_deref().unwrap_or("Calibri"))));
        font.push_str("</font>");
        let font_id = Self::index_of(&mut self.fonts, font);
        let fill_id = match c.bg.as_deref().and_then(hex_rgb) {
            Some(rgb) => Self::index_of(&mut self.fills, format!(r#"<fill><patternFill patternType="solid"><fgColor rgb="FF{rgb}"/><bgColor indexed="64"/></patternFill></fill>"#)),
            None => 0,
        };
        let border_id = if c.has_border { 1 } else { 0 };
        let num_id = c.num_fmt.as_deref().map(|f| self.num_fmt_id(f)).unwrap_or(0);
        let mut align = String::new();
        if let Some(a) = c.align {
            let h = match a {
                TextAlign::Left => "left",
                TextAlign::Center => "center",
                TextAlign::Right => "right",
                TextAlign::Justify => "justify",
                TextAlign::ThaiDistribute | TextAlign::Distribute => "distributed",
            };
            align.push_str(&format!(r#" horizontal="{h}""#));
        }
        if let Some(v) = c.valign.as_deref() {
            let v = match v {
                "top" => "top",
                "center" | "middle" => "center",
                _ => "bottom",
            };
            align.push_str(&format!(r#" vertical="{v}""#));
        }
        if c.wrap_thai {
            align.push_str(r#" wrapText="1""#);
        }
        let xf = format!(
            r#"<xf numFmtId="{num_id}" fontId="{font_id}" fillId="{fill_id}" borderId="{border_id}" xfId="0"{}{}{}{}{}>{}</xf>"#,
            if num_id > 0 { r#" applyNumberFormat="1""# } else { "" },
            if font_id > 0 { r#" applyFont="1""# } else { "" },
            if fill_id > 0 { r#" applyFill="1""# } else { "" },
            if border_id > 0 { r#" applyBorder="1""# } else { "" },
            if align.is_empty() { "" } else { r#" applyAlignment="1""# },
            if align.is_empty() { String::new() } else { format!("<alignment{align}/>") },
        );
        Self::index_of(&mut self.xfs, xf)
    }

    fn xml(&self) -> String {
        let mut x = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#);
        if !self.num_fmts.is_empty() {
            x.push_str(&format!(r#"<numFmts count="{}">"#, self.num_fmts.len()));
            for (i, f) in self.num_fmts.iter().enumerate() {
                x.push_str(&format!(r#"<numFmt numFmtId="{}" formatCode="{}"/>"#, 164 + i, xml_escape(f)));
            }
            x.push_str("</numFmts>");
        }
        x.push_str(&format!(r#"<fonts count="{}">{}</fonts>"#, self.fonts.len(), self.fonts.concat()));
        x.push_str(&format!(r#"<fills count="{}">{}</fills>"#, self.fills.len(), self.fills.concat()));
        x.push_str(r#"<borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom><diagonal/></border></borders>"#);
        x.push_str(r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#);
        x.push_str(&format!(r#"<cellXfs count="{}">{}</cellXfs>"#, self.xfs.len(), self.xfs.concat()));
        x.push_str(r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#);
        x
    }
}

/// "#1a2b3c" or "1A2B3C" → "1A2B3C".
fn hex_rgb(s: &str) -> Option<String> {
    let t = s.trim().trim_start_matches('#');
    (t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())).then(|| t.to_ascii_uppercase())
}

/// Writes a valid OOXML `.xlsx` (usable for `.xlsm`/`.xltx`/`.xltm`) workbook.
pub fn write_xlsx(wb: &KidWorkbook) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut ct = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
  <Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#,
    );
    for i in 0..wb.sheets.len() {
        ct.push_str(&format!(
            r#"
  <Override PartName="/xl/worksheets/sheet{}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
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
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>"#,
    )?;

    zip.start_file("docProps/core.xml", opts)?;
    zip.write_all(
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>{}</dc:title>
  <dc:creator>{}</dc:creator>
  <dc:description>Created by IngUn Kid (คิด) - IngUn Office Suite</dc:description>
</cp:coreProperties>"#,
            xml_escape(&wb.title),
            xml_escape(&wb.author)
        )
        .as_bytes(),
    )?;

    let mut wb_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>"#,
    );
    let mut wb_rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for (i, sheet) in wb.sheets.iter().enumerate() {
        let idx = i + 1;
        wb_xml.push_str(&format!(
            r#"<sheet name="{}" sheetId="{}" r:id="rId{}"/>"#,
            xml_escape(&sheet.name),
            idx,
            idx
        ));
        wb_rels.push_str(&format!(
            r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{}.xml"/>"#,
            idx, idx
        ));
    }
    // Excel and LibreOffice work out every formula when the file opens, so the values
    // are always current.
    wb_xml.push_str(r#"</sheets><calcPr calcId="191029" fullCalcOnLoad="1"/></workbook>"#);
    wb_rels.push_str(&format!(
        r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
        wb.sheets.len() + 1
    ));
    wb_rels.push_str("</Relationships>");
    let mut styles = StyleTable::new();

    zip.start_file("xl/workbook.xml", opts)?;
    zip.write_all(wb_xml.as_bytes())?;
    zip.start_file("xl/_rels/workbook.xml.rels", opts)?;
    zip.write_all(wb_rels.as_bytes())?;

    for (i, sheet) in wb.sheets.iter().enumerate() {
        let mut by_row: BTreeMap<usize, Vec<(usize, &str, &KidCell)>> = BTreeMap::new();
        for (addr, cell) in &sheet.cells {
            if let Some((r, c)) = parse_cell_ref(addr) {
                by_row.entry(r).or_default().push((c, addr.as_str(), cell));
            }
        }
        let mut sx = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
        );
        // Column widths: Kid keeps pixels; Excel counts characters of the default font
        // (7 pixels each, plus 5 of padding).
        if !sheet.col_widths.is_empty() {
            sx.push_str("<cols>");
            for (c, px) in &sheet.col_widths {
                let chars = ((*px as f64 - 5.0) / 7.0).max(0.5);
                sx.push_str(&format!(r#"<col min="{0}" max="{0}" width="{1:.2}" customWidth="1"/>"#, c + 1, chars + 0.71));
            }
            sx.push_str("</cols>");
        }
        sx.push_str("<sheetData>");
        let mut rows: std::collections::BTreeSet<usize> = by_row.keys().copied().collect();
        rows.extend(sheet.row_heights.keys().copied());
        for r in rows {
            let mut cols = by_row.remove(&r).unwrap_or_default();
            cols.sort_by_key(|(c, _, _)| *c);
            match sheet.row_heights.get(&r) {
                // Pixels to points.
                Some(px) => sx.push_str(&format!(r#"<row r="{}" ht="{:.2}" customHeight="1">"#, r + 1, *px as f64 * 0.75)),
                None => sx.push_str(&format!(r#"<row r="{}">"#, r + 1)),
            }
            for (_, addr, cell) in cols {
                let xf = styles.xf_for(cell);
                let s_attr = if xf > 0 { format!(r#" s="{xf}""#) } else { String::new() };
                let raw = cell.raw.as_str();
                if let Some(formula) = raw.strip_prefix('=') {
                    sx.push_str(&format!(r#"<c r="{}"{}><f>{}</f></c>"#, addr, s_attr, xml_escape(formula)));
                } else if raw.is_empty() {
                    sx.push_str(&format!(r#"<c r="{}"{}/>"#, addr, s_attr));
                } else if let Some(num) = typed_number(raw) {
                    sx.push_str(&format!(r#"<c r="{}"{}><v>{}</v></c>"#, addr, s_attr, num));
                } else if raw.eq_ignore_ascii_case("TRUE") || raw.eq_ignore_ascii_case("FALSE") {
                    sx.push_str(&format!(r#"<c r="{}"{} t="b"><v>{}</v></c>"#, addr, s_attr, if raw.eq_ignore_ascii_case("TRUE") { 1 } else { 0 }));
                } else {
                    let text = raw.strip_prefix('\'').unwrap_or(raw);
                    let space = if text.starts_with(' ') || text.ends_with(' ') || text.contains('\n') { r#" xml:space="preserve""# } else { "" };
                    sx.push_str(&format!(r#"<c r="{}"{} t="inlineStr"><is><t{}>{}</t></is></c>"#, addr, s_attr, space, xml_escape(text)));
                }
            }
            sx.push_str("</row>");
        }
        sx.push_str("</sheetData>");
        if !sheet.merges.is_empty() {
            sx.push_str(&format!(r#"<mergeCells count="{}">"#, sheet.merges.len()));
            for m in &sheet.merges {
                let s = format!("{}{}", col_index_to_letters(m.start_col), m.start_row + 1);
                let e = format!("{}{}", col_index_to_letters(m.end_col), m.end_row + 1);
                sx.push_str(&format!(r#"<mergeCell ref="{}:{}"/>"#, s, e));
            }
            sx.push_str("</mergeCells>");
        }
        sx.push_str("</worksheet>");
        zip.start_file(format!("xl/worksheets/sheet{}.xml", i + 1), opts)?;
        zip.write_all(sx.as_bytes())?;
    }

    zip.start_file("xl/styles.xml", opts)?;
    zip.write_all(styles.xml().as_bytes())?;

    Ok(zip.finish()?.into_inner())
}

/// A typed number as Excel stores it: `1,234.5` → 1234.5. Text such as `007` or
/// `1/2/2567` stays text.
fn typed_number(raw: &str) -> Option<f64> {
    let t = raw.trim();
    if t.starts_with('\'') || t.is_empty() {
        return None;
    }
    // A leading zero (other than 0.x) means a code such as 007, kept as text.
    let digits = t.trim_start_matches('-');
    if digits.len() > 1 && digits.starts_with('0') && !digits.starts_with("0.") {
        return None;
    }
    let cleaned: String = t.chars().filter(|c| *c != ',').collect();
    if t.contains(',') {
        let int_part = t.split('.').next().unwrap_or("").trim_start_matches('-');
        let groups: Vec<&str> = int_part.split(',').collect();
        if groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3) {
            return None;
        }
    }
    cleaned.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Reads `.xlsx`/`.xlsm`/`.xltx`/`.xltm` archive preserving:
/// - Shared strings, inline strings, formulas, numeric values
/// - Merged cells (`A1:L1`, `F43:H43`, ...)
/// - Column widths & row heights
/// - Styles (bold, italic, alignment, wrapText, number formats like `#,##0.00`, borders, fills)
pub fn read_xlsx(bytes: &[u8]) -> Result<KidWorkbook> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).context("เปิดไฟล์ XLSX ไม่สำเร็จ")?;
    let shared_strings = read_shared_strings(&mut archive).unwrap_or_default();
    let xf_styles = read_styles(&mut archive).unwrap_or_default();

    let mut sheet_names = Vec::new();
    if let Ok(mut wb_file) = archive.by_name("xl/workbook.xml") {
        let mut xml = String::new();
        let _ = wb_file.read_to_string(&mut xml);
        let mut reader = Reader::from_str(&xml);
        loop {
            match reader.read_event() {
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local_name(e.name().as_ref()) == b"sheet" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"name" {
                            sheet_names.push(String::from_utf8_lossy(&attr.value).to_string());
                        }
                    }
                }
                Ok(Event::Eof) => break,
                _ => {}
            }
        }
    }
    if sheet_names.is_empty() {
        sheet_names.push("Sheet1".to_string());
    }

    let mut sheets = Vec::new();
    for (idx, name) in sheet_names.into_iter().enumerate() {
        let path = format!("xl/worksheets/sheet{}.xml", idx + 1);
        let Ok(mut sf) = archive.by_name(&path) else {
            continue;
        };
        let mut xml = String::new();
        sf.read_to_string(&mut xml)?;
        let sheet = parse_worksheet_full(&name, &xml, &shared_strings, &xf_styles)?;
        sheets.push(sheet);
    }

    Ok(KidWorkbook {
        title: "สมุดงานที่นำเข้า".to_string(),
        author: "ไม่ระบุ".to_string(),
        sheets,
        source_format: "xlsx".to_string(),
    })
}

fn read_styles(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<Vec<XfStyle>> {
    let mut xml = String::new();
    archive.by_name("xl/styles.xml")?.read_to_string(&mut xml)?;
    let mut reader = Reader::from_str(&xml);
    let mut num_fmts: HashMap<u32, String> = HashMap::new();
    let mut fonts: Vec<FontInfo> = Vec::new();
    let mut fills: Vec<Option<String>> = Vec::new();
    let mut in_cell_xfs = false;
    let mut in_fonts = false;
    let mut in_fills = false;
    let mut cur_font = FontInfo::default();
    let mut cur_fill: Option<String> = None;
    let mut xfs: Vec<XfStyle> = Vec::new();
    let mut cur_xf: Option<XfStyle> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(local_name(e.name().as_ref())).to_string();
                match name.as_str() {
                    "fonts" => in_fonts = true,
                    "font" if in_fonts => cur_font = FontInfo::default(),
                    "fills" => in_fills = true,
                    "fill" if in_fills => cur_fill = None,
                    "cellXfs" => in_cell_xfs = true,
                    "xf" if in_cell_xfs => cur_xf = Some(build_xf_base(&e, &num_fmts, &fonts, &fills)),
                    "alignment" if cur_xf.is_some() => apply_xf_align(&e, cur_xf.as_mut().unwrap()),
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(local_name(e.name().as_ref())).to_string();
                match name.as_str() {
                    "numFmt" => {
                        let mut id = None;
                        let mut code = None;
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"numFmtId" => id = String::from_utf8_lossy(&attr.value).parse::<u32>().ok(),
                                b"formatCode" => code = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                _ => {}
                            }
                        }
                        if let (Some(i), Some(c)) = (id, code) {
                            num_fmts.insert(i, c);
                        }
                    }
                    "b" if in_fonts => cur_font.bold = !matches!(e.try_get_attribute("val").ok().flatten().map(|a| a.value.into_owned()), Some(v) if v == b"0" || v == b"false"),
                    "i" if in_fonts => cur_font.italic = !matches!(e.try_get_attribute("val").ok().flatten().map(|a| a.value.into_owned()), Some(v) if v == b"0" || v == b"false"),
                    "u" if in_fonts => cur_font.underline = !matches!(e.try_get_attribute("val").ok().flatten().map(|a| a.value.into_owned()), Some(v) if v == b"none"),
                    "sz" if in_fonts => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"val" {
                                cur_font.size = String::from_utf8_lossy(&attr.value).parse::<f32>().ok();
                            }
                        }
                    }
                    "name" if in_fonts => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"val" {
                                cur_font.name = Some(String::from_utf8_lossy(&attr.value).to_string());
                            }
                        }
                    }
                    "color" if in_fonts => {
                        if let Some(c) = rgb_attr(&e) {
                            if c != "#000000" {
                                cur_font.color = Some(c);
                            }
                        }
                    }
                    "fgColor" if in_fills => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"rgb" {
                                let rgb = String::from_utf8_lossy(&attr.value);
                                if rgb.len() == 8 && !rgb.ends_with("FFFFFF") {
                                    cur_fill = Some(format!("#{}", &rgb[2..]));
                                }
                            }
                        }
                    }
                    "xf" if in_cell_xfs => {
                        xfs.push(build_xf_base(&e, &num_fmts, &fonts, &fills));
                    }
                    "alignment" if cur_xf.is_some() => apply_xf_align(&e, cur_xf.as_mut().unwrap()),
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(local_name(e.name().as_ref())).to_string();
                match name.as_str() {
                    "font" if in_fonts => fonts.push(std::mem::take(&mut cur_font)),
                    "fonts" => in_fonts = false,
                    "fill" if in_fills => fills.push(cur_fill.take()),
                    "fills" => in_fills = false,
                    "xf" if in_cell_xfs => {
                        if let Some(xf) = cur_xf.take() {
                            xfs.push(xf);
                        }
                    }
                    "cellXfs" => in_cell_xfs = false,
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
    }
    Ok(xfs)
}

fn build_xf_base(
    e: &quick_xml::events::BytesStart<'_>,
    num_fmts: &HashMap<u32, String>,
    fonts: &[FontInfo],
    fills: &[Option<String>],
) -> XfStyle {
    let mut xf = XfStyle::default();
    for attr in e.attributes().flatten() {
        match attr.key.as_ref() {
            b"numFmtId" => {
                if let Ok(id) = String::from_utf8_lossy(&attr.value).parse::<u32>() {
                    xf.num_fmt = num_fmts.get(&id).cloned().or_else(|| builtin_num_fmt(id).map(String::from));
                }
            }
            b"fontId" => {
                if let Ok(id) = String::from_utf8_lossy(&attr.value).parse::<usize>() {
                    if let Some(f) = fonts.get(id) {
                        xf.bold = f.bold;
                        xf.italic = f.italic;
                        xf.underline = f.underline;
                        // Points to the pixels Kid shows, leaving Excel's 11 pt default alone.
                        xf.font_size = f.size.filter(|pt| (*pt - 11.0).abs() > 0.01).map(|pt| (pt / 0.75 * 10.0).round() / 10.0);
                        xf.font_name = f.name.clone().filter(|n| n != "Calibri");
                        xf.color = f.color.clone();
                    }
                }
            }
            b"fillId" => {
                if let Ok(id) = String::from_utf8_lossy(&attr.value).parse::<usize>() {
                    if let Some(bg) = fills.get(id).and_then(|o| o.clone()) {
                        xf.bg = Some(bg);
                    }
                }
            }
            b"borderId" => {
                if let Ok(id) = String::from_utf8_lossy(&attr.value).parse::<usize>() {
                    xf.has_border = id > 0;
                }
            }
            _ => {}
        }
    }
    xf
}

fn apply_xf_align(e: &quick_xml::events::BytesStart<'_>, xf: &mut XfStyle) {
    for attr in e.attributes().flatten() {
        match attr.key.as_ref() {
            b"horizontal" => {
                let v = String::from_utf8_lossy(&attr.value);
                xf.align = match v.as_ref() {
                    "center" | "centerContinuous" => Some(TextAlign::Center),
                    "right" => Some(TextAlign::Right),
                    "justify" => Some(TextAlign::Justify),
                    "distributed" => Some(TextAlign::ThaiDistribute),
                    "left" => Some(TextAlign::Left),
                    _ => None,
                };
            }
            b"vertical" => {
                let v = String::from_utf8_lossy(&attr.value);
                xf.valign = match v.as_ref() {
                    "top" => Some("top".into()),
                    "center" | "distributed" | "justify" => Some("center".into()),
                    _ => None,
                };
            }
            b"wrapText" => {
                let v = String::from_utf8_lossy(&attr.value);
                xf.wrap_thai = v == "1" || v.eq_ignore_ascii_case("true");
            }
            _ => {}
        }
    }
}

fn builtin_num_fmt(id: u32) -> Option<&'static str> {
    match id {
        2 => Some("0.00"),
        3 => Some("#,##0"),
        4 => Some("#,##0.00"),
        _ => None,
    }
}

fn format_number_display(raw: &str, fmt: Option<&str>) -> String {
    let Some(f) = fmt else {
        return raw.to_string();
    };
    let Ok(n) = raw.trim().parse::<f64>() else {
        return raw.to_string();
    };
    if f.contains("#,##0.00") || f.contains("0.00") {
        let neg = n < 0.0;
        let abs = n.abs();
        let fixed = format!("{:.2}", abs);
        if f.contains("#,##0") {
            let parts: Vec<&str> = fixed.split('.').collect();
            let int_str = add_commas(parts[0]);
            format!("{}{}.{}", if neg { "-" } else { "" }, int_str, parts[1])
        } else {
            format!("{}{}", if neg { "-" } else { "" }, fixed)
        }
    } else if f.contains("#,##0") && (n.fract()).abs() < 1e-9 {
        let neg = n < 0.0;
        let s = format!("{}", n.abs().round() as i64);
        format!("{}{}", if neg { "-" } else { "" }, add_commas(&s))
    } else {
        raw.to_string()
    }
}

fn add_commas(int_digits: &str) -> String {
    let mut out = String::new();
    for (i, ch) in int_digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn read_shared_strings(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<Vec<String>> {
    let mut file = archive.by_name("xl/sharedStrings.xml")?;
    let mut xml = String::new();
    file.read_to_string(&mut xml)?;
    let mut reader = Reader::from_str(&xml);
    let mut out = Vec::new();
    let mut in_si = false;
    let mut in_t = false;
    let mut cur = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                b"si" => {
                    in_si = true;
                    cur.clear();
                }
                b"t" if in_si => in_t = true,
                _ => {}
            },
            Ok(Event::Text(t)) if in_t => {
                if let Ok(s) = t.unescape() {
                    cur.push_str(&s);
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                b"t" => in_t = false,
                b"si" => {
                    in_si = false;
                    out.push(cur.clone());
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            _ => {}
        }
    }
    Ok(out)
}

fn parse_worksheet_full(
    name: &str,
    xml: &str,
    shared: &[String],
    xf_styles: &[XfStyle],
) -> Result<KidSheet> {
    let mut reader = Reader::from_str(xml);
    let mut cells = BTreeMap::new();
    let mut merges = Vec::new();
    let mut col_widths = BTreeMap::new();
    let mut row_heights = BTreeMap::new();
    let mut max_row = 0usize;
    let mut max_col = 0usize;

    let mut cur_ref = String::new();
    let mut cur_type = String::new();
    let mut cur_style_idx = 0usize;
    let mut cur_f = String::new();
    let mut cur_v = String::new();
    let mut cur_t = String::new();
    let mut mode = 0u8;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                b"row" => parse_row_height(&e, &mut row_heights),
                b"col" => parse_col_width(&e, &mut col_widths),
                b"c" => {
                    cur_ref.clear();
                    cur_type.clear();
                    cur_style_idx = 0;
                    cur_f.clear();
                    cur_v.clear();
                    cur_t.clear();
                    for attr in e.attributes().flatten() {
                        match attr.key.as_ref() {
                            b"r" => cur_ref = String::from_utf8_lossy(&attr.value).to_string(),
                            b"t" => cur_type = String::from_utf8_lossy(&attr.value).to_string(),
                            b"s" => cur_style_idx = String::from_utf8_lossy(&attr.value).parse().unwrap_or(0),
                            _ => {}
                        }
                    }
                }
                b"f" => mode = 1,
                b"v" => mode = 2,
                b"t" => mode = 3,
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                b"col" => parse_col_width(&e, &mut col_widths),
                b"mergeCell" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"ref" {
                            let r = String::from_utf8_lossy(&attr.value);
                            if let Some((s, en)) = r.split_once(':') {
                                if let (Some((r1, c1)), Some((r2, c2))) = (parse_cell_ref(s), parse_cell_ref(en)) {
                                    merges.push(KidMerge {
                                        start_row: r1.min(r2),
                                        start_col: c1.min(c2),
                                        end_row: r1.max(r2),
                                        end_col: c1.max(c2),
                                    });
                                    max_row = max_row.max(r2 + 1);
                                    max_col = max_col.max(c2 + 1);
                                }
                            }
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Text(t)) => {
                if let Ok(s) = t.unescape() {
                    match mode {
                        1 => cur_f.push_str(&s),
                        2 => cur_v.push_str(&s),
                        3 => cur_t.push_str(&s),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                b"f" | b"v" | b"t" => mode = 0,
                b"c" => {
                    if !cur_ref.is_empty() {
                        if let Some((r, c)) = parse_cell_ref(&cur_ref) {
                            max_row = max_row.max(r + 1);
                            max_col = max_col.max(c + 1);
                        }
                        let st = xf_styles.get(cur_style_idx).cloned().unwrap_or_default();
                        let raw_val = if cur_type == "s" {
                            cur_v
                                .parse::<usize>()
                                .ok()
                                .and_then(|i| shared.get(i).cloned())
                                .unwrap_or_default()
                        } else if !cur_t.is_empty() {
                            cur_t.clone()
                        } else {
                            cur_v.clone()
                        };
                        let display = if cur_type != "s" && cur_type != "inlineStr" && cur_type != "str" {
                            format_number_display(&raw_val, st.num_fmt.as_deref())
                        } else {
                            raw_val.clone()
                        };
                        let raw = if !cur_f.is_empty() {
                            format!("={}", cur_f)
                        } else {
                            raw_val
                        };
                        cells.insert(
                            cur_ref.clone(),
                            KidCell {
                                raw,
                                value: display,
                                bold: st.bold,
                                italic: st.italic,
                                underline: st.underline,
                                font_family: st.font_name,
                                valign: st.valign,
                                color: st.color,
                                bg: st.bg,
                                align: st.align,
                                wrap_thai: st.wrap_thai,
                                num_fmt: st.num_fmt,
                                font_size: st.font_size,
                                has_border: st.has_border,
                                ..Default::default()
                            },
                        );
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(err) => return Err(err.into()),
            _ => {}
        }
    }

    Ok(KidSheet {
        name: name.to_string(),
        cells,
        merges,
        col_widths,
        row_heights,
        max_row,
        max_col,
    })
}

fn parse_col_width(e: &quick_xml::events::BytesStart<'_>, out: &mut BTreeMap<usize, f32>) {
    let mut min_c = None;
    let mut max_c = None;
    let mut width = None;
    for attr in e.attributes().flatten() {
        match attr.key.as_ref() {
            b"min" => min_c = String::from_utf8_lossy(&attr.value).parse::<usize>().ok(),
            b"max" => max_c = String::from_utf8_lossy(&attr.value).parse::<usize>().ok(),
            b"width" => width = String::from_utf8_lossy(&attr.value).parse::<f32>().ok(),
            _ => {}
        }
    }
    if let (Some(a), Some(b), Some(w)) = (min_c, max_c, width) {
        let px = (w * 7.8).max(48.0).min(460.0);
        for c in a..=b.min(a + 64) {
            out.insert(c.saturating_sub(1), px);
        }
    }
}

fn parse_row_height(e: &quick_xml::events::BytesStart<'_>, out: &mut BTreeMap<usize, f32>) {
    let mut row_num = None;
    let mut ht = None;
    for attr in e.attributes().flatten() {
        match attr.key.as_ref() {
            b"r" => row_num = String::from_utf8_lossy(&attr.value).parse::<usize>().ok(),
            b"ht" => ht = String::from_utf8_lossy(&attr.value).parse::<f32>().ok(),
            _ => {}
        }
    }
    if let (Some(r), Some(h)) = (row_num, ht) {
        out.insert(r.saturating_sub(1), (h * 1.35).max(24.0).min(180.0));
    }
}

/// Parses basic SQL `INSERT INTO table (col1, col2) VALUES (...);` statements into a `KidWorkbook`.
pub fn import_sql_to_workbook(sql: &str, title: &str) -> KidWorkbook {
    let mut cells = BTreeMap::new();
    let mut headers_written = false;
    let mut row_idx = 0usize;
    let mut max_col = 0usize;

    for stmt in sql.split(';') {
        let trimmed = stmt.trim();
        let upper = trimmed.to_ascii_uppercase();
        if !upper.starts_with("INSERT INTO") {
            continue;
        }
        if let (Some(col_start), Some(val_pos)) = (trimmed.find('('), upper.find("VALUES")) {
            if !headers_written && col_start < val_pos {
                if let Some(col_end) = trimmed[col_start..val_pos].find(')') {
                    let cols_raw = &trimmed[col_start + 1..col_start + col_end];
                    for (c, col) in cols_raw.split(',').enumerate() {
                        max_col = max_col.max(c + 1);
                        let addr = format!("{}1", col_index_to_letters(c));
                        let name = col.trim().trim_matches(|ch| ch == '`' || ch == '"' || ch == '\'');
                        cells.insert(
                            addr,
                            KidCell {
                                raw: name.to_string(),
                                value: name.to_string(),
                                bold: true,
                                italic: false,
                                color: None,
                                bg: Some("#dcfce7".to_string()),
                                align: Some(TextAlign::Center),
                                wrap_thai: true,
                                num_fmt: None,
                                font_size: None,
                                has_border: true,
                                ..Default::default()
                            },
                        );
                    }
                    headers_written = true;
                    row_idx = 1;
                }
            }
            let after_values = &trimmed[val_pos + 6..];
            if let (Some(vs), Some(ve)) = (after_values.find('('), after_values.rfind(')')) {
                let inner = &after_values[vs + 1..ve];
                let values = split_sql_values(inner);
                row_idx += 1;
                for (c, val) in values.into_iter().enumerate() {
                    max_col = max_col.max(c + 1);
                    let addr = format!("{}{}", col_index_to_letters(c), row_idx);
                    cells.insert(
                        addr,
                        KidCell {
                            raw: val.clone(),
                            value: val,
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
                }
            }
        }
    }

    KidWorkbook {
        title: title.to_string(),
        author: "IngUn Kid SQL Import".to_string(),
        sheets: vec![KidSheet {
            name: "SQLData".to_string(),
            cells,
            merges: Vec::new(),
            col_widths: BTreeMap::new(),
            row_heights: BTreeMap::new(),
            max_row: row_idx,
            max_col,
        }],
        source_format: "sql".to_string(),
    }
}

pub fn export_sheet_to_sql(sheet: &KidSheet, table_name: &str) -> String {
    let safe_table = table_name.replace(|c: char| !c.is_alphanumeric() && c != '_', "_");
    let mut max_r = 0usize;
    let mut max_c = 0usize;
    for addr in sheet.cells.keys() {
        if let Some((r, c)) = parse_cell_ref(addr) {
            max_r = max_r.max(r + 1);
            max_c = max_c.max(c + 1);
        }
    }
    if max_r == 0 || max_c == 0 {
        return format!("-- Empty sheet: {}\n", sheet.name);
    }

    let mut cols = Vec::new();
    for c in 0..max_c {
        let addr = format!("{}1", col_index_to_letters(c));
        let raw = sheet
            .cells
            .get(&addr)
            .map(|k| k.value.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("col_{}", c + 1));
        cols.push(raw);
    }

    let mut out = format!("-- Exported by IngUn Kid (คิด)\nCREATE TABLE \"{}\" (\n", safe_table);
    let defs: Vec<String> = cols.iter().map(|c| format!("  \"{}\" TEXT", c.replace('"', "\"\""))).collect();
    out.push_str(&defs.join(",\n"));
    out.push_str("\n);\n\n");

    let quoted_cols: Vec<String> = cols.iter().map(|c| format!("\"{}\"", c.replace('"', "\"\""))).collect();
    for r in 1..max_r {
        let mut vals = Vec::new();
        let mut any = false;
        for c in 0..max_c {
            let addr = format!("{}{}", col_index_to_letters(c), r + 1);
            let v = sheet.cells.get(&addr).map(|k| k.value.as_str()).unwrap_or("");
            if !v.is_empty() {
                any = true;
            }
            if v.parse::<f64>().is_ok() && !v.is_empty() {
                vals.push(v.to_string());
            } else {
                vals.push(format!("'{}'", v.replace('\'', "''")));
            }
        }
        if any {
            out.push_str(&format!(
                "INSERT INTO \"{}\" ({}) VALUES ({});\n",
                safe_table,
                quoted_cols.join(", "),
                vals.join(", ")
            ));
        }
    }
    out
}

fn split_sql_values(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' => {
                if in_quote && chars.peek() == Some(&'\'') {
                    cur.push('\'');
                    chars.next();
                } else {
                    in_quote = !in_quote;
                }
            }
            ',' if !in_quote => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn local_name(raw: &[u8]) -> &[u8] {
    if let Some(pos) = raw.iter().rposition(|b| *b == b':') {
        &raw[pos + 1..]
    } else {
        raw
    }
}
