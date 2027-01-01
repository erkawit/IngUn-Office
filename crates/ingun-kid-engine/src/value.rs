//! Values as Excel has them, and the conversions between them.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrKind {
    Div0,
    NA,
    Name,
    Null,
    Num,
    Ref,
    Value,
    /// A formula that refers back to itself (Excel warns and shows 0).
    Cycle,
}

impl ErrKind {
    pub fn text(self) -> &'static str {
        match self {
            ErrKind::Div0 => "#DIV/0!",
            ErrKind::NA => "#N/A",
            ErrKind::Name => "#NAME?",
            ErrKind::Null => "#NULL!",
            ErrKind::Num => "#NUM!",
            ErrKind::Ref => "#REF!",
            ErrKind::Value => "#VALUE!",
            ErrKind::Cycle => "#CYCLE!",
        }
    }
    /// ERROR.TYPE numbers.
    pub fn code(self) -> f64 {
        match self {
            ErrKind::Null => 1.0,
            ErrKind::Div0 => 2.0,
            ErrKind::Value => 3.0,
            ErrKind::Ref => 4.0,
            ErrKind::Name => 5.0,
            ErrKind::Num => 6.0,
            ErrKind::NA => 7.0,
            ErrKind::Cycle => 4.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    Empty,
    Error(ErrKind),
    Array(Vec<Vec<Value>>),
}

pub type R<T> = Result<T, ErrKind>;

impl Value {
    pub fn num(n: f64) -> Value {
        if n.is_finite() {
            Value::Number(if n == 0.0 { 0.0 } else { n })
        } else {
            Value::Error(ErrKind::Num)
        }
    }

    /// The top-left value of an array, or the value itself.
    pub fn scalar(self) -> Value {
        match self {
            Value::Array(rows) => rows.into_iter().next().and_then(|r| r.into_iter().next()).unwrap_or(Value::Empty),
            v => v,
        }
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Value::Error(_))
    }

    /// Number from a value used in a calculation (`"3"+1` is 4, `TRUE+1` is 2).
    pub fn to_number(&self) -> R<f64> {
        match self {
            Value::Number(n) => Ok(*n),
            Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            Value::Empty => Ok(0.0),
            Value::Text(s) => parse_number_text(s).ok_or(ErrKind::Value),
            Value::Error(e) => Err(*e),
            Value::Array(_) => self.clone().scalar().to_number(),
        }
    }

    pub fn to_text(&self) -> R<String> {
        match self {
            Value::Number(n) => Ok(general(*n)),
            Value::Text(s) => Ok(s.clone()),
            Value::Bool(b) => Ok(if *b { "TRUE" } else { "FALSE" }.into()),
            Value::Empty => Ok(String::new()),
            Value::Error(e) => Err(*e),
            Value::Array(_) => self.clone().scalar().to_text(),
        }
    }

    pub fn to_bool(&self) -> R<bool> {
        match self {
            Value::Bool(b) => Ok(*b),
            Value::Number(n) => Ok(*n != 0.0),
            Value::Empty => Ok(false),
            Value::Text(s) => match s.trim().to_uppercase().as_str() {
                "TRUE" => Ok(true),
                "FALSE" => Ok(false),
                _ => Err(ErrKind::Value),
            },
            Value::Error(e) => Err(*e),
            Value::Array(_) => self.clone().scalar().to_bool(),
        }
    }

    /// What the cell shows, in Excel's General format.
    pub fn display(&self) -> String {
        match self {
            Value::Number(n) => general(*n),
            Value::Text(s) => s.clone(),
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
            Value::Empty => String::new(),
            Value::Error(e) => e.text().into(),
            Value::Array(_) => self.clone().scalar().display(),
        }
    }
}

/// Rounds to the 15 significant digits Excel keeps, so 0.1+0.2 is 0.3.
pub fn round15(n: f64) -> f64 {
    if n == 0.0 || !n.is_finite() {
        return n;
    }
    let s = format!("{:.14e}", n);
    s.parse().unwrap_or(n)
}

/// Excel's General number format: at most 11 characters, switching to 1.23457E+11 style
/// for very large or very small numbers.
pub fn general(n: f64) -> String {
    if !n.is_finite() {
        return "#NUM!".into();
    }
    let n = round15(n);
    if n == 0.0 {
        return "0".into();
    }
    let a = n.abs();
    if a >= 1e11 || a < 1e-9 {
        return scientific(n, 5);
    }
    let int_digits = if a < 1.0 { 1 } else { (a.log10().floor() as i32) + 1 };
    let decimals = (10 - int_digits).max(0) as usize;
    let mut s = format!("{:.*}", decimals, a);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s.replace('.', "").len() > 11 || s == "0" {
        return scientific(n, 5);
    }
    if n < 0.0 {
        format!("-{s}")
    } else {
        s
    }
}

pub fn scientific(n: f64, decimals: usize) -> String {
    let s = format!("{:.*e}", decimals, n);
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
    let e: i32 = e.parse().unwrap_or(0);
    format!("{m}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// A number typed as text: `1,234.5`, ` 42 `, `50%`, `-3`, `1E3`, `(12)`, `฿1,000`,
/// or a date such as `2024-01-31` or `31/1/2024`.
pub fn parse_number_text(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let (neg, t) = if t.starts_with('(') && t.ends_with(')') { (true, &t[1..t.len() - 1]) } else { (false, t) };
    let (pct, t) = match t.strip_suffix('%') {
        Some(r) => (true, r.trim_end()),
        None => (false, t),
    };
    let t = t.trim_start_matches(['$', '฿']).trim();
    let cleaned: String = t.chars().filter(|c| *c != ',').collect();
    let looks_numeric = !cleaned.is_empty()
        && cleaned.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        && cleaned.chars().any(|c| c.is_ascii_digit())
        && !cleaned.eq_ignore_ascii_case("e");
    if looks_numeric {
        if let Ok(mut v) = cleaned.parse::<f64>() {
            // Thousands separators must be in the right places (1,234 not 12,34).
            if t.contains(',') {
                let int_part = t.split('.').next().unwrap_or("").trim_start_matches(['-', '+']);
                let groups: Vec<&str> = int_part.split(',').collect();
                if groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3) {
                    return None;
                }
            }
            if pct {
                v /= 100.0;
            }
            return Some(if neg { -v } else { v });
        }
    }
    if !pct && !neg {
        if let Some(d) = crate::dates::parse_date_text(t) {
            return Some(d);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_format_matches_excel() {
        assert_eq!(general(0.1 + 0.2), "0.3");
        assert_eq!(general(1.0 / 3.0), "0.333333333");
        assert_eq!(general(2.0 / 3.0), "0.666666667");
        assert_eq!(general(1234567.891), "1234567.891");
        assert_eq!(general(-12.5), "-12.5");
        assert_eq!(general(123456789012.0), "1.23457E+11");
        assert_eq!(general(0.0000000001), "1E-10");
        assert_eq!(general(100.0), "100");
        assert_eq!(general(12345678901.0), "12345678901");
    }

    #[test]
    fn numbers_typed_as_text() {
        assert_eq!(parse_number_text("1,234.5"), Some(1234.5));
        assert_eq!(parse_number_text("50%"), Some(0.5));
        assert_eq!(parse_number_text("(12)"), Some(-12.0));
        assert_eq!(parse_number_text("12,34"), None);
        assert_eq!(parse_number_text("abc"), None);
        assert_eq!(parse_number_text("1e3"), Some(1000.0));
    }
}
