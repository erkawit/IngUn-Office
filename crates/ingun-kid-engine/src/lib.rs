use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CellValue {
    Number(f64),
    Text(String),
    Bool(bool),
    Empty,
    Error(String),
}

impl CellValue {
    pub fn as_number(&self) -> Result<f64, String> {
        match self {
            CellValue::Number(n) => Ok(*n),
            CellValue::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            CellValue::Empty => Ok(0.0),
            CellValue::Text(s) => s
                .trim()
                .replace(',', "")
                .parse::<f64>()
                .map_err(|_| "#VALUE!".to_string()),
            CellValue::Error(e) => Err(e.clone()),
        }
    }

    pub fn as_bool(&self) -> Result<bool, String> {
        match self {
            CellValue::Bool(b) => Ok(*b),
            CellValue::Number(n) => Ok(*n != 0.0),
            CellValue::Empty => Ok(false),
            CellValue::Text(s) => match s.trim().to_ascii_uppercase().as_str() {
                "TRUE" | "จริง" => Ok(true),
                "FALSE" | "เท็จ" => Ok(false),
                _ => Err("#VALUE!".to_string()),
            },
            CellValue::Error(e) => Err(e.clone()),
        }
    }

    pub fn display_string(&self) -> String {
        match self {
            CellValue::Number(n) => {
                if n.is_nan() || n.is_infinite() {
                    "#NUM!".to_string()
                } else if (n.fract()).abs() < 1e-10 {
                    format!("{}", n.round() as i64)
                } else {
                    let s = format!("{:.6}", n);
                    s.trim_end_matches('0').trim_end_matches('.').to_string()
                }
            }
            CellValue::Text(s) => s.clone(),
            CellValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            CellValue::Empty => String::new(),
            CellValue::Error(e) => e.clone(),
        }
    }
}

#[derive(Debug, Clone)]
enum Tok {
    Number(f64),
    Str(String),
    Ident(String),
    CellRef(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Amp,
    Percent,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LParen,
    RParen,
    Comma,
    Colon,
}

fn tokenize(input: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '+' => { out.push(Tok::Plus); i += 1; }
            '-' => { out.push(Tok::Minus); i += 1; }
            '*' => { out.push(Tok::Star); i += 1; }
            '/' => { out.push(Tok::Slash); i += 1; }
            '^' => { out.push(Tok::Caret); i += 1; }
            '&' => { out.push(Tok::Amp); i += 1; }
            '%' => { out.push(Tok::Percent); i += 1; }
            '(' => { out.push(Tok::LParen); i += 1; }
            ')' => { out.push(Tok::RParen); i += 1; }
            ',' => { out.push(Tok::Comma); i += 1; }
            ':' => { out.push(Tok::Colon); i += 1; }
            '=' => { out.push(Tok::Eq); i += 1; }
            '<' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    out.push(Tok::Le); i += 2;
                } else if i + 1 < chars.len() && chars[i + 1] == '>' {
                    out.push(Tok::Ne); i += 2;
                } else {
                    out.push(Tok::Lt); i += 1;
                }
            }
            '>' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    out.push(Tok::Ge); i += 2;
                } else {
                    out.push(Tok::Gt); i += 1;
                }
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                while i < chars.len() {
                    if chars[i] == '"' {
                        if i + 1 < chars.len() && chars[i + 1] == '"' {
                            s.push('"'); i += 2;
                        } else {
                            i += 1; break;
                        }
                    } else {
                        s.push(chars[i]); i += 1;
                    }
                }
                out.push(Tok::Str(s));
            }
            c if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                let n = s.parse::<f64>().map_err(|_| "#VALUE!".to_string())?;
                out.push(Tok::Number(n));
            }
            c if c.is_ascii_alphabetic() || c == '$' || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '$' || chars[i] == '_' || chars[i] == '.') {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let cleaned = raw.replace('$', "");
                if is_cell_ref(&cleaned) {
                    out.push(Tok::CellRef(cleaned.to_ascii_uppercase()));
                } else {
                    out.push(Tok::Ident(raw.to_ascii_uppercase()));
                }
            }
            _ => return Err("#NAME?".to_string()),
        }
    }
    Ok(out)
}

