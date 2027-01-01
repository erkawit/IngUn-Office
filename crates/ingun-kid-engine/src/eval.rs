//! Works out the value of every formula in a workbook, as Excel does: errors are values
//! that pass through calculations (so IFERROR can catch them), IF only works out the
//! branch it takes, ranges of cells are arrays, and formulas may point at other sheets.

use crate::parse::{self, BinOp, CellRef, Expr, RangeRef};
use crate::value::{parse_number_text, ErrKind, Value, R};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub type Key = (usize, u32, u32);

pub struct Sheet {
    pub name: String,
    pub cells: HashMap<(u32, u32), String>,
    /// Rows and columns in use (one past the last), for whole-column ranges.
    pub rows: u32,
    pub cols: u32,
}

impl Sheet {
    pub fn new(name: &str, cells: HashMap<(u32, u32), String>) -> Sheet {
        let rows = cells.keys().map(|k| k.0 + 1).max().unwrap_or(0);
        let cols = cells.keys().map(|k| k.1 + 1).max().unwrap_or(0);
        Sheet { name: name.to_string(), cells, rows, cols }
    }
}

pub struct Engine<'a> {
    pub sheets: &'a [Sheet],
    parsed: HashMap<Key, Rc<Result<Expr, ErrKind>>>,
    values: HashMap<Key, Value>,
    visiting: HashSet<Key>,
    /// The cell whose formula is being worked out.
    pub pos: Key,
    /// TODAY() and NOW() as serials, fixed for one recalculation.
    pub now: f64,
    rng: u64,
}

/// A value that came from a reference keeps that fact: SUM(A1:A3) skips text in the
/// cells, while SUM("3") counts the text.
pub struct Arg {
    pub value: Value,
    pub from_ref: bool,
}

impl<'a> Engine<'a> {
    pub fn new(sheets: &'a [Sheet], now: f64, seed: u64) -> Self {
        Engine { sheets, parsed: HashMap::new(), values: HashMap::new(), visiting: HashSet::new(), pos: (0, 0, 0), now, rng: seed | 1 }
    }

