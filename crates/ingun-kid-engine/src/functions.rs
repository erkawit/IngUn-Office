//! Excel's worksheet functions. Each follows Microsoft's description of the function,
//! including how it treats text, logical values, empty cells and errors.

use crate::dates;
use crate::eval::{as_grid, compare, map1, Engine};
use crate::format::{format_number, format_text, round_half_away};
use crate::parse::{Expr, RangeRef};
use crate::value::{general, parse_number_text, ErrKind, Value, R};

pub fn call(e: &mut Engine, name: &str, args: &[Expr]) -> Value {
    match call_inner(e, name, args) {
        Ok(v) => v,
        Err(k) => Value::Error(k),
    }
}

// ----------------------------------------------------------------------------- helpers

fn need(args: &[Expr], min: usize, max: usize) -> R<()> {
    if args.len() < min || args.len() > max {
        Err(ErrKind::Value) // Excel will not even take the formula; #VALUE! is the nearest.
    } else {
        Ok(())
    }
}

fn given(args: &[Expr], i: usize) -> bool {
    args.get(i).map_or(false, |a| *a != Expr::Missing)
}

fn scal(e: &mut Engine, x: &Expr) -> R<Value> {
    match e.scalar(x) {
        Value::Error(k) => Err(k),
        v => Ok(v),
    }
}

fn num(e: &mut Engine, x: &Expr) -> R<f64> {
    scal(e, x)?.to_number()
}

fn opt_num(e: &mut Engine, args: &[Expr], i: usize, d: f64) -> R<f64> {
    if given(args, i) {
        num(e, &args[i])
    } else {
        Ok(d)
    }
}

fn text(e: &mut Engine, x: &Expr) -> R<String> {
    scal(e, x)?.to_text()
}

fn boolean(e: &mut Engine, x: &Expr) -> R<bool> {
    scal(e, x)?.to_bool()
}

fn opt_bool(e: &mut Engine, args: &[Expr], i: usize, d: bool) -> R<bool> {
    if given(args, i) {
        boolean(e, &args[i])
    } else {
        Ok(d)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// SUM, AVERAGE, MAX...: cells with text or TRUE/FALSE are skipped.
    Plain,
    /// AVERAGEA, MAXA...: text in cells counts as 0, TRUE as 1.
    A,
}

fn numbers(e: &mut Engine, args: &[Expr], mode: Mode) -> R<Vec<f64>> {
    let mut out = Vec::new();
    for x in args {
        if *x == Expr::Missing {
            out.push(0.0);
            continue;
        }
        let a = e.arg(x);
        match a.value {
            Value::Array(rows) => {
                for v in rows.iter().flatten() {
                    match v {
                        Value::Number(n) => out.push(*n),
                        Value::Error(k) => return Err(*k),
                        Value::Bool(b) if mode == Mode::A => out.push(if *b { 1.0 } else { 0.0 }),
                        Value::Text(_) if mode == Mode::A => out.push(0.0),
                        _ => {}
                    }
                }
            }
            v if a.from_ref => match v {
                Value::Number(n) => out.push(n),
                Value::Error(k) => return Err(k),
                Value::Bool(b) if mode == Mode::A => out.push(if b { 1.0 } else { 0.0 }),
                Value::Text(_) if mode == Mode::A => out.push(0.0),
                _ => {}
            },
            Value::Empty => {}
            v => out.push(v.to_number()?),
        }
    }
    Ok(out)
}

/// Every value of the arguments, cells and arrays laid out in order.
fn values(e: &mut Engine, args: &[Expr]) -> Vec<Value> {
    let mut out = Vec::new();
    for x in args {
        match e.eval(x) {
            Value::Array(rows) => out.extend(rows.into_iter().flatten()),
            v => out.push(v),
        }
    }
    out
}

fn grid(e: &mut Engine, x: &Expr) -> Vec<Vec<Value>> {
    as_grid(e.eval(x))
}

#[allow(dead_code)]
fn first_error(vals: &[Value]) -> R<()> {
    for v in vals {
        if let Value::Error(k) = v {
            return Err(*k);
        }
    }
    Ok(())
}

/// Calls `f` with the arguments' values; where an argument is an array (a range inside
/// SUMPRODUCT, say), `f` is applied to each item, as Excel does in array formulas.
fn lifted(e: &mut Engine, args: &[Expr], f: impl Fn(&[Value]) -> R<Value>) -> R<Value> {
    let vals: Vec<Value> = args.iter().map(|a| e.eval(a)).collect();
    let arrays: Vec<&Vec<Vec<Value>>> = vals.iter().filter_map(|v| if let Value::Array(a) = v { Some(a) } else { None }).collect();
    if arrays.is_empty() {
        return f(&vals);
    }
    let rows = arrays.iter().map(|a| a.len()).max().unwrap_or(1);
    let cols = arrays.iter().map(|a| a.first().map_or(1, |r| r.len())).max().unwrap_or(1);
    let mut out = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut row = Vec::with_capacity(cols);
        for c in 0..cols {
            let item: Vec<Value> = vals
                .iter()
                .map(|v| match v {
                    Value::Array(a) => {
                        let rr = if a.len() == 1 { 0 } else { r };
                        let cc = if a[0].len() == 1 { 0 } else { c };
                        a.get(rr).and_then(|x| x.get(cc)).cloned().unwrap_or(Value::Error(ErrKind::NA))
                    }
                    v => v.clone(),
                })
                .collect();
            row.push(f(&item).unwrap_or_else(Value::Error));
        }
        out.push(row);
    }
    Ok(Value::Array(out))
}

fn vn(v: &Value) -> R<f64> {
    v.to_number()
}
fn vt(v: &Value) -> R<String> {
    v.to_text()
}
fn vopt(v: Option<&Value>, d: f64) -> R<f64> {
    match v {
        None | Some(Value::Empty) => Ok(d),
        Some(v) => v.to_number(),
    }
}

// ----------------------------------------------------------------------------- criteria

/// A condition as COUNTIF, SUMIF and the ...IFS functions take it: 5, ">=10", "<>",
/// "ab*", "=", "?at", with ~ before a wildcard to mean the character itself.
struct Criteria {
    op: &'static str,
    target: Value,
}

fn criteria(v: &Value) -> Criteria {
    match v {
        Value::Text(s) => {
            for op in ["<=", ">=", "<>", "<", ">", "="] {
                if let Some(rest) = s.strip_prefix(op) {
                    return Criteria { op, target: criteria_operand(rest) };
                }
            }
            Criteria { op: "=", target: criteria_operand(s) }
        }
        Value::Empty => Criteria { op: "=", target: Value::Text(String::new()) },
        v => Criteria { op: "=", target: v.clone() },
    }
}

fn criteria_operand(s: &str) -> Value {
    if s.is_empty() {
        return Value::Text(String::new());
    }
    if let Some(n) = parse_number_text(s) {
        return Value::Number(n);
    }
    match s.to_uppercase().as_str() {
        "TRUE" => Value::Bool(true),
        "FALSE" => Value::Bool(false),
        _ => Value::Text(s.to_string()),
    }
}

fn matches(c: &Criteria, v: &Value) -> bool {
    use std::cmp::Ordering::*;
    match &c.target {
        Value::Text(t) if t.is_empty() => {
            // "=" or "" match empty cells; "<>" matches cells that are not empty.
            let empty = matches!(v, Value::Empty) || matches!(v, Value::Text(s) if s.is_empty());
            return match c.op {
                "=" => empty,
                "<>" => !matches!(v, Value::Empty),
                _ => false,
            };
        }
        Value::Number(n) => {
            let cell = match v {
                Value::Number(x) => Some(*x),
                Value::Text(s) if c.op == "=" || c.op == "<>" => parse_number_text(s),
                _ => None,
            };
            let Some(x) = cell else { return c.op == "<>" };
            let o = compare(&Value::Number(x), &Value::Number(*n));
            return match c.op {
                "=" => o == Equal,
                "<>" => o != Equal,
                "<" => o == Less,
                "<=" => o != Greater,
                ">" => o == Greater,
                _ => o != Less,
            };
        }
        Value::Bool(b) => {
            let eq = matches!(v, Value::Bool(x) if x == b);
            return match c.op {
                "=" => eq,
                "<>" => !eq,
                _ => false,
            };
        }
        Value::Text(t) => {
            let Value::Text(s) = v else {
                return c.op == "<>";
            };
            match c.op {
                "=" => wildcard(t, s),
                "<>" => !wildcard(t, s),
                op => {
                    let o = s.to_lowercase().cmp(&t.to_lowercase());
                    match op {
                        "<" => o == Less,
                        "<=" => o != Greater,
                        ">" => o == Greater,
                        _ => o != Less,
                    }
                }
            }
        }
        _ => false,
    }
}