fn is_cell_ref(s: &str) -> bool {
    let Some(split) = s.find(|c: char| c.is_ascii_digit()) else {
        return false;
    };
    let letters = &s[..split];
    let digits = &s[split..];
    !letters.is_empty()
        && letters.len() <= 3
        && letters.chars().all(|c| c.is_ascii_alphabetic())
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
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

#[derive(Debug, Clone)]
enum ArgValue {
    Single(CellValue),
    Matrix(Vec<Vec<CellValue>>),
}

impl ArgValue {
    fn into_single(self) -> CellValue {
        match self {
            ArgValue::Single(v) => v,
            ArgValue::Matrix(rows) => rows
                .into_iter()
                .next()
                .and_then(|r| r.into_iter().next())
                .unwrap_or(CellValue::Empty),
        }
    }

    fn flatten_values(self) -> Vec<CellValue> {
        match self {
            ArgValue::Single(v) => vec![v],
            ArgValue::Matrix(rows) => rows.into_iter().flatten().collect(),
        }
    }
}

struct Evaluator<'a> {
    toks: Vec<Tok>,
    pos: usize,
    raw_cells: &'a BTreeMap<String, String>,
    cache: &'a mut BTreeMap<String, CellValue>,
    visiting: &'a mut HashSet<String>,
}

