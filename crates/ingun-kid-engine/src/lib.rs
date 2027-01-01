//! IngUn Kid's formula engine: Excel's grammar, values, errors and worksheet functions,
//! with Thai BAHTTEXT, Buddhist-era dates and cross-sheet references.

mod dates;
mod eval;
pub mod format;
mod functions;
mod parse;
mod value;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub use value::ErrKind;

/// A cell's value as the rest of IngUn sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CellValue {
    Number(f64),
    Text(String),
    Bool(bool),
    Empty,
    Error(String),
}

impl CellValue {
    pub fn display_string(&self) -> String {
        match self {
            CellValue::Number(n) => value::general(*n),
            CellValue::Text(s) => s.clone(),
            CellValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            CellValue::Empty => String::new(),
            CellValue::Error(e) => e.clone(),
        }
    }
}

impl From<value::Value> for CellValue {
    fn from(v: value::Value) -> Self {
        match v.scalar() {
            value::Value::Number(n) => CellValue::Number(n),
            value::Value::Text(s) => CellValue::Text(s),
            value::Value::Bool(b) => CellValue::Bool(b),
            value::Value::Empty => CellValue::Empty,
            value::Value::Error(k) => CellValue::Error(k.text().to_string()),
            value::Value::Array(_) => CellValue::Empty,
        }
    }
}

pub fn parse_addr(addr: &str) -> Option<(usize, usize)> {
    let s = addr.trim().replace('$', "").to_ascii_uppercase();
    let split = s.find(|c: char| c.is_ascii_digit())?;
    let mut col = 0usize;
    for ch in s[..split].chars() {
        if !ch.is_ascii_uppercase() {
            return None;
        }
        col = col * 26 + (ch as usize - 'A' as usize + 1);
    }
    let row: usize = s[split..].parse().ok()?;
    if row == 0 || col == 0 {
        return None;
    }
    Some((row - 1, col - 1))
}

pub fn format_addr(row: usize, mut col: usize) -> String {
    let mut s = String::new();
    col += 1;
    while col > 0 {
        let rem = (col - 1) % 26;
        s.insert(0, (b'A' + rem as u8) as char);
        col = (col - 1) / 26;
    }
    format!("{}{}", s, row + 1)
}


/// One sheet's cells by address (A1 → raw text as typed, formulas starting with `=`).
pub type SheetCells = BTreeMap<String, String>;

fn to_sheet(name: &str, cells: &SheetCells) -> eval::Sheet {
    let mut map = HashMap::new();
    for (k, v) in cells {
        if let Some((r, c)) = parse_addr(k) {
            if !v.is_empty() {
                map.insert((r as u32, c as u32), v.clone());
            }
        }
    }
    eval::Sheet::new(name, map)
}

fn now_serial() -> f64 {
    use chrono::{Datelike, Local, Timelike};
    let n = Local::now();
    let d = dates::serial(n.year() as i64, n.month() as i64, n.day() as i64).unwrap_or(0.0);
    d + (n.num_seconds_from_midnight() as f64) / 86_400.0
}

/// What a typed (non-formula) cell shows: numbers in General format, the rest as typed.
fn typed_display(raw: &str) -> String {
    let t = raw.trim();
    if let Some(s) = raw.strip_prefix('\'') {
        return s.to_string();
    }
    match eval::typed_value(raw) {
        value::Value::Number(n) => {
            // A plain number shows in General format; 50%, 1/2/2567 and the like as typed.
            if t.replace(',', "").parse::<f64>().is_ok() {
                value::general(n)
            } else {
                raw.to_string()
            }
        }
        value::Value::Bool(b) => if b { "TRUE" } else { "FALSE" }.to_string(),
        _ => raw.to_string(),
    }
}

/// Works out every cell of every sheet. Formulas may refer to other sheets by name
/// (`Sheet2!A1`, `'งบ 2567'!B2:B9`). Returns what each cell shows, sheet by sheet.
pub fn recalculate_workbook(sheets: &[(String, SheetCells)]) -> Vec<BTreeMap<String, String>> {
    recalculate_workbook_formatted(sheets, &[])
}