/// Excel wildcards: * any run, ? one character, ~ takes the next character as it is.
/// Matching ignores case and covers the whole text.
pub fn wildcard(pattern: &str, s: &str) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum P {
        Any,
        One,
        Ch(char),
    }
    let mut pat = Vec::new();
    let mut it = pattern.chars().flat_map(char::to_lowercase).peekable();
    while let Some(ch) = it.next() {
        match ch {
            '~' => {
                if let Some(n) = it.next() {
                    pat.push(P::Ch(n));
                }
            }
            '*' => pat.push(P::Any),
            '?' => pat.push(P::One),
            c => pat.push(P::Ch(c)),
        }
    }
    let txt: Vec<char> = s.chars().flat_map(char::to_lowercase).collect();
    // Classic two-pointer glob match.
    let (mut p, mut t, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while t < txt.len() {
        if p < pat.len() && (pat[p] == P::One || pat[p] == P::Ch(txt[t])) {
            p += 1;
            t += 1;
        } else if p < pat.len() && pat[p] == P::Any {
            star = Some(p);
            mark = t;
            p += 1;
        } else if let Some(sp) = star {
            p = sp + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    while p < pat.len() && pat[p] == P::Any {
        p += 1;
    }
    p == pat.len()
}

fn has_wild(s: &str) -> bool {
    s.contains(['*', '?', '~'])
}

/// The cells of a range argument (for the ...IF functions), or the array it gives.
fn range_grid(e: &mut Engine, x: &Expr) -> Vec<Vec<Value>> {
    grid(e, x)
}

/// For SUMIF(range, criteria, sum_range): the sum range has the shape of the first
/// range, starting at its own top-left cell.
fn resize_like(e: &mut Engine, x: &Expr, rows: usize, cols: usize) -> Vec<Vec<Value>> {
    if matches!(x, Expr::Range(_) | Expr::Ref(_)) {
        let rr = match x {
            Expr::Range(r) => r.clone(),
            Expr::Ref(c) => RangeRef { sheet: c.sheet.clone(), row1: c.row, col1: c.col, row2: c.row, col2: c.col },
            _ => unreachable!(),
        };
        let shaped = RangeRef { sheet: rr.sheet.clone(), row1: rr.row1, col1: rr.col1, row2: rr.row1 + rows as u32 - 1, col2: rr.col1 + cols as u32 - 1 };
        return as_grid(e.range(&shaped));
    }
    grid(e, x)
}

fn ifs_mask(e: &mut Engine, pairs: &[Expr]) -> R<(usize, usize, Vec<bool>)> {
    if pairs.len() % 2 != 0 || pairs.is_empty() {
        return Err(ErrKind::Value);
    }
    let mut shape: Option<(usize, usize)> = None;
    let mut mask: Vec<bool> = Vec::new();
    for p in pairs.chunks(2) {
        let g = range_grid(e, &p[0]);
        let c = criteria(&scal_any(e, &p[1]));
        let (r, cc) = (g.len(), g[0].len());
        match shape {
            None => {
                shape = Some((r, cc));
                mask = vec![true; r * cc];
            }
            Some(s) if s != (r, cc) => return Err(ErrKind::Value),
            _ => {}
        }
        for (i, v) in g.iter().flatten().enumerate() {
            if mask[i] && !matches(&c, v) {
                mask[i] = false;
            }
        }
    }
    let (r, c) = shape.unwrap();
    Ok((r, c, mask))
}

/// The criteria argument: errors are kept as values to be compared.
fn scal_any(e: &mut Engine, x: &Expr) -> Value {
    e.scalar(x)
}

// ----------------------------------------------------------------------------- statistics

fn mean(v: &[f64]) -> R<f64> {
    if v.is_empty() {
        Err(ErrKind::Div0)
    } else {
        Ok(v.iter().sum::<f64>() / v.len() as f64)
    }
}

fn variance(v: &[f64], sample: bool) -> R<f64> {
    let n = v.len();
    if n == 0 || (sample && n < 2) {
        return Err(ErrKind::Div0);
    }
    let m = mean(v)?;
    let ss: f64 = v.iter().map(|x| (x - m).powi(2)).sum();
    Ok(ss / if sample { (n - 1) as f64 } else { n as f64 })
}

fn percentile_inc(v: &mut Vec<f64>, k: f64) -> R<f64> {
    if v.is_empty() || !(0.0..=1.0).contains(&k) {
        return Err(ErrKind::Num);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let h = (v.len() - 1) as f64 * k;
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    Ok(v[lo] + (h - lo as f64) * (v[hi] - v[lo]))
}

// ----------------------------------------------------------------------------- lookup

/// MATCH-style search in a list. `mode`: 0 exact, 1 largest <= (sorted up),
/// -1 smallest >= (sorted down). Returns the position from 0.
fn lookup_pos(list: &[Value], key: &Value, mode: i32) -> Option<usize> {
    use std::cmp::Ordering::*;
    let same_kind = |v: &Value| match (key, v) {
        (Value::Number(_), Value::Number(_)) | (Value::Text(_), Value::Text(_)) | (Value::Bool(_), Value::Bool(_)) => true,
        _ => false,
    };
    match mode {
        0 => {
            if let Value::Text(k) = key {
                if has_wild(k) {
                    return list.iter().position(|v| matches!(v, Value::Text(s) if wildcard(k, s)));
                }
            }
            list.iter().position(|v| same_kind(v) && compare(v, key) == Equal)
        }
        1 => {
            // Binary search, as Excel does, over values of the same kind.
            let (mut lo, mut hi) = (0usize, list.len());
            let mut found = None;
            while lo < hi {
                let mid = (lo + hi) / 2;
                // Skip to a value of the key's kind.
                let mut m = mid;
                while m < hi && !same_kind(&list[m]) {
                    m += 1;
                }
                if m == hi {
                    hi = mid;
                    continue;
                }
                if compare(&list[m], key) != Greater {
                    found = Some(m);
                    lo = m + 1;
                } else {
                    hi = mid;
                }
            }
            found
        }
        _ => {
            let mut found = None;
            for (i, v) in list.iter().enumerate() {
                if !same_kind(v) {
                    continue;
                }
                if compare(v, key) != Less {
                    found = Some(i);
                } else {
                    break;
                }
            }
            found
        }
    }
}

// ----------------------------------------------------------------------------- financial

fn fv_calc(rate: f64, nper: f64, pmt: f64, pv: f64, typ: f64) -> f64 {
    if rate == 0.0 {
        -(pv + pmt * nper)
    } else {
        let f = (1.0 + rate).powf(nper);
        -(pv * f + pmt * (1.0 + rate * typ) * (f - 1.0) / rate)
    }
}

fn pmt_calc(rate: f64, nper: f64, pv: f64, fv: f64, typ: f64) -> f64 {
    if rate == 0.0 {
        -(pv + fv) / nper
    } else {
        let f = (1.0 + rate).powf(nper);
        -(rate * (pv * f + fv)) / ((1.0 + rate * typ) * (f - 1.0))
    }
}

fn ipmt_calc(rate: f64, per: f64, nper: f64, pv: f64, fv: f64, typ: f64) -> f64 {
    let pmt = pmt_calc(rate, nper, pv, fv, typ);
    if per == 1.0 && typ == 1.0 {
        return 0.0;
    }
    let mut ip = fv_calc(rate, per - 1.0, pmt, pv, typ) * rate;
    if typ == 1.0 {
        ip /= 1.0 + rate;
    }
    ip
}

// ----------------------------------------------------------------------------- text

fn proper(s: &str) -> String {
    let mut out = String::new();
    let mut prev_letter = false;
    for ch in s.chars() {
        if ch.is_alphabetic() {
            if prev_letter {
                out.extend(ch.to_lowercase());
            } else {
                out.extend(ch.to_uppercase());
            }
            prev_letter = true;
        } else {
            out.push(ch);
            prev_letter = false;
        }
    }
    out
}

fn excel_trim(s: &str) -> String {
    // Excel's TRIM removes ASCII spaces only, leaving one between words.
    s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn fixed(n: f64, d: i32, no_commas: bool) -> String {
    let r = round_half_away(n, d);
    let dd = d.max(0) as usize;
    let fmt = if no_commas { format!("0{}", if dd > 0 { format!(".{}", "0".repeat(dd)) } else { String::new() }) } else { format!("#,##0{}", if dd > 0 { format!(".{}", "0".repeat(dd)) } else { String::new() }) };
    format_number(r, &fmt)
}

fn char_index(s: &str, pos_chars: usize) -> usize {
    s.char_indices().nth(pos_chars).map(|(i, _)| i).unwrap_or(s.len())
}

// ----------------------------------------------------------------------------- the list

pub const NAMES: &[&str] = &[
    "ABS", "ACOS", "AND", "ASIN", "ATAN", "ATAN2", "AVERAGE", "AVERAGEA", "AVERAGEIF", "AVERAGEIFS", "BAHTTEXT", "CEILING", "CEILING.MATH", "CHAR", "CHOOSE",
    "CLEAN", "CODE", "COLUMN", "COLUMNS", "COMBIN", "CONCAT", "CONCATENATE", "COS", "COUNT", "COUNTA", "COUNTBLANK", "COUNTIF", "COUNTIFS", "DATE", "DATEDIF",
    "DATEVALUE", "DAY", "DAYS", "DEGREES", "EDATE", "EOMONTH", "ERROR.TYPE", "EVEN", "EXACT", "EXP", "FACT", "FALSE", "FIND", "FIXED", "FLOOR", "FLOOR.MATH",
    "FV", "GCD", "HLOOKUP", "HOUR", "IF", "IFERROR", "IFNA", "IFS", "INDEX", "INT", "IPMT", "IRR", "ISBLANK", "ISERR", "ISERROR", "ISEVEN", "ISLOGICAL",
    "ISNA", "ISNONTEXT", "ISNUMBER", "ISODD", "ISTEXT", "LARGE", "LCM", "LEFT", "LEN", "LN", "LOG", "LOG10", "LOOKUP", "LOWER", "MATCH", "MAX", "MAXA",
    "MAXIFS", "MEDIAN", "MID", "MIN", "MINA", "MINIFS", "MINUTE", "MOD", "MODE", "MODE.SNGL", "MONTH", "MROUND", "N", "NA", "NETWORKDAYS", "NOT", "NOW",
    "NPER", "NPV", "NUMBERVALUE", "ODD", "OR", "PERCENTILE", "PERCENTILE.INC", "PERMUT", "PI", "PMT", "POWER", "PPMT", "PRODUCT", "PROPER", "PV",
    "QUARTILE", "QUARTILE.INC", "QUOTIENT", "RADIANS", "RAND", "RANDBETWEEN", "RANK", "RANK.AVG", "RANK.EQ", "RATE", "REPLACE", "REPT", "RIGHT", "ROUND",
    "ROUNDDOWN", "ROUNDUP", "ROW", "ROWS", "SEARCH", "SECOND", "SIGN", "SIN", "SMALL", "SQRT", "STDEV", "STDEV.P", "STDEV.S", "STDEVP", "SUBSTITUTE",
    "SUBTOTAL", "SUM", "SUMIF", "SUMIFS", "SUMPRODUCT", "SUMSQ", "SWITCH", "T", "TAN", "TEXT", "TEXTJOIN", "TIME", "TIMEVALUE", "TODAY", "TRIM", "TRUE",
    "TRUNC", "TYPE", "UNICHAR", "UNICODE", "UPPER", "VALUE", "VAR", "VAR.P", "VAR.S", "VARP", "VLOOKUP", "WEEKDAY", "WEEKNUM", "WORKDAY", "XLOOKUP", "XOR",
    "YEAR", "YEARFRAC",
];

fn call_inner(e: &mut Engine, name: &str, a: &[Expr]) -> R<Value> {
    match name {
        // ------------------------------------------------------------- logical
        "TRUE" => Ok(Value::Bool(true)),
        "FALSE" => Ok(Value::Bool(false)),
        "IF" => {
            need(a, 1, 3)?;
            let c = e.eval(&a[0]);
            if let Value::Array(_) = c {
                // IF on an array (inside SUMPRODUCT or an array formula).
                let t = if given(a, 1) { e.eval(&a[1]) } else { Value::Bool(true) };
                let f = if a.len() > 2 { if given(a, 2) { e.eval(&a[2]) } else { Value::Number(0.0) } } else { Value::Bool(false) };
                return Ok(crate::eval::map2(crate::eval::map2(c, t, |c, t| Value::Array(vec![vec![c.clone(), t.clone()]])), f, |ct, f| {
                    let Value::Array(x) = ct else { return Value::Error(ErrKind::Value) };
                    match x[0][0].to_bool() {
                        Ok(true) => x[0][1].clone(),
                        Ok(false) => f.clone(),
                        Err(k) => Value::Error(k),
                    }
                }));
            }
            let cond = c.to_bool()?;
            if cond {
                Ok(if a.len() > 1 { if given(a, 1) { e.eval(&a[1]) } else { Value::Number(0.0) } } else { Value::Bool(true) })
            } else if a.len() > 2 {
                Ok(if given(a, 2) { e.eval(&a[2]) } else { Value::Number(0.0) })
            } else {
                Ok(Value::Bool(false))
            }
        }
        "IFS" => {
            if a.len() < 2 || a.len() % 2 != 0 {
                return Err(ErrKind::Value);
            }
            for p in a.chunks(2) {
                if boolean(e, &p[0])? {
                    return Ok(e.eval(&p[1]));
                }
            }
            Err(ErrKind::NA)
        }
        "SWITCH" => {
            if a.len() < 3 {
                return Err(ErrKind::Value);
            }
            let v = scal(e, &a[0])?;
            let rest = &a[1..];
            let pairs = rest.len() / 2;
            for i in 0..pairs {
                let c = scal(e, &rest[i * 2])?;
                if compare(&v, &c) == std::cmp::Ordering::Equal && std::mem::discriminant(&v) == std::mem::discriminant(&c) {
                    return Ok(e.eval(&rest[i * 2 + 1]));
                }
            }
            if rest.len() % 2 == 1 {
                Ok(e.eval(&rest[rest.len() - 1]))
            } else {
                Err(ErrKind::NA)
            }
        }
        "IFERROR" | "IFNA" => {
            need(a, 2, 2)?;
            let v = e.eval(&a[0]);
            let catch = |v: &Value| match v {
                Value::Error(k) => name == "IFERROR" || *k == ErrKind::NA,
                _ => false,
            };
            match v {
                Value::Array(_) => {
                    let alt = e.eval(&a[1]).scalar();
                    Ok(map1(v, |x| if catch(x) { alt.clone() } else { x.clone() }))
                }
                v if catch(&v) => Ok(e.eval(&a[1])),
                Value::Empty => Ok(Value::Number(0.0)),
                v => Ok(v),
            }
        }
        "AND" | "OR" | "XOR" => {
            need(a, 1, 255)?;
            let mut seen = false;
            let (mut all, mut any, mut count) = (true, false, 0);
            for x in a {
                let arg = e.arg(x);
                let list: Vec<Value> = match arg.value {
                    Value::Array(rows) => rows.into_iter().flatten().collect(),
                    v => vec![v],
                };
                for v in list {
                    let b = match v {
                        Value::Error(k) => return Err(k),
                        Value::Bool(b) => b,
                        Value::Number(n) => n != 0.0,
                        Value::Text(ref s) if !arg.from_ref => Value::Text(s.clone()).to_bool()?,
                        _ => continue,
                    };
                    seen = true;
                    all &= b;
                    any |= b;
                    count += b as i32;
                }
            }
            if !seen {
                return Err(ErrKind::Value);
            }
            Ok(Value::Bool(match name {
                "AND" => all,
                "OR" => any,
                _ => count % 2 == 1,
            }))
        }
        "NOT" => {
            need(a, 1, 1)?;
            lifted(e, a, |v| Ok(Value::Bool(!v[0].to_bool()?)))
        }

        // ------------------------------------------------------------- information
        "ISNUMBER" | "ISTEXT" | "ISBLANK" | "ISERROR" | "ISERR" | "ISNA" | "ISLOGICAL" | "ISNONTEXT" => {
            need(a, 1, 1)?;
            // ISBLANK sees an empty cell, not the 0 a formula would show.
            let n = name.to_string();
            lifted(e, a, move |v| {
                let v = &v[0];
                Ok(Value::Bool(match n.as_str() {
                    "ISNUMBER" => matches!(v, Value::Number(_)),
                    "ISTEXT" => matches!(v, Value::Text(_)),
                    "ISNONTEXT" => !matches!(v, Value::Text(_)),
                    "ISBLANK" => matches!(v, Value::Empty),
                    "ISERROR" => v.is_error(),
                    "ISERR" => matches!(v, Value::Error(k) if *k != ErrKind::NA),
                    "ISNA" => matches!(v, Value::Error(ErrKind::NA)),
                    _ => matches!(v, Value::Bool(_)),
                }))
            })
        }
        "ISEVEN" | "ISODD" => {
            need(a, 1, 1)?;
            let even = name == "ISEVEN";
            lifted(e, a, move |v| {
                if matches!(v[0], Value::Bool(_)) {
                    return Err(ErrKind::Value);
                }
                let n = vn(&v[0])?.trunc() as i64;
                Ok(Value::Bool((n % 2 == 0) == even))
            })
        }
        "NA" => Err(ErrKind::NA),
        "ERROR.TYPE" => {
            need(a, 1, 1)?;
            match e.scalar(&a[0]) {
                Value::Error(k) => Ok(Value::Number(k.code())),
                _ => Err(ErrKind::NA),
            }
        }
        "TYPE" => {
            need(a, 1, 1)?;
            Ok(Value::Number(match e.eval(&a[0]) {
                Value::Number(_) | Value::Empty => 1.0,
                Value::Text(_) => 2.0,
                Value::Bool(_) => 4.0,
                Value::Error(_) => 16.0,
                Value::Array(_) => 64.0,
            }))
        }
        "N" => {
            need(a, 1, 1)?;
            Ok(match e.scalar(&a[0]) {
                Value::Number(n) => Value::Number(n),
                Value::Bool(b) => Value::Number(b as i32 as f64),
                Value::Error(k) => return Err(k),
                _ => Value::Number(0.0),
            })
        }
        "T" => {
            need(a, 1, 1)?;
            Ok(match e.scalar(&a[0]) {
                Value::Text(s) => Value::Text(s),
                Value::Error(k) => return Err(k),
                _ => Value::Text(String::new()),
            })
        }

        // ------------------------------------------------------------- sums and counts
        "SUM" => Ok(Value::num(numbers(e, a, Mode::Plain)?.iter().sum())),
        "SUMSQ" => Ok(Value::num(numbers(e, a, Mode::Plain)?.iter().map(|x| x * x).sum())),
        "PRODUCT" => {
            let v = numbers(e, a, Mode::Plain)?;
            Ok(Value::num(if v.is_empty() { 0.0 } else { v.iter().product() }))
        }
        "AVERAGE" => Ok(Value::num(mean(&numbers(e, a, Mode::Plain)?)?)),
        "AVERAGEA" => Ok(Value::num(mean(&numbers(e, a, Mode::A)?)?)),
        "MAX" | "MAXA" => {
            let v = numbers(e, a, if name == "MAXA" { Mode::A } else { Mode::Plain })?;
            Ok(Value::num(v.into_iter().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x)))).unwrap_or(0.0)))
        }
        "MIN" | "MINA" => {
            let v = numbers(e, a, if name == "MINA" { Mode::A } else { Mode::Plain })?;
            Ok(Value::num(v.into_iter().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x)))).unwrap_or(0.0)))
        }
        "COUNT" => {
            let mut n = 0;
            for x in a {
                let arg = e.arg(x);
                match arg.value {
                    Value::Array(rows) => n += rows.iter().flatten().filter(|v| matches!(v, Value::Number(_))).count(),
                    Value::Number(_) => n += 1,
                    Value::Bool(_) | Value::Text(_) if !arg.from_ref => {
                        if arg.value.to_number().is_ok() {
                            n += 1
                        }
                    }
                    _ => {}
                }
            }
            Ok(Value::Number(n as f64))
        }
        "COUNTA" => Ok(Value::Number(values(e, a).iter().filter(|v| !matches!(v, Value::Empty)).count() as f64)),
        "COUNTBLANK" => {
            need(a, 1, 1)?;
            let g = grid(e, &a[0]);
            Ok(Value::Number(g.iter().flatten().filter(|v| matches!(v, Value::Empty) || matches!(v, Value::Text(s) if s.is_empty())).count() as f64))
        }
        "COUNTIF" => {
            need(a, 2, 2)?;
            let g = range_grid(e, &a[0]);
            let c = criteria(&scal_any(e, &a[1]));
            Ok(Value::Number(g.iter().flatten().filter(|v| matches(&c, v)).count() as f64))
        }
        "COUNTIFS" => {
            let (_, _, mask) = ifs_mask(e, a)?;
            Ok(Value::Number(mask.iter().filter(|b| **b).count() as f64))
        }
        "SUMIF" | "AVERAGEIF" => {
            need(a, 2, 3)?;
            let g = range_grid(e, &a[0]);
            let c = criteria(&scal_any(e, &a[1]));
            let (rows, cols) = (g.len(), g[0].len());
            let s = if given(a, 2) { resize_like(e, &a[2], rows, cols) } else { g.clone() };
            let mut vals = Vec::new();
            for r in 0..rows {
                for col in 0..cols {
                    if matches(&c, &g[r][col]) {
                        match s.get(r).and_then(|x| x.get(col)) {
                            Some(Value::Number(n)) => vals.push(*n),
                            Some(Value::Error(k)) => return Err(*k),
                            _ => {}
                        }
                    }
                }
            }
            if name == "SUMIF" {
                Ok(Value::num(vals.iter().sum()))
            } else {
                Ok(Value::num(mean(&vals)?))
            }
        }
        "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => {
            if a.len() < 3 {
                return Err(ErrKind::Value);
            }
            let target = grid(e, &a[0]);
            let (r, c, mask) = ifs_mask(e, &a[1..])?;
            if target.len() != r || target[0].len() != c {
                return Err(ErrKind::Value);
            }
            let mut vals = Vec::new();
            for (i, v) in target.iter().flatten().enumerate() {
                if mask[i] {
                    match v {
                        Value::Number(n) => vals.push(*n),
                        Value::Error(k) => return Err(*k),
                        _ => {}
                    }
                }
            }
            match name {
                "SUMIFS" => Ok(Value::num(vals.iter().sum())),
                "AVERAGEIFS" => Ok(Value::num(mean(&vals)?)),
                "MAXIFS" => Ok(Value::num(vals.iter().cloned().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x)))).unwrap_or(0.0))),
                _ => Ok(Value::num(vals.iter().cloned().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x)))).unwrap_or(0.0))),
            }
        }
        "SUMPRODUCT" => {
            need(a, 1, 255)?;
            let grids: Vec<Vec<Vec<Value>>> = a.iter().map(|x| grid(e, x)).collect();
            let (r, c) = (grids[0].len(), grids[0][0].len());
            if grids.iter().any(|g| g.len() != r || g[0].len() != c) {
                return Err(ErrKind::Value);
            }
            let mut total = 0.0;
            for i in 0..r {
                for j in 0..c {
                    let mut p = 1.0;
                    for g in &grids {
                        p *= match &g[i][j] {
                            Value::Number(n) => *n,
                            Value::Error(k) => return Err(*k),
                            _ => 0.0,
                        };
                    }
                    total += p;
                }
            }
            Ok(Value::num(total))
        }
        "SUBTOTAL" => {
            need(a, 2, 255)?;
            let f = num(e, &a[0])? as i64;
            // Cells that hold a SUBTOTAL themselves are left out, as in Excel.
            let mut v = Vec::new();
            let mut count_a = 0;
            for x in &a[1..] {
                let cells: Vec<Value> = match x {
                    Expr::Range(r) => {
                        let (s, r1, c1, r2, c2) = e.bounds(r)?;
                        let mut out = Vec::new();
                        for row in r1..=r2 {
                            for col in c1..=c2 {
                                let key = (s, row, col);
                                if e.raw(key).map_or(false, |t| t.to_uppercase().contains("SUBTOTAL(")) {
                                    continue;
                                }
                                out.push(e.cell(key));
                            }
                        }
                        out
                    }
                    other => values(e, std::slice::from_ref(other)),
                };
                for c in cells {
                    match c {
                        Value::Number(n) => v.push(n),
                        Value::Error(k) => return Err(k),
                        Value::Empty => {}
                        _ => count_a += 1,
                    }
                }
            }
            let kind = f % 100;
            match kind {
                1 => Ok(Value::num(mean(&v)?)),
                2 => Ok(Value::Number(v.len() as f64)),
                3 => Ok(Value::Number((v.len() + count_a) as f64)),
                4 => Ok(Value::num(v.iter().cloned().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x)))).unwrap_or(0.0))),
                5 => Ok(Value::num(v.iter().cloned().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x)))).unwrap_or(0.0))),
                6 => Ok(Value::num(v.iter().product())),
                7 => Ok(Value::num(variance(&v, true)?.sqrt())),
                8 => Ok(Value::num(variance(&v, false)?.sqrt())),
                9 => Ok(Value::num(v.iter().sum())),
                10 => Ok(Value::num(variance(&v, true)?)),
                11 => Ok(Value::num(variance(&v, false)?)),
                _ => Err(ErrKind::Value),
            }
        }

        // ------------------------------------------------------------- statistics
        "MEDIAN" => {
            let mut v = numbers(e, a, Mode::Plain)?;
            if v.is_empty() {
                return Err(ErrKind::Num);
            }
            Ok(Value::num(percentile_inc(&mut v, 0.5)?))
        }
        "MODE" | "MODE.SNGL" => {
            let v = numbers(e, a, Mode::Plain)?;
            let mut best: Option<(f64, usize)> = None;
            for (i, x) in v.iter().enumerate() {
                let c = v.iter().filter(|y| *y == x).count();
                if c > 1 && best.map_or(true, |(_, bc)| c > bc) && v[..i].iter().all(|y| y != x) {
                    best = Some((*x, c));
                }
            }
            best.map(|(x, _)| Value::Number(x)).ok_or(ErrKind::NA)
        }
        "STDEV" | "STDEV.S" => Ok(Value::num(variance(&numbers(e, a, Mode::Plain)?, true)?.sqrt())),
        "STDEVP" | "STDEV.P" => Ok(Value::num(variance(&numbers(e, a, Mode::Plain)?, false)?.sqrt())),
        "VAR" | "VAR.S" => Ok(Value::num(variance(&numbers(e, a, Mode::Plain)?, true)?)),
        "VARP" | "VAR.P" => Ok(Value::num(variance(&numbers(e, a, Mode::Plain)?, false)?)),
        "LARGE" | "SMALL" => {
            need(a, 2, 2)?;
            let mut v = numbers(e, &a[..1], Mode::Plain)?;
            let k = num(e, &a[1])?.ceil();
            if k < 1.0 || k as usize > v.len() {
                return Err(ErrKind::Num);
            }
            v.sort_by(|x, y| x.partial_cmp(y).unwrap());
            if name == "LARGE" {
                v.reverse();
            }
            Ok(Value::Number(v[k as usize - 1]))
        }
        "RANK" | "RANK.EQ" | "RANK.AVG" => {
            need(a, 2, 3)?;
            let x = num(e, &a[0])?;
            let v = numbers(e, &a[1..2], Mode::Plain)?;
            let asc = opt_num(e, a, 2, 0.0)? != 0.0;
            if !v.iter().any(|y| *y == x) {
                return Err(ErrKind::NA);
            }
            let better = v.iter().filter(|y| if asc { **y < x } else { **y > x }).count();
            let same = v.iter().filter(|y| **y == x).count();
            Ok(Value::Number(if name == "RANK.AVG" { better as f64 + (same as f64 + 1.0) / 2.0 } else { better as f64 + 1.0 }))
        }
        "PERCENTILE" | "PERCENTILE.INC" => {
            need(a, 2, 2)?;
            let mut v = numbers(e, &a[..1], Mode::Plain)?;
            let k = num(e, &a[1])?;
            Ok(Value::num(percentile_inc(&mut v, k)?))
        }
        "QUARTILE" | "QUARTILE.INC" => {
            need(a, 2, 2)?;
            let mut v = numbers(e, &a[..1], Mode::Plain)?;
            let q = num(e, &a[1])?.trunc();
            if !(0.0..=4.0).contains(&q) {
                return Err(ErrKind::Num);
            }
            Ok(Value::num(percentile_inc(&mut v, q / 4.0)?))
        }

        // ------------------------------------------------------------- maths
        "ABS" | "SIGN" | "SQRT" | "EXP" | "LN" | "LOG10" | "SIN" | "COS" | "TAN" | "ASIN" | "ACOS" | "ATAN" | "DEGREES" | "RADIANS" | "INT" | "EVEN"
        | "ODD" | "FACT" => {
            need(a, 1, 1)?;
            let n = name.to_string();
            lifted(e, a, move |v| {
                let x = vn(&v[0])?;
                let r = match n.as_str() {
                    "ABS" => x.abs(),
                    "SIGN" => {
                        if x > 0.0 {
                            1.0
                        } else if x < 0.0 {
                            -1.0
                        } else {
                            0.0
                        }
                    }
                    "SQRT" => {
                        if x < 0.0 {
                            return Err(ErrKind::Num);
                        }
                        x.sqrt()
                    }
                    "EXP" => x.exp(),
                    "LN" | "LOG10" => {
                        if x <= 0.0 {
                            return Err(ErrKind::Num);
                        }
                        if n == "LN" {
                            x.ln()
                        } else {
                            x.log10()
                        }
                    }
                    "SIN" => x.sin(),
                    "COS" => x.cos(),
                    "TAN" => x.tan(),
                    "ASIN" | "ACOS" => {
                        if !(-1.0..=1.0).contains(&x) {
                            return Err(ErrKind::Num);
                        }
                        if n == "ASIN" {
                            x.asin()
                        } else {
                            x.acos()
                        }
                    }
                    "ATAN" => x.atan(),
                    "DEGREES" => x.to_degrees(),
                    "RADIANS" => x.to_radians(),
                    "INT" => crate::value::round15(x).floor(),
                    "EVEN" => {
                        let c = x.abs().ceil();
                        let c = if c % 2.0 == 0.0 { c } else { c + 1.0 };
                        c.copysign(x)
                    }
                    "ODD" => {
                        let c = x.abs().ceil();
                        let c = if c % 2.0 == 1.0 { c } else { c + 1.0 };
                        c.copysign(if x == 0.0 { 1.0 } else { x })
                    }
                    _ => {
                        if x < 0.0 {
                            return Err(ErrKind::Num);
                        }
                        (1..=x.trunc() as u64).fold(1.0, |p, k| p * k as f64)
                    }
                };
                Ok(Value::num(r))
            })
        }
        "PI" => Ok(Value::Number(std::f64::consts::PI)),
        "ATAN2" => {
            need(a, 2, 2)?;
            let (x, y) = (num(e, &a[0])?, num(e, &a[1])?);
            if x == 0.0 && y == 0.0 {
                return Err(ErrKind::Div0);
            }
            Ok(Value::num(y.atan2(x)))
        }
        "LOG" => {
            need(a, 1, 2)?;
            let x = num(e, &a[0])?;
            let b = opt_num(e, a, 1, 10.0)?;
            if x <= 0.0 || b <= 0.0 {
                return Err(ErrKind::Num);
            }
            if b == 1.0 {
                return Err(ErrKind::Div0);
            }
            Ok(Value::num(x.ln() / b.ln()))
        }
        "POWER" => {
            need(a, 2, 2)?;
            let (x, y) = (num(e, &a[0])?, num(e, &a[1])?);
            if x == 0.0 && y == 0.0 {
                return Err(ErrKind::Num);
            }
            if x == 0.0 && y < 0.0 {
                return Err(ErrKind::Div0);
            }
            Ok(Value::num(x.powf(y)))
        }
        "MOD" => {
            need(a, 2, 2)?;
            lifted(e, a, |v| {
                let (x, d) = (vn(&v[0])?, vn(&v[1])?);
                if d == 0.0 {
                    return Err(ErrKind::Div0);
                }
                // The result takes the divisor's sign: MOD(-3,2) is 1.
                Ok(Value::num(crate::value::round15(x - d * (x / d).floor())))
            })
        }
        "QUOTIENT" => {
            need(a, 2, 2)?;
            let (x, d) = (num(e, &a[0])?, num(e, &a[1])?);
            if d == 0.0 {
                return Err(ErrKind::Div0);
            }
            Ok(Value::num((x / d).trunc()))
        }
        "ROUND" | "ROUNDUP" | "ROUNDDOWN" | "TRUNC" => {
            need(a, if name == "TRUNC" { 1 } else { 2 }, 2)?;
            let n = name.to_string();
            lifted(e, a, move |v| {
                let x = vn(&v[0])?;
                let d = vopt(v.get(1), 0.0)?.trunc() as i32;
                let r = match n.as_str() {
                    "ROUND" => round_half_away(x, d),
                    _ => {
                        // Away from zero (ROUNDUP) or toward zero (ROUNDDOWN, TRUNC), on the
                        // 15-digit value so 0.1*3 does not round up to 0.31.
                        let f = 10f64.powi(d);
                        let scaled = crate::value::round15(x.abs() * f);
                        let r = if n == "ROUNDUP" { scaled.ceil() } else { scaled.floor() } / f;
                        crate::value::round15(r).copysign(x)
                    }
                };
                Ok(Value::num(r))
            })
        }
        "MROUND" => {
            need(a, 2, 2)?;
            let (x, m) = (num(e, &a[0])?, num(e, &a[1])?);
            if m == 0.0 {
                return Ok(Value::Number(0.0));
            }
            if x * m < 0.0 {
                return Err(ErrKind::Num);
            }
            Ok(Value::num(round_half_away(x / m, 0) * m))
        }
        "CEILING" | "FLOOR" => {
            need(a, 2, 2)?;
            let (x, s) = (num(e, &a[0])?, num(e, &a[1])?);
            if s == 0.0 {
                return if name == "FLOOR" && x != 0.0 { Err(ErrKind::Div0) } else { Ok(Value::Number(0.0)) };
            }
            if x > 0.0 && s < 0.0 {
                return Err(ErrKind::Num);
            }
            // Excel: CEILING(-2.5, 2) = -2, CEILING(-2.5, -2) = -4, FLOOR(-2.5, 2) = -4.
            let q = crate::value::round15(x / s);
            let r = if name == "CEILING" { q.ceil() } else { q.floor() };
            Ok(Value::num(crate::value::round15(r * s)))
        }
        "CEILING.MATH" | "FLOOR.MATH" => {
            need(a, 1, 3)?;
            let x = num(e, &a[0])?;
            let s = opt_num(e, a, 1, 1.0)?.abs();
            let mode = opt_num(e, a, 2, 0.0)?;
            if s == 0.0 {
                return Ok(Value::Number(0.0));
            }
            let q = crate::value::round15(x / s);
            let up = name == "CEILING.MATH";
            let r = if x < 0.0 && mode != 0.0 {
                // Away from zero (CEILING) or toward zero (FLOOR) for negative numbers.
                if up {
                    q.floor()
                } else {
                    q.ceil()
                }
            } else if up {
                q.ceil()
            } else {
                q.floor()
            };
            Ok(Value::num(crate::value::round15(r * s)))
        }
        "COMBIN" | "PERMUT" => {
            need(a, 2, 2)?;
            let (n, k) = (num(e, &a[0])?.trunc(), num(e, &a[1])?.trunc());
            if n < 0.0 || k < 0.0 || k > n {
                return Err(ErrKind::Num);
            }
            let mut r = 1.0;
            for i in 0..k as u64 {
                r *= n - i as f64;
                if name == "COMBIN" {
                    r /= i as f64 + 1.0;
                }
            }
            Ok(Value::num(r.round()))
        }
        "GCD" | "LCM" => {
            let v = numbers(e, a, Mode::Plain)?;
            if v.iter().any(|x| *x < 0.0) {
                return Err(ErrKind::Num);
            }
            fn g(a: u64, b: u64) -> u64 {
                if b == 0 {
                    a
                } else {
                    g(b, a % b)
                }
            }
            let ints: Vec<u64> = v.iter().map(|x| x.trunc() as u64).collect();
            if name == "GCD" {
                Ok(Value::Number(ints.into_iter().fold(0, g) as f64))
            } else {
                if ints.contains(&0) {
                    return Ok(Value::Number(0.0));
                }
                Ok(Value::Number(ints.into_iter().fold(1u64, |l, x| l / g(l, x) * x) as f64))
            }
        }
        "RAND" => Ok(Value::Number(e.random())),
        "RANDBETWEEN" => {
            need(a, 2, 2)?;
            let (lo, hi) = (num(e, &a[0])?.ceil(), num(e, &a[1])?.floor());
            if lo > hi {
                return Err(ErrKind::Num);
            }
            Ok(Value::Number(lo + (e.random() * (hi - lo + 1.0)).floor()))
        }

        // ------------------------------------------------------------- text
        "LEN" => {
            need(a, 1, 1)?;
            lifted(e, a, |v| Ok(Value::Number(vt(&v[0])?.chars().count() as f64)))
        }
        "UPPER" | "LOWER" | "PROPER" | "TRIM" | "CLEAN" => {
            need(a, 1, 1)?;
            let n = name.to_string();
            lifted(e, a, move |v| {
                let s = vt(&v[0])?;
                Ok(Value::Text(match n.as_str() {
                    "UPPER" => s.to_uppercase(),
                    "LOWER" => s.to_lowercase(),
                    "PROPER" => proper(&s),
                    "TRIM" => excel_trim(&s),
                    _ => s.chars().filter(|c| (*c as u32) >= 32).collect(),
                }))
            })
        }
        "LEFT" | "RIGHT" => {
            need(a, 1, 2)?;
            let left = name == "LEFT";
            lifted(e, a, move |v| {
                let s = vt(&v[0])?;
                let n = vopt(v.get(1), 1.0)?;
                if n < 0.0 {
                    return Err(ErrKind::Value);
                }
                let n = n.trunc() as usize;
                let chars: Vec<char> = s.chars().collect();
                Ok(Value::Text(if left { chars.iter().take(n).collect() } else { chars[chars.len().saturating_sub(n)..].iter().collect() }))
            })
        }
        "MID" => {
            need(a, 3, 3)?;
            lifted(e, a, |v| {
                let s = vt(&v[0])?;
                let st = vn(&v[1])?.trunc();
                let n = vn(&v[2])?.trunc();
                if st < 1.0 || n < 0.0 {
                    return Err(ErrKind::Value);
                }
                Ok(Value::Text(s.chars().skip(st as usize - 1).take(n as usize).collect()))
            })
        }
        "CONCAT" | "CONCATENATE" => {
            let mut out = String::new();
            for x in a {
                let v = if name == "CONCATENATE" { vec![e.scalar(x)] } else { values(e, std::slice::from_ref(x)) };
                for item in v {
                    out.push_str(&item.to_text()?);
                }
            }
            Ok(Value::Text(out))
        }
        "TEXTJOIN" => {
            need(a, 3, 255)?;
            let d = text(e, &a[0])?;
            let skip = boolean(e, &a[1])?;
            let mut parts = Vec::new();
            for v in values(e, &a[2..]) {
                let t = v.to_text()?;
                if skip && t.is_empty() {
                    continue;
                }
                parts.push(t);
            }
            Ok(Value::Text(parts.join(&d)))
        }
        "REPT" => {
            need(a, 2, 2)?;
            let s = text(e, &a[0])?;
            let n = num(e, &a[1])?;
            if n < 0.0 || s.chars().count() as f64 * n > 32_767.0 {
                return Err(ErrKind::Value);
            }
            Ok(Value::Text(s.repeat(n.trunc() as usize)))
        }
        "SUBSTITUTE" => {
            need(a, 3, 4)?;
            let s = text(e, &a[0])?;
            let old = text(e, &a[1])?;
            let new = text(e, &a[2])?;
            if old.is_empty() {
                return Ok(Value::Text(s));
            }
            if given(a, 3) {
                let k = num(e, &a[3])?.trunc();
                if k < 1.0 {
                    return Err(ErrKind::Value);
                }
                let mut count = 0.0;
                let mut out = String::new();
                let mut rest = s.as_str();
                while let Some(i) = rest.find(&old) {
                    count += 1.0;
                    if count == k {
                        out.push_str(&rest[..i]);
                        out.push_str(&new);
                        out.push_str(&rest[i + old.len()..]);
                        return Ok(Value::Text(out));
                    }
                    out.push_str(&rest[..i + old.len()]);
                    rest = &rest[i + old.len()..];
                }
                return Ok(Value::Text(s));
            }
            Ok(Value::Text(s.replace(&old, &new)))
        }
        "REPLACE" => {
            need(a, 4, 4)?;
            let s = text(e, &a[0])?;
            let st = num(e, &a[1])?.trunc();
            let n = num(e, &a[2])?.trunc();
            let new = text(e, &a[3])?;
            if st < 1.0 || n < 0.0 {
                return Err(ErrKind::Value);
            }
            let b = char_index(&s, st as usize - 1);
            let end = char_index(&s, (st as usize - 1) + n as usize);
            Ok(Value::Text(format!("{}{}{}", &s[..b], new, &s[end..])))
        }
        "FIND" | "SEARCH" => {
            need(a, 2, 3)?;
            let search = name == "SEARCH";
            lifted(e, a, move |v| {
                let needle = vt(&v[0])?;
                let hay = vt(&v[1])?;
                let st = vopt(v.get(2), 1.0)?.trunc();
                let hay_chars: Vec<char> = hay.chars().collect();
                if st < 1.0 || st as usize > hay_chars.len() + 1 {
                    return Err(ErrKind::Value);
                }
                let from = st as usize - 1;
                if needle.is_empty() {
                    return Ok(Value::Number(st));
                }
                for i in from..=hay_chars.len() {
                    let rest: String = hay_chars[i..].iter().collect();
                    let hit = if search {
                        // SEARCH ignores case and takes wildcards.
                        let pat = format!("{needle}*");
                        wildcard(&pat, &rest)
                    } else {
                        rest.starts_with(&needle)
                    };
                    if hit {
                        return Ok(Value::Number((i + 1) as f64));
                    }
                }
                Err(ErrKind::Value)
            })
        }
        "EXACT" => {
            need(a, 2, 2)?;
            Ok(Value::Bool(text(e, &a[0])? == text(e, &a[1])?))
        }
        "VALUE" => {
            need(a, 1, 1)?;
            lifted(e, a, |v| match &v[0] {
                Value::Number(n) => Ok(Value::Number(*n)),
                Value::Empty => Ok(Value::Number(0.0)),
                Value::Bool(_) => Err(ErrKind::Value),
                v => parse_number_text(&vt(v)?).map(Value::Number).ok_or(ErrKind::Value),
            })
        }
        "NUMBERVALUE" => {
            need(a, 1, 3)?;
            let s = text(e, &a[0])?;
            let dec = if given(a, 1) { text(e, &a[1])? } else { ".".into() };
            let grp = if given(a, 2) { text(e, &a[2])? } else { ",".into() };
            let cleaned: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace(&grp, "").replace(&dec, ".");
            parse_number_text(&cleaned).map(Value::Number).ok_or(ErrKind::Value)
        }
        "TEXT" => {
            need(a, 2, 2)?;
            let v = scal(e, &a[0])?;
            let f = text(e, &a[1])?;
            Ok(Value::Text(match &v {
                Value::Text(s) => match parse_number_text(s) {
                    Some(n) => format_number(n, &f),
                    None => format_text(s, &f),
                },
                Value::Bool(_) => v.to_text()?,
                v => format_number(v.to_number()?, &f),
            }))
        }
        "FIXED" => {
            need(a, 1, 3)?;
            let x = num(e, &a[0])?;
            let d = opt_num(e, a, 1, 2.0)?.trunc() as i32;
            let nc = opt_bool(e, a, 2, false)?;
            Ok(Value::Text(fixed(x, d, nc)))
        }
        "CHAR" | "UNICHAR" => {
            need(a, 1, 1)?;
            let n = num(e, &a[0])?.trunc();
            if n < 1.0 || (name == "CHAR" && n > 255.0) {
                return Err(ErrKind::Value);
            }
            // CHAR follows Windows-1252 for 128-159; Thai code page 874 is not assumed.
            let c = if name == "CHAR" && (128.0..160.0).contains(&n) {
                const W: [u32; 32] = [
                    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C,
                    0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
                ];
                char::from_u32(W[(n as usize) - 128])
            } else {
                char::from_u32(n as u32)
            };
            c.map(|c| Value::Text(c.to_string())).ok_or(ErrKind::Value)
        }
        "CODE" | "UNICODE" => {
            need(a, 1, 1)?;
            let s = text(e, &a[0])?;
            s.chars().next().map(|c| Value::Number(c as u32 as f64)).ok_or(ErrKind::Value)
        }
        "BAHTTEXT" => {
            need(a, 1, 1)?;
            lifted(e, a, |v| Ok(Value::Text(crate::thai_baht_text(vn(&v[0])?))))
        }

        // ------------------------------------------------------------- dates
        "TODAY" => Ok(Value::Number(e.now.floor())),
        "NOW" => Ok(Value::Number(e.now)),
        "DATE" => {
            need(a, 3, 3)?;
            let (y, m, d) = (num(e, &a[0])?.trunc() as i64, num(e, &a[1])?.trunc() as i64, num(e, &a[2])?.trunc() as i64);
            dates::serial(y, m, d).map(Value::Number).ok_or(ErrKind::Num)
        }
        "TIME" => {
            need(a, 3, 3)?;
            let (h, m, s) = (num(e, &a[0])?.trunc(), num(e, &a[1])?.trunc(), num(e, &a[2])?.trunc());
            let t = (h * 3600.0 + m * 60.0 + s) / 86_400.0;
            if t < 0.0 {
                return Err(ErrKind::Num);
            }
            Ok(Value::num(t - t.floor()))
        }
        "DATEVALUE" | "TIMEVALUE" => {
            need(a, 1, 1)?;
            let s = text(e, &a[0])?;
            let d = dates::parse_date_text(&s).ok_or(ErrKind::Value)?;
            Ok(Value::Number(if name == "DATEVALUE" { d.floor() } else { d - d.floor() }))
        }
        "YEAR" | "MONTH" | "DAY" => {
            need(a, 1, 1)?;
            let n = name.to_string();
            lifted(e, a, move |v| {
                let s = date_arg(&v[0])?;
                let (y, m, d) = dates::ymd(s).ok_or(ErrKind::Num)?;
                Ok(Value::Number(match n.as_str() {
                    "YEAR" => y,
                    "MONTH" => m,
                    _ => d,
                } as f64))
            })
        }
        "HOUR" | "MINUTE" | "SECOND" => {
            need(a, 1, 1)?;
            let s = date_arg(&scal(e, &a[0])?)?;
            let secs = ((s - s.floor()) * 86_400.0).round() as i64 % 86_400;
            Ok(Value::Number(match name {
                "HOUR" => secs / 3600,
                "MINUTE" => (secs / 60) % 60,
                _ => secs % 60,
            } as f64))
        }
        "WEEKDAY" => {
            need(a, 1, 2)?;
            let s = date_arg(&scal(e, &a[0])?)?;
            let t = opt_num(e, a, 1, 1.0)? as i64;
            let w = dates::weekday(s); // 1 = Sunday
            let r = match t {
                1 => w,
                2 => (w + 5) % 7 + 1,
                3 => (w + 5) % 7,
                11..=17 => {
                    // 11: Monday is 1 ... 16: Saturday is 1, 17: Sunday is 1.
                    let start = ((t - 10) % 7) + 1;
                    (w - start).rem_euclid(7) + 1
                }
                _ => return Err(ErrKind::Num),
            };
            Ok(Value::Number(r as f64))
        }
        "WEEKNUM" => {
            need(a, 1, 2)?;
            let s = date_arg(&scal(e, &a[0])?)?.floor();
            let t = opt_num(e, a, 1, 1.0)? as i64;
            let (y, _, _) = dates::ymd(s).ok_or(ErrKind::Num)?;
            if t == 21 {
                // ISO week number.
                let wd = (dates::weekday(s) + 5) % 7; // Monday = 0
                let thursday = s - wd as f64 + 3.0;
                let (ty, _, _) = dates::ymd(thursday).ok_or(ErrKind::Num)?;
                let jan1 = dates::serial(ty, 1, 1).unwrap();
                return Ok(Value::Number(((thursday - jan1) / 7.0).floor() + 1.0));
            }
            let first_day = match t {
                1 | 17 => 1,
                2 | 11 => 2,
                12 => 3,
                13 => 4,
                14 => 5,
                15 => 6,
                16 => 7,
                _ => return Err(ErrKind::Num),
            };
            let jan1 = dates::serial(y, 1, 1).unwrap();
            let offset = (dates::weekday(jan1) - first_day).rem_euclid(7);
            Ok(Value::Number(((s - jan1 + offset as f64) / 7.0).floor() + 1.0))
        }
        "EDATE" | "EOMONTH" => {
            need(a, 2, 2)?;
            let s = date_arg(&scal(e, &a[0])?)?;
            let m = num(e, &a[1])?.trunc() as i64;
            let (y, mo, d) = dates::ymd(s).ok_or(ErrKind::Num)?;
            let total = y * 12 + (mo - 1) + m;
            let (ny, nm) = (total.div_euclid(12), total.rem_euclid(12) + 1);
            let dim = dates::days_in_month(ny, nm);
            let nd = if name == "EOMONTH" { dim } else { d.min(dim) };
            dates::serial(ny, nm, nd).map(Value::Number).ok_or(ErrKind::Num)
        }
        "DAYS" => {
            need(a, 2, 2)?;
            let end = date_arg(&scal(e, &a[0])?)?.floor();
            let start = date_arg(&scal(e, &a[1])?)?.floor();
            Ok(Value::Number(end - start))
        }
        "DATEDIF" => {
            need(a, 3, 3)?;
            let s = date_arg(&scal(e, &a[0])?)?.floor();
            let en = date_arg(&scal(e, &a[1])?)?.floor();
            let unit = text(e, &a[2])?.to_uppercase();
            if s > en {
                return Err(ErrKind::Num);
            }
            let (y1, m1, d1) = dates::ymd(s).ok_or(ErrKind::Num)?;
            let (y2, m2, d2) = dates::ymd(en).ok_or(ErrKind::Num)?;
            let mut months = (y2 - y1) * 12 + (m2 - m1);
            if d2 < d1 {
                months -= 1;
            }
            Ok(Value::Number(match unit.as_str() {
                "Y" => (months / 12) as f64,
                "M" => months as f64,
                "D" => en - s,
                "YM" => (months % 12) as f64,
                "MD" => {
                    if d2 >= d1 {
                        (d2 - d1) as f64
                    } else {
                        let (py, pm) = if m2 == 1 { (y2 - 1, 12) } else { (y2, m2 - 1) };
                        (dates::days_in_month(py, pm) - d1 + d2).max(0) as f64
                    }
                }
                "YD" => {
                    let mut start = dates::serial(y2, m1, d1.min(dates::days_in_month(y2, m1))).unwrap_or(s);
                    if start > en {
                        start = dates::serial(y2 - 1, m1, d1.min(dates::days_in_month(y2 - 1, m1))).unwrap_or(s);
                    }
                    en - start
                }
                _ => return Err(ErrKind::Num),
            }))
        }
        "NETWORKDAYS" | "WORKDAY" => {
            need(a, 2, 3)?;
            let start = date_arg(&scal(e, &a[0])?)?.floor();
            let hol: Vec<f64> = if given(a, 2) { values(e, &a[2..3]).iter().filter_map(|v| date_arg(v).ok()).map(f64::floor).collect() } else { vec![] };
            let work = |d: f64| {
                let w = dates::weekday(d);
                w != 1 && w != 7 && !hol.contains(&d)
            };
            if name == "NETWORKDAYS" {
                let end = date_arg(&scal(e, &a[1])?)?.floor();
                let (lo, hi, sign) = if start <= end { (start, end, 1.0) } else { (end, start, -1.0) };
                let mut n = 0.0;
                let mut d = lo;
                while d <= hi {
                    if work(d) {
                        n += 1.0;
                    }
                    d += 1.0;
                }
                Ok(Value::Number(n * sign))
            } else {
                let days = num(e, &a[1])?.trunc();
                let step = if days >= 0.0 { 1.0 } else { -1.0 };
                let mut left = days.abs();
                let mut d = start;
                while left > 0.0 {
                    d += step;
                    if work(d) {
                        left -= 1.0;
                    }
                }
                Ok(Value::Number(d))
            }
        }
        "YEARFRAC" => {
            need(a, 2, 3)?;
            let mut s = date_arg(&scal(e, &a[0])?)?.floor();
            let mut en = date_arg(&scal(e, &a[1])?)?.floor();
            if s > en {
                std::mem::swap(&mut s, &mut en);
            }
            let basis = opt_num(e, a, 2, 0.0)? as i64;
            let (y1, m1, mut d1) = dates::ymd(s).ok_or(ErrKind::Num)?;
            let (y2, m2, mut d2) = dates::ymd(en).ok_or(ErrKind::Num)?;
            let r = match basis {
                0 => {
                    // US (NASD) 30/360
                    let last_feb = |y: i64, m: i64, d: i64| m == 2 && d == dates::days_in_month(y, 2);
                    if last_feb(y1, m1, d1) && last_feb(y2, m2, d2) {
                        d2 = 30;
                    }
                    if last_feb(y1, m1, d1) {
                        d1 = 30;
                    }
                    if d2 == 31 && d1 >= 30 {
                        d2 = 30;
                    }
                    if d1 == 31 {
                        d1 = 30;
                    }
                    ((y2 - y1) * 360 + (m2 - m1) * 30 + (d2 - d1)) as f64 / 360.0
                }
                1 => {
                    let years = if y1 == y2 {
                        if dates::is_leap(y1) {
                            366.0
                        } else {
                            365.0
                        }
                    } else if (y2 - y1 == 1) && (m2 < m1 || (m2 == m1 && d2 <= d1)) {
                        // Less than a year apart: 366 if a 29 February falls between.
                        let feb29 = (y1..=y2).any(|y| dates::is_leap(y) && dates::serial(y, 2, 29).map_or(false, |f| f >= s && f <= en));
                        if feb29 {
                            366.0
                        } else {
                            365.0
                        }
                    } else {
                        let total: f64 = (y1..=y2).map(|y| if dates::is_leap(y) { 366.0 } else { 365.0 }).sum();
                        total / (y2 - y1 + 1) as f64
                    };
                    (en - s) / years
                }
                2 => (en - s) / 360.0,
                3 => (en - s) / 365.0,
                4 => {
                    let d1 = d1.min(30);
                    let d2 = d2.min(30);
                    ((y2 - y1) * 360 + (m2 - m1) * 30 + (d2 - d1)) as f64 / 360.0
                }
                _ => return Err(ErrKind::Num),
            };
            Ok(Value::num(r))
        }

        // ------------------------------------------------------------- lookup
        "ROW" | "COLUMN" => {
            need(a, 0, 1)?;
            if a.is_empty() || !given(a, 0) {
                let (_, r, c) = e.pos;
                return Ok(Value::Number(if name == "ROW" { r + 1 } else { c + 1 } as f64));
            }
            match &a[0] {
                Expr::Ref(c) => Ok(Value::Number(if name == "ROW" { c.row + 1 } else { c.col + 1 } as f64)),
                Expr::Range(r) => Ok(Value::Number(if name == "ROW" { r.row1 + 1 } else { r.col1 + 1 } as f64)),
                _ => Err(ErrKind::Value),
            }
        }
        "ROWS" | "COLUMNS" => {
            need(a, 1, 1)?;
            match &a[0] {
                Expr::Ref(_) => Ok(Value::Number(1.0)),
                Expr::Range(r) => {
                    let (_, r1, c1, r2, c2) = e.bounds(r)?;
                    Ok(Value::Number(if name == "ROWS" { r2 - r1 + 1 } else { c2 - c1 + 1 } as f64))
                }
                x => {
                    let g = grid(e, x);
                    Ok(Value::Number(if name == "ROWS" { g.len() } else { g[0].len() } as f64))
                }
            }
        }
        "CHOOSE" => {
            need(a, 2, 255)?;
            let i = num(e, &a[0])?.trunc();
            if i < 1.0 || i as usize >= a.len() {
                return Err(ErrKind::Value);
            }
            Ok(e.eval(&a[i as usize]))
        }
        "INDEX" => {
            need(a, 2, 3)?;
            let g = grid(e, &a[0]);
            let r = num(e, &a[1])?.trunc() as i64;
            let c = opt_num(e, a, 2, if g.len() == 1 && a.len() == 2 { r as f64 } else { 0.0 })?.trunc() as i64;
            let (r, c) = if g.len() == 1 && a.len() == 2 { (1, c) } else { (r, c) };
            if r < 0 || c < 0 || r as usize > g.len() || c as usize > g[0].len() {
                return Err(ErrKind::Ref);
            }
            match (r, c) {
                (0, 0) => Ok(Value::Array(g)),
                (0, c) => Ok(Value::Array(g.iter().map(|row| vec![row[c as usize - 1].clone()]).collect())),
                (r, 0) => Ok(Value::Array(vec![g[r as usize - 1].clone()])),
                (r, c) => Ok(match &g[r as usize - 1][c as usize - 1] {
                    Value::Empty => Value::Number(0.0),
                    v => v.clone(),
                }),
            }
        }
        "MATCH" => {
            need(a, 2, 3)?;
            let key = scal(e, &a[0])?;
            let g = grid(e, &a[1]);
            let list: Vec<Value> = if g.len() == 1 { g[0].clone() } else if g[0].len() == 1 { g.iter().map(|r| r[0].clone()).collect() } else { return Err(ErrKind::NA) };
            let mode = opt_num(e, a, 2, 1.0)?;
            let mode = if mode > 0.0 { 1 } else if mode < 0.0 { -1 } else { 0 };
            lookup_pos(&list, &key, mode).map(|p| Value::Number(p as f64 + 1.0)).ok_or(ErrKind::NA)
        }
        "VLOOKUP" | "HLOOKUP" => {
            need(a, 3, 4)?;
            let key = scal(e, &a[0])?;
            let g = grid(e, &a[1]);
            let idx = num(e, &a[2])?.trunc();
            let approx = opt_bool(e, a, 3, true)?;
            let v = name == "VLOOKUP";
            let (len, width) = if v { (g.len(), g[0].len()) } else { (g[0].len(), g.len()) };
            if idx < 1.0 {
                return Err(ErrKind::Value);
            }
            if idx as usize > width {
                return Err(ErrKind::Ref);
            }
            let list: Vec<Value> = (0..len).map(|i| if v { g[i][0].clone() } else { g[0][i].clone() }).collect();
            let pos = lookup_pos(&list, &key, if approx { 1 } else { 0 }).ok_or(ErrKind::NA)?;
            let out = if v { g[pos][idx as usize - 1].clone() } else { g[idx as usize - 1][pos].clone() };
            Ok(match out {
                Value::Empty => Value::Number(0.0),
                o => o,
            })
        }
        "LOOKUP" => {
            need(a, 2, 3)?;
            let key = scal(e, &a[0])?;
            let g = grid(e, &a[1]);
            let (list, result): (Vec<Value>, Vec<Value>) = if given(a, 2) {
                let lg = g;
                let rg = grid(e, &a[2]);
                let l = if lg.len() == 1 { lg[0].clone() } else { lg.iter().map(|r| r[0].clone()).collect() };
                let r = if rg.len() == 1 { rg[0].clone() } else { rg.iter().map(|r| r[0].clone()).collect() };
                (l, r)
            } else if g[0].len() > g.len() {
                (g[0].clone(), g.last().unwrap().clone())
            } else {
                (g.iter().map(|r| r[0].clone()).collect(), g.iter().map(|r| r.last().unwrap().clone()).collect())
            };
            let p = lookup_pos(&list, &key, 1).ok_or(ErrKind::NA)?;
            result.get(p).cloned().ok_or(ErrKind::NA)
        }
        "XLOOKUP" => {
            need(a, 3, 6)?;
            let key = scal(e, &a[0])?;
            let lg = grid(e, &a[1]);
            let rg = grid(e, &a[2]);
            let vertical = lg[0].len() == 1;
            let list: Vec<Value> = if vertical { lg.iter().map(|r| r[0].clone()).collect() } else { lg[0].clone() };
            let mm = opt_num(e, a, 4, 0.0)? as i64;
            let sm = opt_num(e, a, 5, 1.0)? as i64;
            let idx: Vec<usize> = if sm < 0 { (0..list.len()).rev().collect() } else { (0..list.len()).collect() };
            let mut found: Option<usize> = None;
            for &i in &idx {
                let v = &list[i];
                let hit = match mm {
                    2 => matches!((&key, v), (Value::Text(k), Value::Text(s)) if wildcard(k, s)) || compare(v, &key) == std::cmp::Ordering::Equal && std::mem::discriminant(v) == std::mem::discriminant(&key),
                    _ => std::mem::discriminant(v) == std::mem::discriminant(&key) && compare(v, &key) == std::cmp::Ordering::Equal,
                };
                if hit {
                    found = Some(i);
                    break;
                }
            }
            if found.is_none() && (mm == -1 || mm == 1) {
                // Next smaller (-1) or next larger (1).
                let mut best: Option<usize> = None;
                for &i in &idx {
                    let v = &list[i];
                    if std::mem::discriminant(v) != std::mem::discriminant(&key) {
                        continue;
                    }
                    let o = compare(v, &key);
                    let ok = if mm == -1 { o == std::cmp::Ordering::Less } else { o == std::cmp::Ordering::Greater };
                    if ok && best.map_or(true, |b| {
                        let ob = compare(v, &list[b]);
                        if mm == -1 {
                            ob == std::cmp::Ordering::Greater
                        } else {
                            ob == std::cmp::Ordering::Less
                        }
                    }) {
                        best = Some(i);
                    }
                }
                found = best;
            }
            match found {
                Some(i) => {
                    let v = if vertical { rg.get(i).map(|r| Value::Array(vec![r.clone()])) } else { Some(Value::Array(rg.iter().map(|r| vec![r.get(i).cloned().unwrap_or(Value::Error(ErrKind::NA))]).collect())) };
                    let v = v.ok_or(ErrKind::Value)?;
                    Ok(match v.scalar() {
                        Value::Empty => Value::Number(0.0),
                        x => x,
                    })
                }
                None => {
                    if given(a, 3) {
                        Ok(e.eval(&a[3]))
                    } else {
                        Err(ErrKind::NA)
                    }
                }
            }
        }

        // ------------------------------------------------------------- finance
        "PMT" => {
            need(a, 3, 5)?;
            let (r, n, pv) = (num(e, &a[0])?, num(e, &a[1])?, num(e, &a[2])?);
            let fv = opt_num(e, a, 3, 0.0)?;
            let t = if opt_num(e, a, 4, 0.0)? != 0.0 { 1.0 } else { 0.0 };
            if n == 0.0 {
                return Err(ErrKind::Num);
            }
            Ok(Value::num(pmt_calc(r, n, pv, fv, t)))
        }
        "IPMT" | "PPMT" => {
            need(a, 4, 6)?;
            let (r, per, n, pv) = (num(e, &a[0])?, num(e, &a[1])?, num(e, &a[2])?, num(e, &a[3])?);
            let fv = opt_num(e, a, 4, 0.0)?;
            let t = if opt_num(e, a, 5, 0.0)? != 0.0 { 1.0 } else { 0.0 };
            if per < 1.0 || per > n {
                return Err(ErrKind::Num);
            }
            let ip = ipmt_calc(r, per, n, pv, fv, t);
            Ok(Value::num(if name == "IPMT" { ip } else { pmt_calc(r, n, pv, fv, t) - ip }))
        }
        "FV" => {
            need(a, 3, 5)?;
            let (r, n, p) = (num(e, &a[0])?, num(e, &a[1])?, num(e, &a[2])?);
            let pv = opt_num(e, a, 3, 0.0)?;
            let t = if opt_num(e, a, 4, 0.0)? != 0.0 { 1.0 } else { 0.0 };
            Ok(Value::num(fv_calc(r, n, p, pv, t)))
        }
        "PV" => {
            need(a, 3, 5)?;
            let (r, n, p) = (num(e, &a[0])?, num(e, &a[1])?, num(e, &a[2])?);
            let fv = opt_num(e, a, 3, 0.0)?;
            let t = if opt_num(e, a, 4, 0.0)? != 0.0 { 1.0 } else { 0.0 };
            let pv = if r == 0.0 {
                -(fv + p * n)
            } else {
                let f = (1.0 + r).powf(n);
                -(fv + p * (1.0 + r * t) * (f - 1.0) / r) / f
            };
            Ok(Value::num(pv))
        }
        "NPER" => {
            need(a, 3, 5)?;
            let (r, p, pv) = (num(e, &a[0])?, num(e, &a[1])?, num(e, &a[2])?);
            let fv = opt_num(e, a, 3, 0.0)?;
            let t = if opt_num(e, a, 4, 0.0)? != 0.0 { 1.0 } else { 0.0 };
            if r == 0.0 {
                if p == 0.0 {
                    return Err(ErrKind::Div0);
                }
                return Ok(Value::num(-(pv + fv) / p));
            }
            let z = p * (1.0 + r * t) / r;
            let x = (z - fv) / (pv + z);
            if x <= 0.0 {
                return Err(ErrKind::Num);
            }
            Ok(Value::num(x.ln() / (1.0 + r).ln()))
        }
        "RATE" => {
            need(a, 3, 6)?;
            let (n, p, pv) = (num(e, &a[0])?, num(e, &a[1])?, num(e, &a[2])?);
            let fv = opt_num(e, a, 3, 0.0)?;
            let t = if opt_num(e, a, 4, 0.0)? != 0.0 { 1.0 } else { 0.0 };
            let mut r = opt_num(e, a, 5, 0.1)?;
            for _ in 0..100 {
                let f = |r: f64| {
                    if r.abs() < 1e-12 {
                        pv + p * n + fv
                    } else {
                        let g = (1.0 + r).powf(n);
                        pv * g + p * (1.0 + r * t) * (g - 1.0) / r + fv
                    }
                };
                let y = f(r);
                let h = 1e-7;
                let d = (f(r + h) - f(r - h)) / (2.0 * h);
                if d == 0.0 {
                    break;
                }
                let nr = r - y / d;
                if (nr - r).abs() < 1e-10 {
                    return Ok(Value::num(nr));
                }
                r = nr;
            }
            Err(ErrKind::Num)
        }
        "NPV" => {
            need(a, 2, 255)?;
            let r = num(e, &a[0])?;
            let v = numbers(e, &a[1..], Mode::Plain)?;
            Ok(Value::num(v.iter().enumerate().map(|(i, x)| x / (1.0 + r).powi(i as i32 + 1)).sum()))
        }
        "IRR" => {
            need(a, 1, 2)?;
            let v = numbers(e, &a[..1], Mode::Plain)?;
            let mut r = opt_num(e, a, 1, 0.1)?;
            if !v.iter().any(|x| *x > 0.0) || !v.iter().any(|x| *x < 0.0) {
                return Err(ErrKind::Num);
            }
            for _ in 0..200 {
                let f: f64 = v.iter().enumerate().map(|(i, x)| x / (1.0 + r).powi(i as i32)).sum();
                let d: f64 = v.iter().enumerate().map(|(i, x)| -(i as f64) * x / (1.0 + r).powi(i as i32 + 1)).sum();
                if d == 0.0 {
                    break;
                }
                let nr = r - f / d;
                if (nr - r).abs() < 1e-10 {
                    return Ok(Value::num(nr));
                }
                r = nr;
            }
            Err(ErrKind::Num)
        }
        _ => Err(ErrKind::Name),
    }
}

/// A date given as a serial or as text such as "2024-01-31".
fn date_arg(v: &Value) -> R<f64> {
    match v {
        Value::Text(s) => parse_number_text(s).ok_or(ErrKind::Value),
        Value::Bool(_) => Err(ErrKind::Value),
        v => {
            let n = v.to_number()?;
            if n < 0.0 {
                Err(ErrKind::Num)
            } else {
                Ok(n)
            }
        }
    }
}

#[allow(dead_code)]
fn general_text(n: f64) -> String {
    general(n)
}