impl<'a> Evaluator<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn parse_comparison(&mut self) -> Result<CellValue, String> {
        let mut left = self.parse_concat()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Tok::Eq => "=",
                Tok::Ne => "<>",
                Tok::Lt => "<",
                Tok::Le => "<=",
                Tok::Gt => ">",
                Tok::Ge => ">=",
                _ => break,
            };
            self.next();
            let right = self.parse_concat()?;
            left = compare_values(&left, &right, op)?;
        }
        Ok(left)
    }

    fn parse_concat(&mut self) -> Result<CellValue, String> {
        let mut left = self.parse_add()?;
        while matches!(self.peek(), Some(Tok::Amp)) {
            self.next();
            let right = self.parse_add()?;
            left = CellValue::Text(format!("{}{}", left.display_string(), right.display_string()));
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<CellValue, String> {
        let mut left = self.parse_mul()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Plus => {
                    self.next();
                    let right = self.parse_mul()?;
                    left = CellValue::Number(left.as_number()? + right.as_number()?);
                }
                Tok::Minus => {
                    self.next();
                    let right = self.parse_mul()?;
                    left = CellValue::Number(left.as_number()? - right.as_number()?);
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<CellValue, String> {
        let mut left = self.parse_pow()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Star => {
                    self.next();
                    let right = self.parse_pow()?;
                    left = CellValue::Number(left.as_number()? * right.as_number()?);
                }
                Tok::Slash => {
                    self.next();
                    let right = self.parse_pow()?;
                    let denom = right.as_number()?;
                    if denom == 0.0 {
                        return Err("#DIV/0!".to_string());
                    }
                    left = CellValue::Number(left.as_number()? / denom);
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_pow(&mut self) -> Result<CellValue, String> {
        let mut base = self.parse_unary()?;
        while matches!(self.peek(), Some(Tok::Caret)) {
            self.next();
            let exp = self.parse_unary()?;
            base = CellValue::Number(base.as_number()?.powf(exp.as_number()?));
        }
        Ok(base)
    }

    fn parse_unary(&mut self) -> Result<CellValue, String> {
        match self.peek() {
            Some(Tok::Plus) => {
                self.next();
                Ok(CellValue::Number(self.parse_unary()?.as_number()?))
            }
            Some(Tok::Minus) => {
                self.next();
                Ok(CellValue::Number(-self.parse_unary()?.as_number()?))
            }
            _ => {
                let mut val = self.parse_primary()?;
                while matches!(self.peek(), Some(Tok::Percent)) {
                    self.next();
                    val = CellValue::Number(val.as_number()? / 100.0);
                }
                Ok(val)
            }
        }
    }

    fn eval_cell(&mut self, addr: &str) -> CellValue {
        let key = addr.to_ascii_uppercase();
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        if !self.visiting.insert(key.clone()) {
            return CellValue::Error("#CYCLE!".to_string());
        }
        let val = match self.raw_cells.get(&key) {
            Some(raw) => evaluate_raw(raw, self.raw_cells, self.cache, self.visiting),
            None => CellValue::Empty,
        };
        self.visiting.remove(&key);
        self.cache.insert(key, val.clone());
        val
    }

    fn parse_arg(&mut self) -> Result<ArgValue, String> {
        if let Some(Tok::CellRef(start)) = self.peek().cloned() {
            if matches!(self.toks.get(self.pos + 1), Some(Tok::Colon)) {
                if let Some(Tok::CellRef(end)) = self.toks.get(self.pos + 2).cloned() {
                    self.pos += 3;
                    let (r1, c1) = parse_addr(&start).ok_or("#REF!")?;
                    let (r2, c2) = parse_addr(&end).ok_or("#REF!")?;
                    let (rmin, rmax) = (r1.min(r2), r1.max(r2));
                    let (cmin, cmax) = (c1.min(c2), c1.max(c2));
                    let mut matrix = Vec::new();
                    for r in rmin..=rmax {
                        let mut row = Vec::new();
                        for c in cmin..=cmax {
                            row.push(self.eval_cell(&format_addr(r, c)));
                        }
                        matrix.push(row);
                    }
                    return Ok(ArgValue::Matrix(matrix));
                }
            }
        }
        Ok(ArgValue::Single(self.parse_comparison()?))
    }

    fn parse_primary(&mut self) -> Result<CellValue, String> {
        match self.next() {
            Some(Tok::Number(n)) => Ok(CellValue::Number(n)),
            Some(Tok::Str(s)) => Ok(CellValue::Text(s)),
            Some(Tok::CellRef(addr)) => Ok(self.eval_cell(&addr)),
            Some(Tok::LParen) => {
                let v = self.parse_comparison()?;
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return Err("#ERROR!".to_string());
                }
                Ok(v)
            }
            Some(Tok::Ident(name)) => {
                if name == "TRUE" {
                    return Ok(CellValue::Bool(true));
                }
                if name == "FALSE" {
                    return Ok(CellValue::Bool(false));
                }
                if !matches!(self.peek(), Some(Tok::LParen)) {
                    return Err("#NAME?".to_string());
                }
                self.next(); // '('
                let mut args = Vec::new();
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    loop {
                        args.push(self.parse_arg()?);
                        if matches!(self.peek(), Some(Tok::Comma)) {
                            self.next();
                        } else {
                            break;
                        }
                    }
                }
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return Err("#ERROR!".to_string());
                }
                call_function(&name, args)
            }
            _ => Err("#ERROR!".to_string()),
        }
    }
}

fn compare_values(a: &CellValue, b: &CellValue, op: &str) -> Result<CellValue, String> {
    let ord = match (a, b) {
        (CellValue::Number(x), CellValue::Number(y)) => x.partial_cmp(y),
        (CellValue::Bool(x), CellValue::Bool(y)) => x.partial_cmp(y),
        _ => {
            if let (Ok(x), Ok(y)) = (a.as_number(), b.as_number()) {
                x.partial_cmp(&y)
            } else {
                a.display_string()
                    .to_lowercase()
                    .partial_cmp(&b.display_string().to_lowercase())
            }
        }
    };
    let Some(o) = ord else {
        return Err("#VALUE!".to_string());
    };
    let res = match op {
        "=" => o == std::cmp::Ordering::Equal,
        "<>" => o != std::cmp::Ordering::Equal,
        "<" => o == std::cmp::Ordering::Less,
        "<=" => o != std::cmp::Ordering::Greater,
        ">" => o == std::cmp::Ordering::Greater,
        ">=" => o != std::cmp::Ordering::Less,
        _ => false,
    };
    Ok(CellValue::Bool(res))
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

fn nums_from_args(args: Vec<ArgValue>) -> Vec<f64> {
    let mut out = Vec::new();
    for a in args {
        for v in a.flatten_values() {
            if let CellValue::Number(n) = v {
                out.push(n);
            } else if let CellValue::Text(s) = v {
                if let Ok(n) = s.trim().replace(',', "").parse::<f64>() {
                    out.push(n);
                }
            }
        }
    }
    out
}

fn call_function(name: &str, args: Vec<ArgValue>) -> Result<CellValue, String> {
    match name {
        // Math & Aggregation
        "SUM" => Ok(CellValue::Number(nums_from_args(args).into_iter().sum())),
        "AVERAGE" | "AVG" => {
            let ns = nums_from_args(args);
            if ns.is_empty() { return Err("#DIV/0!".into()); }
            Ok(CellValue::Number(ns.iter().sum::<f64>() / ns.len() as f64))
        }
        "MIN" => {
            let ns = nums_from_args(args);
            Ok(CellValue::Number(ns.into_iter().fold(f64::INFINITY, f64::min)))
        }
        "MAX" => {
            let ns = nums_from_args(args);
            Ok(CellValue::Number(ns.into_iter().fold(f64::NEG_INFINITY, f64::max)))
        }
        "COUNT" => Ok(CellValue::Number(nums_from_args(args).len() as f64)),
        "COUNTA" => {
            let cnt = args
                .into_iter()
                .flat_map(ArgValue::flatten_values)
                .filter(|v| !matches!(v, CellValue::Empty) && !v.display_string().is_empty())
                .count();
            Ok(CellValue::Number(cnt as f64))
        }
        "MEDIAN" => {
            let mut ns = nums_from_args(args);
            if ns.is_empty() { return Err("#NUM!".into()); }
            ns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mid = ns.len() / 2;
            let m = if ns.len() % 2 == 1 { ns[mid] } else { (ns[mid - 1] + ns[mid]) / 2.0 };
            Ok(CellValue::Number(m))
        }
        "STDEV" | "STDEV.S" => {
            let ns = nums_from_args(args);
            if ns.len() < 2 { return Err("#DIV/0!".into()); }
            let mean = ns.iter().sum::<f64>() / ns.len() as f64;
            let var = ns.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (ns.len() - 1) as f64;
            Ok(CellValue::Number(var.sqrt()))
        }
        "PRODUCT" => Ok(CellValue::Number(nums_from_args(args).into_iter().product())),
        "ABS" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.abs())),
        "SQRT" => {
            let n = args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?;
            if n < 0.0 { return Err("#NUM!".into()); }
            Ok(CellValue::Number(n.sqrt()))
        }
        "POWER" => {
            let mut it = args.into_iter();
            let a = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let b = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            Ok(CellValue::Number(a.powf(b)))
        }
        "MOD" => {
            let mut it = args.into_iter();
            let a = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let b = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            if b == 0.0 { return Err("#DIV/0!".into()); }
            Ok(CellValue::Number(a % b))
        }
        "ROUND" => {
            let mut it = args.into_iter();
            let n = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let d = it.next().map(|a| a.into_single().as_number()).transpose()?.unwrap_or(0.0);
            let f = 10f64.powf(d);
            Ok(CellValue::Number((n * f).round() / f))
        }
        "ROUNDUP" | "CEILING" => {
            let n = args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?;
            Ok(CellValue::Number(n.ceil()))
        }
        "ROUNDDOWN" | "FLOOR" | "INT" => {
            let n = args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?;
            Ok(CellValue::Number(n.floor()))
        }
        "PI" => Ok(CellValue::Number(std::f64::consts::PI)),
        "LN" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.ln())),
        "LOG10" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.log10())),
        "EXP" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.exp())),
        "SIN" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.sin())),
        "COS" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.cos())),
        "TAN" => Ok(CellValue::Number(args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?.tan())),

        // Financial
        "PMT" => {
            let mut it = args.into_iter();
            let rate = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let nper = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let pv = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            if rate == 0.0 {
                return Ok(CellValue::Number(-pv / nper));
            }
            let pmt = -pv * (rate * (1.0 + rate).powf(nper)) / ((1.0 + rate).powf(nper) - 1.0);
            Ok(CellValue::Number(pmt))
        }
        "FV" => {
            let mut it = args.into_iter();
            let rate = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let nper = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let pmt = it.next().ok_or("#VALUE!")?.into_single().as_number()?;
            let pv = it.next().map(|a| a.into_single().as_number()).transpose()?.unwrap_or(0.0);
            let fv = if rate == 0.0 {
                -(pv + pmt * nper)
            } else {
                -(pv * (1.0 + rate).powf(nper) + pmt * (((1.0 + rate).powf(nper) - 1.0) / rate))
            };
            Ok(CellValue::Number(fv))
        }

        // Logical
        "IF" => {
            let mut it = args.into_iter();
            let cond = it.next().ok_or("#VALUE!")?.into_single().as_bool()?;
            let t_val = it.next().map(ArgValue::into_single).unwrap_or(CellValue::Bool(true));
            let f_val = it.next().map(ArgValue::into_single).unwrap_or(CellValue::Bool(false));
            Ok(if cond { t_val } else { f_val })
        }
        "IFERROR" => {
            let mut it = args.into_iter();
            let v = it.next().map(ArgValue::into_single).unwrap_or(CellValue::Empty);
            let fallback = it.next().map(ArgValue::into_single).unwrap_or(CellValue::Empty);
            Ok(if matches!(v, CellValue::Error(_)) { fallback } else { v })
        }
        "AND" => {
            let vals: Vec<CellValue> = args.into_iter().flat_map(ArgValue::flatten_values).collect();
            for v in vals {
                if !v.as_bool()? { return Ok(CellValue::Bool(false)); }
            }
            Ok(CellValue::Bool(true))
        }
        "OR" => {
            let vals: Vec<CellValue> = args.into_iter().flat_map(ArgValue::flatten_values).collect();
            for v in vals {
                if v.as_bool()? { return Ok(CellValue::Bool(true)); }
            }
            Ok(CellValue::Bool(false))
        }
        "NOT" => {
            let b = args.into_iter().next().ok_or("#VALUE!")?.into_single().as_bool()?;
            Ok(CellValue::Bool(!b))
        }

        // Lookup & Conditional
        "COUNTIF" => {
            let mut it = args.into_iter();
            let vals = it.next().ok_or("#VALUE!")?.flatten_values();
            let crit = it.next().ok_or("#VALUE!")?.into_single().display_string();
            let cnt = vals.iter().filter(|v| matches_criteria(v, &crit)).count();
            Ok(CellValue::Number(cnt as f64))
        }
        "SUMIF" => {
            let mut it = args.into_iter();
            let range = it.next().ok_or("#VALUE!")?.flatten_values();
            let crit = it.next().ok_or("#VALUE!")?.into_single().display_string();
            let sum_range = it.next().map(ArgValue::flatten_values).unwrap_or_else(|| range.clone());
            let mut total = 0.0;
            for (idx, v) in range.iter().enumerate() {
                if matches_criteria(v, &crit) {
                    if let Some(sv) = sum_range.get(idx) {
                        total += sv.as_number().unwrap_or(0.0);
                    }
                }
            }
            Ok(CellValue::Number(total))
        }
        "VLOOKUP" => {
            let mut it = args.into_iter();
            let key = it.next().ok_or("#VALUE!")?.into_single().display_string();
            let table = match it.next().ok_or("#VALUE!")? {
                ArgValue::Matrix(m) => m,
                _ => return Err("#VALUE!".into()),
            };
            let col_idx = it.next().ok_or("#VALUE!")?.into_single().as_number()? as usize;
            if col_idx == 0 { return Err("#VALUE!".into()); }
            for row in table {
                if let Some(first) = row.first() {
                    if first.display_string().eq_ignore_ascii_case(&key) {
                        return Ok(row.get(col_idx - 1).cloned().unwrap_or(CellValue::Error("#REF!".into())));
                    }
                }
            }
            Err("#N/A".into())
        }

        // Text & Thai
        "LEN" => {
            let s = args.into_iter().next().ok_or("#VALUE!")?.into_single().display_string();
            Ok(CellValue::Number(s.chars().count() as f64))
        }
        "UPPER" => Ok(CellValue::Text(args.into_iter().next().ok_or("#VALUE!")?.into_single().display_string().to_uppercase())),
        "LOWER" => Ok(CellValue::Text(args.into_iter().next().ok_or("#VALUE!")?.into_single().display_string().to_lowercase())),
        "TRIM" => Ok(CellValue::Text(args.into_iter().next().ok_or("#VALUE!")?.into_single().display_string().split_whitespace().collect::<Vec<_>>().join(" "))),
        "CONCAT" | "CONCATENATE" => {
            let out: String = args
                .into_iter()
                .flat_map(ArgValue::flatten_values)
                .map(|v| v.display_string())
                .collect();
            Ok(CellValue::Text(out))
        }
        "LEFT" => {
            let mut it = args.into_iter();
            let s = it.next().ok_or("#VALUE!")?.into_single().display_string();
            let n = it.next().map(|a| a.into_single().as_number()).transpose()?.unwrap_or(1.0).max(0.0) as usize;
            Ok(CellValue::Text(s.chars().take(n).collect()))
        }
        "RIGHT" => {
            let mut it = args.into_iter();
            let s = it.next().ok_or("#VALUE!")?.into_single().display_string();
            let n = it.next().map(|a| a.into_single().as_number()).transpose()?.unwrap_or(1.0).max(0.0) as usize;
            let chars: Vec<char> = s.chars().collect();
            let start = chars.len().saturating_sub(n);
            Ok(CellValue::Text(chars[start..].iter().collect()))
        }
        "MID" => {
            let mut it = args.into_iter();
            let s = it.next().ok_or("#VALUE!")?.into_single().display_string();
            let start = it.next().ok_or("#VALUE!")?.into_single().as_number()?.max(1.0) as usize - 1;
            let len = it.next().ok_or("#VALUE!")?.into_single().as_number()?.max(0.0) as usize;
            Ok(CellValue::Text(s.chars().skip(start).take(len).collect()))
        }
        "BAHTTEXT" => {
            let n = args.into_iter().next().ok_or("#VALUE!")?.into_single().as_number()?;
            Ok(CellValue::Text(thai_baht_text(n)))
        }
        "TEXT" => {
            let mut it = args.into_iter();
            let v = it.next().ok_or("#VALUE!")?.into_single();
            let fmt = it.next().map(|a| a.into_single().display_string()).unwrap_or_default();
            if fmt.contains("0.00") {
                Ok(CellValue::Text(format!("{:.2}", v.as_number()?)))
            } else {
                Ok(CellValue::Text(v.display_string()))
            }
        }
        "ISNUMBER" => Ok(CellValue::Bool(matches!(args.into_iter().next().map(ArgValue::into_single), Some(CellValue::Number(_))))),
        "ISTEXT" => Ok(CellValue::Bool(matches!(args.into_iter().next().map(ArgValue::into_single), Some(CellValue::Text(_))))),
        "ISBLANK" => Ok(CellValue::Bool(matches!(args.into_iter().next().map(ArgValue::into_single), Some(CellValue::Empty)))),
        _ => Err("#NAME?".to_string()),
    }
}