    pub fn random(&mut self) -> f64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn sheet_index(&self, name: &Option<String>) -> R<usize> {
        match name {
            None => Ok(self.pos.0),
            Some(n) => self.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(n) || s.name == *n).ok_or(ErrKind::Ref),
        }
    }

    /// Is this cell a formula (raw text starting with `=`)?
    #[allow(dead_code)]
    pub fn is_formula(&self, key: Key) -> bool {
        self.sheets.get(key.0).and_then(|s| s.cells.get(&(key.1, key.2))).map_or(false, |r| r.trim_start().starts_with('='))
    }

    pub fn raw(&self, key: Key) -> Option<&str> {
        self.sheets.get(key.0).and_then(|s| s.cells.get(&(key.1, key.2))).map(|s| s.as_str())
    }

    /// The value of one cell.
    pub fn cell(&mut self, key: Key) -> Value {
        if let Some(v) = self.values.get(&key) {
            return v.clone();
        }
        let Some(raw) = self.raw(key).map(str::to_string) else { return Value::Empty };
        let t = raw.trim_start();
        let v = if let Some(f) = t.strip_prefix('=') {
            if !self.visiting.insert(key) {
                return Value::Error(ErrKind::Cycle);
            }
            let expr = self.parsed.entry(key).or_insert_with(|| Rc::new(parse::parse(f))).clone();
            let saved = self.pos;
            self.pos = key;
            let v = match &*expr {
                Ok(e) => self.eval_top(e),
                Err(k) => Value::Error(*k),
            };
            self.pos = saved;
            self.visiting.remove(&key);
            v
        } else {
            typed_value(&raw)
        };
        self.values.insert(key, v.clone());
        v
    }

    /// Works out a formula as if it stood in cell `pos`, without putting it there.
    pub fn eval_formula(&mut self, formula: &str, pos: Key) -> Value {
        let saved = self.pos;
        self.pos = pos;
        let f = formula.trim_start().strip_prefix('=').unwrap_or(formula);
        let v = match parse::parse(f) {
            Ok(e) => self.eval_top(&e),
            Err(k) => Value::Error(k),
        };
        self.pos = saved;
        v
    }

    fn eval_top(&mut self, e: &Expr) -> Value {
        let v = match e {
            // =A1:A3 shows the cell in the formula's own row or column (implicit intersection).
            Expr::Range(r) => self.intersect(r),
            _ => self.eval(e),
        };
        match v {
            Value::Array(_) => v.scalar(),
            Value::Empty => Value::Number(0.0),
            v => v,
        }
    }

    fn intersect(&mut self, r: &RangeRef) -> Value {
        let Ok(s) = self.sheet_index(&r.sheet) else { return Value::Error(ErrKind::Ref) };
        let (_, pr, pc) = self.pos;
        if r.col1 == r.col2 && pr >= r.row1 && pr <= r.row2 {
            return self.cell((s, pr, r.col1));
        }
        if r.row1 == r.row2 && pc >= r.col1 && pc <= r.col2 {
            return self.cell((s, r.row1, pc));
        }
        if r.row1 == r.row2 && r.col1 == r.col2 {
            return self.cell((s, r.row1, r.col1));
        }
        Value::Error(ErrKind::Value)
    }

    /// The rows and columns a range covers, with whole rows and columns cut to the cells
    /// in use.
    pub fn bounds(&self, r: &RangeRef) -> R<(usize, u32, u32, u32, u32)> {
        let s = self.sheet_index(&r.sheet)?;
        let sh = &self.sheets[s];
        let mut row2 = r.row2;
        let mut col2 = r.col2;
        if row2 == u32::MAX || row2 >= 65_536 && row2 >= sh.rows {
            row2 = sh.rows.max(r.row1 + 1) - 1;
        }
        if col2 == u32::MAX || col2 >= 1024 && col2 >= sh.cols {
            col2 = sh.cols.max(r.col1 + 1) - 1;
        }
        Ok((s, r.row1, r.col1, row2.max(r.row1), col2.max(r.col1)))
    }

    pub fn range(&mut self, r: &RangeRef) -> Value {
        let Ok((s, r1, c1, r2, c2)) = self.bounds(r) else { return Value::Error(ErrKind::Ref) };
        let mut rows = Vec::with_capacity((r2 - r1 + 1) as usize);
        for row in r1..=r2 {
            let mut v = Vec::with_capacity((c2 - c1 + 1) as usize);
            for col in c1..=c2 {
                v.push(self.cell((s, row, col)));
            }
            rows.push(v);
        }
        Value::Array(rows)
    }

    pub fn eval(&mut self, e: &Expr) -> Value {
        match e {
            Expr::Num(n) => Value::Number(*n),
            Expr::Str(s) => Value::Text(s.clone()),
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Err(k) => Value::Error(*k),
            Expr::Missing => Value::Empty,
            Expr::Name(_) => Value::Error(ErrKind::Name),
            Expr::Ref(CellRef { sheet, row, col, .. }) => match self.sheet_index(sheet) {
                Ok(s) => self.cell((s, *row, *col)),
                Err(k) => Value::Error(k),
            },
            Expr::Range(r) => self.range(r),
            Expr::Array(rows) => Value::Array(rows.iter().map(|r| r.iter().map(|x| self.eval(x)).collect()).collect()),
            Expr::Neg(x) => {
                let v = self.eval(x);
                map1(v, |a| a.to_number().map(|n| Value::num(-n)).unwrap_or_else(Value::Error))
            }
            Expr::Percent(x) => {
                let v = self.eval(x);
                map1(v, |a| a.to_number().map(|n| Value::num(n / 100.0)).unwrap_or_else(Value::Error))
            }
            Expr::Bin(op, a, b) => {
                let va = self.eval(a);
                let vb = self.eval(b);
                map2(va, vb, |x, y| binop(*op, x, y))
            }
            Expr::Func(name, args) => crate::functions::call(self, name, args),
        }
    }

    /// A value in a place that takes one value: a range gives the cell in the formula's
    /// row or column, an array its first value.
    pub fn scalar(&mut self, e: &Expr) -> Value {
        match e {
            Expr::Range(r) => self.intersect(r),
            _ => self.eval(e).scalar(),
        }
    }

    pub fn arg(&mut self, e: &Expr) -> Arg {
        let from_ref = matches!(e, Expr::Ref(_) | Expr::Range(_));
        Arg { value: self.eval(e), from_ref }
    }
}

/// What a typed (non-formula) entry means: `'123` is text, `1,234` and `50%` are numbers,
/// TRUE is a logical value and a date such as 31/1/2567 is its serial.
pub fn typed_value(raw: &str) -> Value {
    if raw.is_empty() {
        return Value::Empty;
    }
    if let Some(t) = raw.strip_prefix('\'') {
        return Value::Text(t.to_string());
    }
    let t = raw.trim();
    if t.is_empty() {
        return Value::Text(raw.to_string());
    }
    if t.eq_ignore_ascii_case("TRUE") {
        return Value::Bool(true);
    }
    if t.eq_ignore_ascii_case("FALSE") {
        return Value::Bool(false);
    }
    for (text, k) in [("#DIV/0!", ErrKind::Div0), ("#N/A", ErrKind::NA), ("#VALUE!", ErrKind::Value), ("#REF!", ErrKind::Ref), ("#NAME?", ErrKind::Name), ("#NUM!", ErrKind::Num), ("#NULL!", ErrKind::Null)] {
        if t.eq_ignore_ascii_case(text) {
            return Value::Error(k);
        }
    }
    match parse_number_text(t) {
        Some(n) => Value::Number(n),
        None => Value::Text(raw.to_string()),
    }
}

