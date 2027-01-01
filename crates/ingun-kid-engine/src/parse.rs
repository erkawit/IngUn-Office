//! Formula text to a tree, following Excel's grammar and operator order:
//! `:` (range), then `-` (negation), `%`, `^`, `* /`, `+ -`, `&`, and the comparisons.
//! Arguments are separated by `,` (or `;`, as in the Thai and European versions).

use crate::value::ErrKind;

#[derive(Debug, Clone, PartialEq)]
pub struct CellRef {
    pub sheet: Option<String>,
    pub row: u32,
    pub col: u32,
    pub row_abs: bool,
    pub col_abs: bool,
}

/// A rectangle of cells. `row2`/`col2` of `u32::MAX` mean "to the end" (A:A, 1:1).
#[derive(Debug, Clone, PartialEq)]
pub struct RangeRef {
    pub sheet: Option<String>,
    pub row1: u32,
    pub col1: u32,
    pub row2: u32,
    pub col2: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Err(ErrKind),
    Ref(CellRef),
    Range(RangeRef),
    Neg(Box<Expr>),
    Percent(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Func(String, Vec<Expr>),
    Array(Vec<Vec<Expr>>),
    /// An argument left out, as in `IF(A1,,1)`.
    Missing,
    /// A name that is not a function or a cell: `#NAME?`.
    Name(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Err(ErrKind),
    /// A word: a function, a cell (`A1`, `$B$2`), a column (`A`), TRUE/FALSE, or a
    /// sheet name when `!` follows.
    Word(String),
    Sheet(String),
    Op(char),
    Le,
    Ge,
    Ne,
    LParen,
    RParen,
    Sep,
    Colon,
    LBrace,
    RBrace,
    Semi,
}

fn lex(src: &str) -> Result<Vec<Tok>, ErrKind> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    // Inside `{...}` a `;` starts a new row; elsewhere it separates arguments.
    let mut brace = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '"' => {
                i += 1;
                let mut s = String::new();
                loop {
                    if i >= c.len() {
                        return Err(ErrKind::Value);
                    }
                    if c[i] == '"' {
                        if i + 1 < c.len() && c[i + 1] == '"' {
                            s.push('"');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    s.push(c[i]);
                    i += 1;
                }
                out.push(Tok::Str(s));
            }
            '\'' => {
                // 'Sheet name'!A1
                i += 1;
                let mut s = String::new();
                loop {
                    if i >= c.len() {
                        return Err(ErrKind::Ref);
                    }
                    if c[i] == '\'' {
                        if i + 1 < c.len() && c[i + 1] == '\'' {
                            s.push('\'');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    s.push(c[i]);
                    i += 1;
                }
                if i < c.len() && c[i] == '!' {
                    i += 1;
                    out.push(Tok::Sheet(s));
                } else {
                    return Err(ErrKind::Ref);
                }
            }
            '#' => {
                let rest: String = c[i..].iter().collect();
                let up = rest.to_ascii_uppercase();
                let mut found = None;
                for (text, k) in [
                    ("#DIV/0!", ErrKind::Div0),
                    ("#N/A", ErrKind::NA),
                    ("#NAME?", ErrKind::Name),
                    ("#NULL!", ErrKind::Null),
                    ("#NUM!", ErrKind::Num),
                    ("#REF!", ErrKind::Ref),
                    ("#VALUE!", ErrKind::Value),
                ] {
                    if up.starts_with(text) {
                        found = Some((text.chars().count(), k));
                        break;
                    }
                }
                let (n, k) = found.ok_or(ErrKind::Name)?;
                out.push(Tok::Err(k));
                i += n;
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                    i += 1;
                }
                if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
                    let mut j = i + 1;
                    if j < c.len() && (c[j] == '+' || c[j] == '-') {
                        j += 1;
                    }
                    if j < c.len() && c[j].is_ascii_digit() {
                        i = j;
                        while i < c.len() && c[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                // A row-only reference such as 1:1 is read as two numbers and a colon.
                let s: String = c[start..i].iter().collect();
                if i < c.len() && (c[i].is_alphabetic() || c[i] == '_') && !s.contains('.') {
                    // Something like 2A is not valid.
                    return Err(ErrKind::Name);
                }
                out.push(Tok::Num(s.parse().map_err(|_| ErrKind::Value)?));
            }
            '+' | '-' | '*' | '/' | '^' | '&' | '%' | '=' => {
                out.push(Tok::Op(ch));
                i += 1;
            }
            '<' => {
                if c.get(i + 1) == Some(&'=') {
                    out.push(Tok::Le);
                    i += 2;
                } else if c.get(i + 1) == Some(&'>') {
                    out.push(Tok::Ne);
                    i += 2;
                } else {
                    out.push(Tok::Op('<'));
                    i += 1;
                }
            }
            '>' => {
                if c.get(i + 1) == Some(&'=') {
                    out.push(Tok::Ge);
                    i += 2;
                } else {
                    out.push(Tok::Op('>'));
                    i += 1;
                }
            }
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            ',' => {
                out.push(Tok::Sep);
                i += 1;
            }
            ';' => {
                out.push(if brace > 0 { Tok::Semi } else { Tok::Sep });
                i += 1;
            }
            ':' => {
                out.push(Tok::Colon);
                i += 1;
            }
            '{' => {
                brace += 1;
                out.push(Tok::LBrace);
                i += 1;
            }
            '}' => {
                brace -= 1;
                out.push(Tok::RBrace);
                i += 1;
            }
            ch if ch.is_alphabetic() || ch == '_' || ch == '$' || ch == '\\' => {
                let start = i;
                while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '_' | '$' | '.' | '\\')) {
                    i += 1;
                }
                let w: String = c[start..i].iter().collect();
                if i < c.len() && c[i] == '!' {
                    i += 1;
                    out.push(Tok::Sheet(w));
                } else {
                    out.push(Tok::Word(w));
                }
            }
            _ => return Err(ErrKind::Name),
        }
    }
    Ok(out)
}

/// `A1`, `$A$1`, `a1` → (row, col, row_abs, col_abs), zero-based.
pub fn parse_cell(word: &str) -> Option<(u32, u32, bool, bool)> {
    let b = word.as_bytes();
    let mut i = 0;
    let col_abs = b.first() == Some(&b'$');
    if col_abs {
        i += 1;
    }
    let cs = i;
    while i < b.len() && b[i].is_ascii_alphabetic() {
        i += 1;
    }
    if i == cs || i - cs > 3 {
        return None;
    }
    let letters = &word[cs..i];
    let row_abs = b.get(i) == Some(&b'$');
    if row_abs {
        i += 1;
    }
    let rs = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == rs || i != b.len() {
        return None;
    }
    let row: u32 = word[rs..i].parse().ok()?;
    let col = col_number(letters)?;
    if row == 0 || row > 1_048_576 || col > 16_384 {
        return None;
    }
    Some((row - 1, col - 1, row_abs, col_abs))
}

fn col_number(letters: &str) -> Option<u32> {
    let mut col = 0u32;
    for ch in letters.chars() {
        let u = ch.to_ascii_uppercase();
        if !u.is_ascii_uppercase() {
            return None;
        }
        col = col * 26 + (u as u32 - 'A' as u32 + 1);
    }
    Some(col)
}

/// A column alone: `A`, `$XFD`.
fn parse_col(word: &str) -> Option<u32> {
    let w = word.strip_prefix('$').unwrap_or(word);
    if w.is_empty() || w.len() > 3 || !w.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let n = col_number(w)?;
    (n <= 16_384).then(|| n - 1)
}

pub fn parse(src: &str) -> Result<Expr, ErrKind> {
    let toks = lex(src)?;
    let mut p = Parser { t: toks, i: 0 };
    let e = p.comparison()?;
    if p.i != p.t.len() {
        return Err(ErrKind::Name);
    }
    Ok(e)
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn peek_at(&self, n: usize) -> Option<&Tok> {
        self.t.get(self.i + n)
    }
    fn bump(&mut self) -> Option<Tok> {
        let t = self.t.get(self.i).cloned();
        self.i += 1;
        t
    }

    fn comparison(&mut self) -> Result<Expr, ErrKind> {
        let mut l = self.concat()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op('=')) => BinOp::Eq,
                Some(Tok::Ne) => BinOp::Ne,
                Some(Tok::Op('<')) => BinOp::Lt,
                Some(Tok::Le) => BinOp::Le,
                Some(Tok::Op('>')) => BinOp::Gt,
                Some(Tok::Ge) => BinOp::Ge,
                _ => return Ok(l),
            };
            self.i += 1;
            let r = self.concat()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn concat(&mut self) -> Result<Expr, ErrKind> {
        let mut l = self.additive()?;
        while self.peek() == Some(&Tok::Op('&')) {
            self.i += 1;
            let r = self.additive()?;
            l = Expr::Bin(BinOp::Concat, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn additive(&mut self) -> Result<Expr, ErrKind> {
        let mut l = self.mult()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op('+')) => BinOp::Add,
                Some(Tok::Op('-')) => BinOp::Sub,
                _ => return Ok(l),
            };
            self.i += 1;
            let r = self.mult()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn mult(&mut self) -> Result<Expr, ErrKind> {
        let mut l = self.power()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op('*')) => BinOp::Mul,
                Some(Tok::Op('/')) => BinOp::Div,
                _ => return Ok(l),
            };
            self.i += 1;
            let r = self.power()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    // Excel: 2^3^2 = 64 (left to right) and -2^2 = 4 (negation first).
    fn power(&mut self) -> Result<Expr, ErrKind> {
        let mut l = self.unary()?;
        while self.peek() == Some(&Tok::Op('^')) {
            self.i += 1;
            let r = self.unary()?;
            l = Expr::Bin(BinOp::Pow, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn unary(&mut self) -> Result<Expr, ErrKind> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.i += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(Tok::Op('+')) => {
                self.i += 1;
                self.unary()
            }
            _ => {
                let mut e = self.primary()?;
                while self.peek() == Some(&Tok::Op('%')) {
                    self.i += 1;
                    e = Expr::Percent(Box::new(e));
                }
                Ok(e)
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, ErrKind> {
        let sheet = if let Some(Tok::Sheet(s)) = self.peek().cloned() {
            self.i += 1;
            Some(s)
        } else {
            None
        };
        match self.bump() {
            Some(Tok::Num(n)) => {
                // 1:3 (whole rows)
                if n.fract() == 0.0 && n >= 1.0 && self.peek() == Some(&Tok::Colon) {
                    if let Some(Tok::Num(m)) = self.peek_at(1).cloned() {
                        if m.fract() == 0.0 && m >= 1.0 {
                            self.i += 2;
                            let (a, b) = (n as u32 - 1, m as u32 - 1);
                            return Ok(Expr::Range(RangeRef { sheet, row1: a.min(b), col1: 0, row2: a.max(b), col2: u32::MAX }));
                        }
                    }
                }
                if sheet.is_some() {
                    return Err(ErrKind::Ref);
                }
                Ok(Expr::Num(n))
            }
            Some(Tok::Str(s)) if sheet.is_none() => Ok(Expr::Str(s)),
            Some(Tok::Err(k)) if sheet.is_none() => Ok(Expr::Err(k)),
            Some(Tok::LParen) if sheet.is_none() => {
                let e = self.comparison()?;
                if self.bump() != Some(Tok::RParen) {
                    return Err(ErrKind::Name);
                }
                Ok(e)
            }
            Some(Tok::LBrace) if sheet.is_none() => self.array(),
            Some(Tok::Word(w)) => self.word(w, sheet),
            _ => Err(ErrKind::Name),
        }
    }

    fn array(&mut self) -> Result<Expr, ErrKind> {
        let mut rows = vec![vec![]];
        loop {
            let neg = if self.peek() == Some(&Tok::Op('-')) {
                self.i += 1;
                true
            } else {
                false
            };
            let item = match self.bump() {
                Some(Tok::Num(n)) => Expr::Num(if neg { -n } else { n }),
                Some(Tok::Str(s)) if !neg => Expr::Str(s),
                Some(Tok::Err(k)) if !neg => Expr::Err(k),
                Some(Tok::Word(w)) if !neg && w.eq_ignore_ascii_case("TRUE") => Expr::Bool(true),
                Some(Tok::Word(w)) if !neg && w.eq_ignore_ascii_case("FALSE") => Expr::Bool(false),
                _ => return Err(ErrKind::Value),
            };
            rows.last_mut().unwrap().push(item);
            match self.bump() {
                Some(Tok::Sep) => {}
                Some(Tok::Semi) => rows.push(vec![]),
                Some(Tok::RBrace) => break,
                _ => return Err(ErrKind::Value),
            }
        }
        let w = rows[0].len();
        if rows.iter().any(|r| r.len() != w) {
            return Err(ErrKind::Value);
        }
        Ok(Expr::Array(rows))
    }

    fn word(&mut self, w: String, sheet: Option<String>) -> Result<Expr, ErrKind> {
        // Function call
        if sheet.is_none() && self.peek() == Some(&Tok::LParen) {
            self.i += 1;
            let name = w.to_ascii_uppercase();
            let name = name.strip_prefix("_XLFN.").map(str::to_string).unwrap_or(name);
            let mut args = Vec::new();
            if self.peek() == Some(&Tok::RParen) {
                self.i += 1;
                return Ok(Expr::Func(name, args));
            }
            loop {
                if matches!(self.peek(), Some(Tok::Sep) | Some(Tok::RParen)) {
                    args.push(Expr::Missing);
                } else {
                    args.push(self.comparison()?);
                }
                match self.bump() {
                    Some(Tok::Sep) => {}
                    Some(Tok::RParen) => break,
                    _ => return Err(ErrKind::Name),
                }
            }
            return Ok(Expr::Func(name, args));
        }
        // Cell or range
        if let Some((r, c, ra, ca)) = parse_cell(&w) {
            if self.peek() == Some(&Tok::Colon) {
                if let Some(Tok::Word(w2)) = self.peek_at(1).cloned() {
                    if let Some((r2, c2, _, _)) = parse_cell(&w2) {
                        self.i += 2;
                        return Ok(Expr::Range(RangeRef { sheet, row1: r.min(r2), col1: c.min(c2), row2: r.max(r2), col2: c.max(c2) }));
                    }
                }
                // Sheet1!A1:Sheet1!B2
                if let (Some(Tok::Sheet(_)), Some(Tok::Word(w2))) = (self.peek_at(1).cloned(), self.peek_at(2).cloned()) {
                    if let Some((r2, c2, _, _)) = parse_cell(&w2) {
                        self.i += 3;
                        return Ok(Expr::Range(RangeRef { sheet, row1: r.min(r2), col1: c.min(c2), row2: r.max(r2), col2: c.max(c2) }));
                    }
                }
                return Err(ErrKind::Ref);
            }
            return Ok(Expr::Ref(CellRef { sheet, row: r, col: c, row_abs: ra, col_abs: ca }));
        }
        // Whole columns: A:C
        if let Some(c1) = parse_col(&w) {
            if self.peek() == Some(&Tok::Colon) {
                if let Some(Tok::Word(w2)) = self.peek_at(1).cloned() {
                    if let Some(c2) = parse_col(&w2) {
                        self.i += 2;
                        return Ok(Expr::Range(RangeRef { sheet, row1: 0, col1: c1.min(c2), row2: u32::MAX, col2: c1.max(c2) }));
                    }
                }
            }
        }
        if sheet.is_some() {
            return Err(ErrKind::Ref);
        }
        match w.to_ascii_uppercase().as_str() {
            "TRUE" => Ok(Expr::Bool(true)),
            "FALSE" => Ok(Expr::Bool(false)),
            _ => Ok(Expr::Name(w)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_follows_excel() {
        // -2^2 is (-2)^2
        assert!(matches!(parse("-2^2").unwrap(), Expr::Bin(BinOp::Pow, _, _)));
        // 1+2*3
        match parse("1+2*3").unwrap() {
            Expr::Bin(BinOp::Add, _, r) => assert!(matches!(*r, Expr::Bin(BinOp::Mul, _, _))),
            e => panic!("{e:?}"),
        }
        // "a"&1+2 is "a"&(1+2)
        assert!(matches!(parse("\"a\"&1+2").unwrap(), Expr::Bin(BinOp::Concat, _, _)));
    }

    #[test]
    fn references() {
        assert_eq!(parse_cell("$B$3"), Some((2, 1, true, true)));
        assert_eq!(parse_cell("aa10"), Some((9, 26, false, false)));
        assert!(matches!(parse("A:A").unwrap(), Expr::Range(RangeRef { col1: 0, col2: 0, row2: u32::MAX, .. })));
        assert!(matches!(parse("2:5").unwrap(), Expr::Range(RangeRef { row1: 1, row2: 4, .. })));
        match parse("'งบ ปี 67'!B2:A1").unwrap() {
            Expr::Range(r) => {
                assert_eq!(r.sheet.as_deref(), Some("งบ ปี 67"));
                assert_eq!((r.row1, r.col1, r.row2, r.col2), (0, 0, 1, 1));
            }
            e => panic!("{e:?}"),
        }
        assert!(matches!(parse("Sheet2!C4").unwrap(), Expr::Ref(CellRef { row: 3, col: 2, .. })));
        assert!(matches!(parse("SUM(A1,,B2)").unwrap(), Expr::Func(_, a) if a.len() == 3 && a[1] == Expr::Missing));
        assert!(matches!(parse("{1,2;3,4}").unwrap(), Expr::Array(r) if r.len() == 2 && r[1].len() == 2));
        assert!(matches!(parse("_xlfn.STDEV.S(A1:A3)").unwrap(), Expr::Func(n, _) if n == "STDEV.S"));
        assert!(matches!(parse("1.5E+3").unwrap(), Expr::Num(n) if n == 1500.0));
        assert!(matches!(parse("SUM(A1;A2)").unwrap(), Expr::Func(_, a) if a.len() == 2));
    }
}