fn matches_criteria(val: &CellValue, criteria: &str) -> bool {
    let c = criteria.trim();
    for op in [">=", "<=", "<>", ">", "<", "="] {
        if let Some(rest) = c.strip_prefix(op) {
            if let Ok(target) = rest.trim().parse::<f64>() {
                if let Ok(num) = val.as_number() {
                    return match op {
                        ">=" => num >= target,
                        "<=" => num <= target,
                        "<>" => (num - target).abs() > 1e-9,
                        ">" => num > target,
                        "<" => num < target,
                        "=" => (num - target).abs() <= 1e-9,
                        _ => false,
                    };
                }
            }
        }
    }
    val.display_string().eq_ignore_ascii_case(c)
}

pub fn evaluate_raw(
    raw: &str,
    raw_cells: &BTreeMap<String, String>,
    cache: &mut BTreeMap<String, CellValue>,
    visiting: &mut HashSet<String>,
) -> CellValue {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return CellValue::Empty;
    }
    if let Some(expr) = trimmed.strip_prefix('=') {
        let toks = match tokenize(expr) {
            Ok(t) => t,
            Err(e) => return CellValue::Error(e),
        };
        let mut ev = Evaluator {
            toks,
            pos: 0,
            raw_cells,
            cache,
            visiting,
        };
        return match ev.parse_comparison() {
            Ok(v) => v,
            Err(e) => CellValue::Error(e),
        };
    }
    if let Ok(n) = trimmed.replace(',', "").parse::<f64>() {
        return CellValue::Number(n);
    }
    if trimmed.eq_ignore_ascii_case("TRUE") {
        return CellValue::Bool(true);
    }
    if trimmed.eq_ignore_ascii_case("FALSE") {
        return CellValue::Bool(false);
    }
    CellValue::Text(raw.to_string())
}