/// Applies `f` to every value of an array (or to the one value).
pub fn map1(v: Value, f: impl Fn(&Value) -> Value) -> Value {
    match v {
        Value::Array(rows) => Value::Array(rows.iter().map(|r| r.iter().map(&f).collect()).collect()),
        v => f(&v),
    }
}

/// Pairs two values or arrays as Excel does: a single value goes with every item, and
/// where one array is shorter the missing places are #N/A.
pub fn map2(a: Value, b: Value, f: impl Fn(&Value, &Value) -> Value) -> Value {
    match (&a, &b) {
        (Value::Array(_), _) | (_, Value::Array(_)) => {
            let ga = as_grid(a);
            let gb = as_grid(b);
            let rows = ga.len().max(gb.len());
            let cols = ga[0].len().max(gb[0].len());
            let pick = |g: &Vec<Vec<Value>>, r: usize, c: usize| -> Value {
                let rr = if g.len() == 1 { 0 } else { r };
                let cc = if g[0].len() == 1 { 0 } else { c };
                g.get(rr).and_then(|row| row.get(cc)).cloned().unwrap_or(Value::Error(ErrKind::NA))
            };
            Value::Array((0..rows).map(|r| (0..cols).map(|c| f(&pick(&ga, r, c), &pick(&gb, r, c))).collect()).collect())
        }
        _ => f(&a, &b),
    }
}

pub fn as_grid(v: Value) -> Vec<Vec<Value>> {
    match v {
        Value::Array(rows) if !rows.is_empty() && !rows[0].is_empty() => rows,
        Value::Array(_) => vec![vec![Value::Empty]],
        v => vec![vec![v]],
    }
}

fn binop(op: BinOp, a: &Value, b: &Value) -> Value {
    if let Value::Error(k) = a {
        return Value::Error(*k);
    }
    if let Value::Error(k) = b {
        return Value::Error(*k);
    }
    match op {
        BinOp::Concat => match (a.to_text(), b.to_text()) {
            (Ok(x), Ok(y)) => Value::Text(x + &y),
            (Err(k), _) | (_, Err(k)) => Value::Error(k),
        },
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let o = compare(a, b);
            use std::cmp::Ordering::*;
            Value::Bool(match op {
                BinOp::Eq => o == Equal,
                BinOp::Ne => o != Equal,
                BinOp::Lt => o == Less,
                BinOp::Le => o != Greater,
                BinOp::Gt => o == Greater,
                _ => o != Less,
            })
        }
        _ => {
            let (x, y) = match (a.to_number(), b.to_number()) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(k), _) | (_, Err(k)) => return Value::Error(k),
            };
            match op {
                BinOp::Add => Value::num(x + y),
                BinOp::Sub => Value::num(x - y),
                BinOp::Mul => Value::num(x * y),
                BinOp::Div => {
                    if y == 0.0 {
                        Value::Error(ErrKind::Div0)
                    } else {
                        Value::num(x / y)
                    }
                }
                _ => {
                    if x == 0.0 && y == 0.0 {
                        return Value::Error(ErrKind::Num);
                    }
                    if x == 0.0 && y < 0.0 {
                        return Value::Error(ErrKind::Div0);
                    }
                    Value::num(x.powf(y))
                }
            }
        }
    }
}

/// Excel's order for comparing: numbers < text < logical values; text ignores case; an
/// empty cell is 0, "" or FALSE depending on what it is compared with.
pub fn compare(a: &Value, b: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn rank(v: &Value) -> u8 {
        match v {
            Value::Number(_) => 0,
            Value::Text(_) => 1,
            Value::Bool(_) => 2,
            _ => 3,
        }
    }
    let (a, b) = match (a, b) {
        (Value::Empty, Value::Empty) => return Ordering::Equal,
        (Value::Empty, Value::Number(_)) => (Value::Number(0.0), b.clone()),
        (Value::Empty, Value::Text(_)) => (Value::Text(String::new()), b.clone()),
        (Value::Empty, Value::Bool(_)) => (Value::Bool(false), b.clone()),
        (Value::Number(_), Value::Empty) => (a.clone(), Value::Number(0.0)),
        (Value::Text(_), Value::Empty) => (a.clone(), Value::Text(String::new())),
        (Value::Bool(_), Value::Empty) => (a.clone(), Value::Bool(false)),
        _ => (a.clone(), b.clone()),
    };
    match (&a, &b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (crate::value::round15(*x), crate::value::round15(*y));
            x.partial_cmp(&y).unwrap_or(Ordering::Equal)
        }
        (Value::Text(x), Value::Text(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        _ => rank(&a).cmp(&rank(&b)),
    }
}