/// As [`recalculate_workbook`], showing each number in its cell's number format
/// (`#,##0.00`, `0%`, `d/m/bbbb`...) where `formats` gives one.
pub fn recalculate_workbook_formatted(sheets: &[(String, SheetCells)], formats: &[BTreeMap<String, String>]) -> Vec<BTreeMap<String, String>> {
    let sheets: Vec<(String, SheetCells)> = sheets.to_vec();
    let formats: Vec<BTreeMap<String, String>> = formats.to_vec();
    // Long chains of formulas (each row adding to the one above) go deep, so the work
    // runs on a thread with a large stack.
    let worker = std::thread::Builder::new().stack_size(64 * 1024 * 1024).spawn(move || {
        let book: Vec<eval::Sheet> = sheets.iter().map(|(n, c)| to_sheet(n, c)).collect();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        let mut engine = eval::Engine::new(&book, now_serial(), seed);
        let mut out = Vec::new();
        for (si, (_, cells)) in sheets.iter().enumerate() {
            let mut keys: Vec<(u32, u32, &String)> = cells.keys().filter_map(|k| parse_addr(k).map(|(r, c)| (r as u32, c as u32, k))).collect();
            // Top to bottom, left to right, so chains are short.
            keys.sort();
            let mut res = BTreeMap::new();
            for (r, c, k) in keys {
                let raw = &cells[k];
                let fmt = formats.get(si).and_then(|f| f.get(k)).map(|f| f.trim()).filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case("general"));
                let is_formula = raw.trim_start().starts_with('=');
                let shown = match fmt {
                    Some(f) => match if is_formula { engine.cell((si, r, c)) } else { eval::typed_value(raw) } {
                        value::Value::Number(n) => format::format_number(n, f),
                        value::Value::Text(t) if !is_formula && !raw.starts_with('\'') => format::format_text(&t, f),
                        v if is_formula => v.display(),
                        _ => typed_display(raw),
                    },
                    None if is_formula => engine.cell((si, r, c)).display(),
                    None => typed_display(raw),
                };
                res.insert(k.trim().to_ascii_uppercase(), shown);
            }
            out.push(res);
        }
        out
    });
    match worker.map(|h| h.join()) {
        Ok(Ok(v)) => v,
        _ => Vec::new(),
    }
}

/// Works out one sheet (formulas that name another sheet give #REF!).
pub fn recalculate_sheet(raw_cells: &SheetCells) -> BTreeMap<String, String> {
    recalculate_workbook(&[("Sheet1".to_string(), raw_cells.clone())]).into_iter().next().unwrap_or_default()
}

/// The value of one formula or entry, for tests and tools.
pub fn evaluate(formula: &str, cells: &SheetCells) -> CellValue {
    let book = vec![to_sheet("Sheet1", cells)];
    let mut engine = eval::Engine::new(&book, now_serial(), 7);
    if formula.trim_start().starts_with('=') {
        // As if it stood in a cell of its own, below and right of everything.
        engine.eval_formula(formula, (0, 1_000_000, 16_000)).into()
    } else {
        eval::typed_value(formula).into()
    }
}

/// Formats a number with an Excel number format code (`#,##0.00`, `d/m/bbbb`, ...).
pub fn format_value(n: f64, code: &str) -> String {
    format::format_number(n, code)
}

/// Converts a number into formal Thai currency wording (`BAHTTEXT`, compatible with Excel).
pub fn thai_baht_text(amount: f64) -> String {
    if amount.is_nan() || amount.is_infinite() {
        return "#NUM!".to_string();
    }
    let negative = amount < 0.0;
    let abs = amount.abs();
    let total_satang = (abs * 100.0).round() as u64;
    let baht = total_satang / 100;
    let satang = total_satang % 100;

    if baht == 0 && satang == 0 {
        return "ศูนย์บาทถ้วน".to_string();
    }

    let mut out = String::new();
    if negative {
        out.push_str("ลบ");
    }
    if baht > 0 {
        out.push_str(&number_to_thai_words(baht));
        out.push_str("บาท");
    }
    if satang == 0 {
        out.push_str("ถ้วน");
    } else {
        out.push_str(&number_to_thai_words(satang));
        out.push_str("สตางค์");
    }
    out
}

fn number_to_thai_words(mut n: u64) -> String {
    if n == 0 {
        return "ศูนย์".to_string();
    }
    const DIGITS: [&str; 10] = ["", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"];
    const UNITS: [&str; 6] = ["", "สิบ", "ร้อย", "พัน", "หมื่น", "แสน"];

    let mut groups = Vec::new();
    while n > 0 {
        groups.push(n % 1_000_000);
        n /= 1_000_000;
    }

    let mut result = String::new();
    for g_idx in (0..groups.len()).rev() {
        let group = groups[g_idx];
        if group == 0 {
            continue;
        }
        let s = group.to_string();
        let len = s.len();
        for (i, ch) in s.chars().enumerate() {
            let d = (ch as u8 - b'0') as usize;
            let pos = len - 1 - i;
            if d == 0 {
                continue;
            }
            if pos == 1 && d == 1 {
                result.push_str("สิบ");
            } else if pos == 1 && d == 2 {
                result.push_str("ยี่สิบ");
            } else if pos == 0 && d == 1 && len > 1 && group % 100 != 1 {
                result.push_str("เอ็ด");
            } else if pos == 0 && d == 1 && len > 1 {
                // e.g. 101 -> หนึ่งร้อยเอ็ด
                result.push_str("เอ็ด");
            } else {
                result.push_str(DIGITS[d]);
                result.push_str(UNITS[pos]);
            }
        }
        if g_idx > 0 {
            result.push_str("ล้าน");
        }
    }
    result
}


pub fn supported_function_names() -> Vec<&'static str> {
    functions::NAMES.to_vec()
}

#[cfg(test)]
mod tests;