/// Evaluates an entire sheet's formulas and returns formatted display strings for every cell.
pub fn recalculate_sheet(raw_cells: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let normalized: BTreeMap<String, String> = raw_cells
        .iter()
        .map(|(k, v)| (k.trim().to_ascii_uppercase(), v.clone()))
        .collect();
    let mut cache: BTreeMap<String, CellValue> = BTreeMap::new();
    let mut visiting = HashSet::new();
    let mut out = BTreeMap::new();
    for (addr, raw) in &normalized {
        let v = if let Some(cached) = cache.get(addr) {
            cached.clone()
        } else {
            visiting.insert(addr.clone());
            let res = evaluate_raw(raw, &normalized, &mut cache, &mut visiting);
            visiting.remove(addr);
            cache.insert(addr.clone(), res.clone());
            res
        };
        out.insert(addr.clone(), v.display_string());
    }
    out
}

pub fn supported_function_names() -> Vec<&'static str> {
    vec![
        "SUM", "AVERAGE", "AVG", "MIN", "MAX", "COUNT", "COUNTA", "MEDIAN", "STDEV", "PRODUCT",
        "ABS", "SQRT", "POWER", "MOD", "ROUND", "ROUNDUP", "ROUNDDOWN", "CEILING", "FLOOR", "INT",
        "PI", "LN", "LOG10", "EXP", "SIN", "COS", "TAN", "PMT", "FV", "IF", "IFERROR", "AND", "OR",
        "NOT", "COUNTIF", "SUMIF", "VLOOKUP", "LEN", "UPPER", "LOWER", "TRIM", "CONCAT",
        "CONCATENATE", "LEFT", "RIGHT", "MID", "BAHTTEXT", "TEXT", "ISNUMBER", "ISTEXT", "ISBLANK",
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_excel_formulas_and_bahttext() {
        let mut cells = BTreeMap::new();
        cells.insert("A1".into(), "459".into());
        cells.insert("A2".into(), "459".into());
        cells.insert("A3".into(), "459".into());
        cells.insert("B1".into(), "=SUM(A1:A3)".into());
        cells.insert("B2".into(), "=AVERAGE(A1:A3)".into());
        cells.insert("B3".into(), "=IF(B1>1000,\"คุ้มค่า\",\"ปกติ\")".into());
        cells.insert("B4".into(), "=BAHTTEXT(1090)".into());
        cells.insert("B5".into(), "=ROUND(1090*0.07,2)".into());
        cells.insert("B6".into(), "=SUMIF(A1:A3,\">400\")".into());

        let res = recalculate_sheet(&cells);
        assert_eq!(res.get("B1").unwrap(), "1377");
        assert_eq!(res.get("B2").unwrap(), "459");
        assert_eq!(res.get("B3").unwrap(), "คุ้มค่า");
        assert_eq!(res.get("B4").unwrap(), "หนึ่งพันเก้าสิบบาทถ้วน");
        assert_eq!(res.get("B5").unwrap(), "76.3");
        assert_eq!(res.get("B6").unwrap(), "1377");
    }

    #[test]
    fn handles_cycle_and_div_zero() {
        let mut cells = BTreeMap::new();
        cells.insert("A1".into(), "=B1+1".into());
        cells.insert("B1".into(), "=A1+1".into());
        cells.insert("C1".into(), "=10/0".into());
        let res = recalculate_sheet(&cells);
        assert_eq!(res.get("A1").unwrap(), "#CYCLE!");
        assert_eq!(res.get("C1").unwrap(), "#DIV/0!");
    }

    #[test]
    fn bahttext_edge_cases() {
        assert_eq!(thai_baht_text(0.0), "ศูนย์บาทถ้วน");
        assert_eq!(thai_baht_text(459.0), "สี่ร้อยห้าสิบเก้าบาทถ้วน");
        assert_eq!(thai_baht_text(21.25), "ยี่สิบเอ็ดบาทยี่สิบห้าสตางค์");
    }
}
