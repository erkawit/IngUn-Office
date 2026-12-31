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
    font_size: Option<f32>,
    align: TextAlign,
    wrap_thai: bool,
    num_fmt: Option<String>,
    has_border: bool,
    bg: Option<String>,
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
    wb_xml.push_str("</sheets></workbook>");
    wb_rels.push_str("</Relationships>");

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
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
        );
        for (r, mut cols) in by_row {
            cols.sort_by_key(|(c, _, _)| *c);
            sx.push_str(&format!(r#"<row r="{}">"#, r + 1));
            for (_, addr, cell) in cols {
                if cell.raw.starts_with('=') {
                    let formula = &cell.raw[1..];
                    if let Ok(num) = cell.value.parse::<f64>() {
                        sx.push_str(&format!(r#"<c r="{}"><f>{}</f><v>{}</v></c>"#, addr, xml_escape(formula), num));
                    } else {
                        sx.push_str(&format!(
                            r#"<c r="{}" t="str"><f>{}</f><v>{}</v></c>"#,
                            addr,
                            xml_escape(formula),
                            xml_escape(&cell.value)
                        ));
                    }
                } else if let Ok(num) = cell.raw.trim().parse::<f64>() {
                    sx.push_str(&format!(r#"<c r="{}"><v>{}</v></c>"#, addr, num));
                } else {
                    sx.push_str(&format!(
                        r#"<c r="{}" t="inlineStr"><is><t>{}</t></is></c>"#,
                        addr,
                        xml_escape(&cell.raw)
                    ));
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

    Ok(zip.finish()?.into_inner())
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
    let mut fonts: Vec<(bool, bool, Option<f32>)> = Vec::new();
    let mut fills: Vec<Option<String>> = Vec::new();
    let mut in_cell_xfs = false;
    let mut in_fonts = false;
    let mut in_fills = false;
    let mut cur_font = (false, false, None);
    let mut cur_fill: Option<String> = None;
    let mut xfs: Vec<XfStyle> = Vec::new();
    let mut cur_xf: Option<XfStyle> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(local_name(e.name().as_ref())).to_string();
                match name.as_str() {
                    "fonts" => in_fonts = true,
                    "font" if in_fonts => cur_font = (false, false, None),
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
                    "b" if in_fonts => cur_font.0 = true,
                    "i" if in_fonts => cur_font.1 = true,
                    "sz" if in_fonts => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"val" {
                                cur_font.2 = String::from_utf8_lossy(&attr.value).parse::<f32>().ok();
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
                    "font" if in_fonts => fonts.push(cur_font),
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
    fonts: &[(bool, bool, Option<f32>)],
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
                    if let Some((b, i, sz)) = fonts.get(id) {
                        xf.bold = *b;
                        xf.italic = *i;
                        xf.font_size = *sz;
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
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    "justify" => TextAlign::Justify,
                    "distributed" => TextAlign::ThaiDistribute,
                    _ => TextAlign::Left,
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
                                color: None,
                                bg: st.bg,
                                align: st.align,
                                wrap_thai: st.wrap_thai,
                                num_fmt: st.num_fmt,
                                font_size: st.font_size,
                                has_border: st.has_border,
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
                                align: TextAlign::Center,
                                wrap_thai: true,
                                num_fmt: None,
                                font_size: None,
                                has_border: true,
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
                            align: TextAlign::Left,
                            wrap_thai: true,
                            num_fmt: None,
                            font_size: None,
                            has_border: true,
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
