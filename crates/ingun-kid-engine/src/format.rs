//! Excel number formats, for TEXT() and for showing cells: `0.00`, `#,##0`, `0%`,
//! `dd/mm/yyyy`, `d mmmm bbbb` (Thai Buddhist year), `[$฿-41E]#,##0.00`, sections
//! `positive;negative;zero;text` and so on.

use crate::dates;

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Lit(String),
    Digit(char), // 0 # ?
    Dot,
    Comma,
    Percent,
    Exp(bool), // E+ (true) or E-
    Date(String),
    AmPm(bool), // AM/PM (true) or A/P
    Text,       // @
}

fn split_sections(f: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut q = false;
    let mut esc = false;
    for ch in f.chars() {
        if esc {
            out.last_mut().unwrap().push(ch);
            esc = false;
            continue;
        }
        match ch {
            '\\' => {
                esc = true;
                out.last_mut().unwrap().push(ch);
            }
            '"' => {
                q = !q;
                out.last_mut().unwrap().push(ch);
            }
            ';' if !q => out.push(String::new()),
            _ => out.last_mut().unwrap().push(ch),
        }
    }
    out
}

fn tokenize(sec: &str) -> Vec<Part> {
    let c: Vec<char> = sec.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        match ch {
            '"' => {
                let mut s = String::new();
                i += 1;
                while i < c.len() && c[i] != '"' {
                    s.push(c[i]);
                    i += 1;
                }
                i += 1;
                out.push(Part::Lit(s));
            }
            '\\' => {
                if let Some(n) = c.get(i + 1) {
                    out.push(Part::Lit(n.to_string()));
                }
                i += 2;
            }
            '_' => {
                out.push(Part::Lit(" ".into()));
                i += 2;
            }
            '*' => i += 2,
            '[' => {
                let mut s = String::new();
                i += 1;
                while i < c.len() && c[i] != ']' {
                    s.push(c[i]);
                    i += 1;
                }
                i += 1;
                // [$฿-41E] shows ฿; colours and conditions show nothing.
                if let Some(r) = s.strip_prefix('$') {
                    let sym = r.split('-').next().unwrap_or("");
                    if !sym.is_empty() {
                        out.push(Part::Lit(sym.into()));
                    }
                } else if s.chars().all(|x| x.eq_ignore_ascii_case(&'h') || x.eq_ignore_ascii_case(&'m') || x.eq_ignore_ascii_case(&'s')) && !s.is_empty() {
                    out.push(Part::Date(format!("[{}]", s.to_lowercase())));
                }
            }
            '0' | '#' | '?' => {
                out.push(Part::Digit(ch));
                i += 1;
            }
            '.' => {
                out.push(Part::Dot);
                i += 1;
            }
            ',' => {
                out.push(Part::Comma);
                i += 1;
            }
            '%' => {
                out.push(Part::Percent);
                i += 1;
            }
            '@' => {
                out.push(Part::Text);
                i += 1;
            }
            'E' | 'e' if matches!(c.get(i + 1), Some('+') | Some('-')) => {
                out.push(Part::Exp(c[i + 1] == '+'));
                i += 2;
            }
            _ if c[i..].iter().collect::<String>().to_uppercase().starts_with("AM/PM") => {
                out.push(Part::AmPm(true));
                i += 5;
            }
            _ if c[i..].iter().collect::<String>().to_uppercase().starts_with("A/P") => {
                out.push(Part::AmPm(false));
                i += 3;
            }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' | 'b' | 'B' => {
                let l = ch.to_ascii_lowercase();
                let mut s = String::new();
                while i < c.len() && c[i].to_ascii_lowercase() == l {
                    s.push(l);
                    i += 1;
                }
                out.push(Part::Date(s));
            }
            _ => {
                out.push(Part::Lit(ch.to_string()));
                i += 1;
            }
        }
    }
    out
}

/// Formats a number with an Excel format code.
pub fn format_number(n: f64, fmt: &str) -> String {
    let f = fmt.trim();
    if f.is_empty() || f.eq_ignore_ascii_case("general") {
        return crate::value::general(n);
    }
    let secs = split_sections(f);
    let (sec, val, sign) = if n > 0.0 || secs.len() == 1 {
        (&secs[0], n, n < 0.0)
    } else if n < 0.0 {
        (&secs[1], -n, false)
    } else if secs.len() >= 3 {
        (&secs[2], n, false)
    } else {
        (&secs[0], n, false)
    };
    let parts = tokenize(sec);
    if parts.iter().any(|p| matches!(p, Part::Date(_) | Part::AmPm(_))) {
        return format_date(val, &parts, sign);
    }
    let s = format_plain(val, &parts);
    if sign && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        format!("-{s}")
    } else {
        s
    }
}

pub fn format_text(s: &str, fmt: &str) -> String {
    let secs = split_sections(fmt);
    if secs.len() >= 4 {
        return tokenize(&secs[3])
            .into_iter()
            .map(|p| match p {
                Part::Text => s.to_string(),
                Part::Lit(l) => l,
                _ => String::new(),
            })
            .collect();
    }
    if secs.len() == 1 && secs[0].contains('@') {
        return tokenize(&secs[0])
            .into_iter()
            .map(|p| match p {
                Part::Text => s.to_string(),
                Part::Lit(l) => l,
                _ => String::new(),
            })
            .collect();
    }
    s.to_string()
}

fn format_plain(mut v: f64, parts: &[Part]) -> String {
    let pct = parts.iter().filter(|p| **p == Part::Percent).count();
    for _ in 0..pct {
        v *= 100.0;
    }
    // Placeholders before and after the decimal point, and commas.
    let dot = parts.iter().position(|p| *p == Part::Dot);
    let exp = parts.iter().position(|p| matches!(p, Part::Exp(_)));
    let num_end = exp.unwrap_or(parts.len());
    let int_ph: Vec<char> = parts[..dot.unwrap_or(num_end)].iter().filter_map(|p| if let Part::Digit(c) = p { Some(*c) } else { None }).collect();
    let frac_ph: Vec<char> = match dot {
        Some(d) => parts[d + 1..num_end].iter().filter_map(|p| if let Part::Digit(c) = p { Some(*c) } else { None }).collect(),
        None => vec![],
    };
    // Trailing commas after the last digit scale by 1000; commas between digits group.
    let last_digit = parts[..num_end].iter().rposition(|p| matches!(p, Part::Digit(_))).unwrap_or(0);
    let first_digit = parts.iter().position(|p| matches!(p, Part::Digit(_))).unwrap_or(0);
    let mut scale = 0;
    let mut k = last_digit + 1;
    while k < num_end && parts[k] == Part::Comma {
        scale += 1;
        k += 1;
    }
    for _ in 0..scale {
        v /= 1000.0;
    }
    let group = parts[first_digit..last_digit.max(first_digit)].iter().any(|p| *p == Part::Comma)
        && dot.map_or(true, |d| parts[first_digit..d].iter().any(|p| *p == Part::Comma));

    if int_ph.is_empty() && frac_ph.is_empty() {
        // Literal text only, such as "-" for zero.
        return parts.iter().map(|p| if let Part::Lit(l) = p { l.clone() } else { String::new() }).collect();
    }

    let mut exp_str = String::new();
    if let Some(e) = exp {
        let plus = matches!(parts[e], Part::Exp(true));
        let exp_digits = parts[e + 1..].iter().filter(|p| matches!(p, Part::Digit(_))).count().max(1);
        let mut ex = 0i32;
        if v != 0.0 {
            ex = v.abs().log10().floor() as i32;
            let shift = int_ph.len().max(1) as i32 - 1;
            ex -= shift;
            v /= 10f64.powi(ex);
            // Rounding can carry into another digit.
            let r = round_half_away(v, frac_ph.len() as i32);
            if r.abs() >= 10f64.powi(shift + 1) {
                v /= 10.0;
                ex += 1;
            }
        }
        exp_str = format!("E{}{:0w$}", if ex < 0 { "-" } else if plus { "+" } else { "" }, ex.abs(), w = exp_digits);
    }

    let rounded = round_half_away(v, frac_ph.len() as i32);
    let txt = format!("{:.*}", frac_ph.len(), rounded.abs());
    let (ip, fp) = txt.split_once('.').unwrap_or((&txt, ""));
    // Integer digits.
    let mut int_s = if ip == "0" && !int_ph.contains(&'0') { String::new() } else { ip.to_string() };
    let min_int = int_ph.iter().filter(|c| **c == '0').count();
    while int_s.len() < min_int {
        int_s.insert(0, '0');
    }
    if group && int_s.len() > 3 {
        let b = int_s.as_bytes();
        let mut g = String::new();
        for (i, ch) in b.iter().enumerate() {
            if i > 0 && (b.len() - i) % 3 == 0 {
                g.push(',');
            }
            g.push(*ch as char);
        }
        int_s = g;
    }
    // Fraction digits: 0 keeps, # drops trailing zeros, ? pads with a space.
    let mut fr: Vec<char> = fp.chars().collect();
    for (i, ph) in frac_ph.iter().enumerate().rev() {
        if fr.get(i) == Some(&'0') && *ph != '0' && fr[i + 1..].iter().all(|c| *c == ' ' || *c == '\0') {
            fr[i] = if *ph == '?' { ' ' } else { '\0' };
        } else {
            break;
        }
    }
    let frac_s: String = fr.into_iter().filter(|c| *c != '\0').collect();

    // Put it together in the places of the format.
    let mut out = String::new();
    let mut put_int = false;
    let mut put_frac = false;
    for (i, p) in parts.iter().enumerate() {
        if exp.map_or(false, |e| i >= e) {
            if i == exp.unwrap() {
                out.push_str(&exp_str);
            }
            if let Part::Lit(l) = p {
                out.push_str(l);
            }
            continue;
        }
        match p {
            Part::Lit(l) => out.push_str(l),
            Part::Percent => out.push('%'),
            Part::Digit(_) if dot.map_or(true, |d| i < d) => {
                if !put_int {
                    out.push_str(&int_s);
                    put_int = true;
                }
            }
            Part::Dot => {
                if !int_s.is_empty() || !put_int {
                    if !put_int {
                        out.push_str(&int_s);
                        put_int = true;
                    }
                }
                if !frac_s.is_empty() || frac_ph.contains(&'0') {
                    out.push('.');
                }
            }
            Part::Digit(_) => {
                if !put_frac {
                    out.push_str(&frac_s);
                    put_frac = true;
                }
            }
            _ => {}
        }
    }
    out
}

/// Rounds half away from zero at `d` decimals, on the 15-digit value Excel keeps, so
/// 2.675 rounds to 2.68 as it does in Excel.
pub fn round_half_away(n: f64, d: i32) -> f64 {
    if !n.is_finite() || n == 0.0 {
        return n;
    }
    // The 15 significant digits Excel keeps, as decimal text: 2.675 is 2.67500000000000,
    // not the binary 2.67499999...
    let s = format!("{:.14e}", n.abs());
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let mut digits: Vec<u8> = m.bytes().filter(|b| b.is_ascii_digit()).map(|b| b - b'0').collect();
    let mut point = e + 1; // digits before the decimal point
    let keep = point + d;
    let sign = if n < 0.0 { -1.0 } else { 1.0 };
    if keep < 0 {
        return 0.0;
    }
    if keep == 0 {
        return if digits[0] >= 5 { sign * 10f64.powi(-d) } else { 0.0 };
    }
    let keep = keep as usize;
    if keep >= digits.len() {
        return n;
    }
    let up = digits[keep] >= 5;
    digits.truncate(keep);
    if up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                point += 1;
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let txt: String = digits.iter().map(|x| (b'0' + x) as char).collect();
    let v: f64 = format!("{txt}e{}", point - digits.len() as i32).parse().unwrap_or(0.0);
    sign * v
}

fn format_date(v: f64, parts: &[Part], sign: bool) -> String {
    let Some((y, mo, d)) = dates::ymd(v) else { return "#".repeat(8) };
    let frac = v - v.floor();
    let mut secs_total = (frac * 86_400.0).round() as i64;
    if secs_total >= 86_400 {
        secs_total = 86_399;
    }
    let (h, mi, s) = (secs_total / 3600, (secs_total / 60) % 60, secs_total % 60);
    let has_ampm = parts.iter().any(|p| matches!(p, Part::AmPm(_)));
    let mut out = String::new();
    if sign {
        out.push('-');
    }
    // m means minutes after an h or before an s.
    let kinds: Vec<Option<String>> = parts.iter().map(|p| if let Part::Date(s) = p { Some(s.clone()) } else { None }).collect();
    for (i, p) in parts.iter().enumerate() {
        match p {
            Part::Lit(l) => out.push_str(l),
            Part::Digit(c) => out.push(*c),
            Part::Dot => out.push('.'),
            Part::Comma => out.push(','),
            Part::Percent => out.push('%'),
            Part::Text | Part::Exp(_) => {}
            Part::AmPm(full) => {
                let pm = h >= 12;
                out.push_str(match (full, pm) {
                    (true, true) => "PM",
                    (true, false) => "AM",
                    (false, true) => "P",
                    (false, false) => "A",
                });
            }
            Part::Date(code) => {
                let prev = kinds[..i].iter().rev().flatten().next();
                let next = kinds[i + 1..].iter().flatten().next();
                let is_min = code.starts_with('m')
                    && code.len() <= 2
                    && (prev.map_or(false, |p| p.starts_with('h') || p.starts_with("[h")) || next.map_or(false, |n| n.starts_with('s')));
                let hh = if has_ampm { if h % 12 == 0 { 12 } else { h % 12 } } else { h };
                let txt = match code.as_str() {
                    "yy" => format!("{:02}", y % 100),
                    c if c.starts_with('y') => format!("{y}"),
                    "bb" => format!("{:02}", (y + 543) % 100),
                    c if c.starts_with('b') => format!("{}", y + 543),
                    "d" => d.to_string(),
                    "dd" => format!("{d:02}"),
                    "ddd" => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][(dates::weekday(v) - 1) as usize].into(),
                    c if c.starts_with("dddd") => ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][(dates::weekday(v) - 1) as usize].into(),
                    "m" if is_min => mi.to_string(),
                    "mm" if is_min => format!("{mi:02}"),
                    "m" => mo.to_string(),
                    "mm" => format!("{mo:02}"),
                    "mmm" => dates::MONTHS[(mo - 1) as usize][..3].into(),
                    "mmmmm" => dates::MONTHS[(mo - 1) as usize][..1].into(),
                    c if c.starts_with("mmmm") => dates::MONTHS[(mo - 1) as usize].into(),
                    "h" => hh.to_string(),
                    c if c.starts_with('h') => format!("{hh:02}"),
                    "s" => s.to_string(),
                    c if c.starts_with('s') => format!("{s:02}"),
                    "[h]" | "[hh]" => ((v * 24.0).floor() as i64).to_string(),
                    "[m]" | "[mm]" => ((v * 1440.0).floor() as i64).to_string(),
                    "[s]" | "[ss]" => ((v * 86_400.0).round() as i64).to_string(),
                    other => other.to_string(),
                };
                out.push_str(&txt);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formats() {
        assert_eq!(format_number(1234.567, "0.00"), "1234.57");
        assert_eq!(format_number(1234.567, "#,##0.00"), "1,234.57");
        assert_eq!(format_number(1234567.0, "#,##0"), "1,234,567");
        assert_eq!(format_number(-1234.5, "#,##0.00"), "-1,234.50");
        assert_eq!(format_number(0.256, "0%"), "26%");
        assert_eq!(format_number(0.2567, "0.0%"), "25.7%");
        assert_eq!(format_number(5.0, "000"), "005");
        assert_eq!(format_number(2.675, "0.00"), "2.68");
        assert_eq!(format_number(1.5, "#.##"), "1.5");
        assert_eq!(format_number(12345.0, "0.00E+00"), "1.23E+04");
        assert_eq!(format_number(-5.0, "0;(0)"), "(5)");
        assert_eq!(format_number(0.0, "0;-0;\"-\""), "-");
        assert_eq!(format_number(1500000.0, "#,##0,\"K\""), "1,500K");
        assert_eq!(format_number(1234.5, "[$฿-41E]#,##0.00"), "฿1,234.50");
        assert_eq!(format_number(0.5, "0.00"), "0.50");
        assert_eq!(format_number(0.5, "#.00"), ".50");
    }

    #[test]
    fn date_formats() {
        assert_eq!(format_number(45322.0, "dd/mm/yyyy"), "31/01/2024");
        assert_eq!(format_number(45322.0, "d mmm yyyy"), "31 Jan 2024");
        assert_eq!(format_number(45322.0, "d/m/bbbb"), "31/1/2567");
        assert_eq!(format_number(45322.0, "dddd"), "Wednesday");
        assert_eq!(format_number(45322.75, "hh:mm"), "18:00");
        assert_eq!(format_number(45322.75, "h:mm AM/PM"), "6:00 PM");
        assert_eq!(format_number(1.5, "[h]:mm"), "36:00");
        assert_eq!(format_number(45322.0, "yyyy-mm-dd"), "2024-01-31");
    }

    #[test]
    fn rounding_like_excel() {
        assert_eq!(round_half_away(2.675, 2), 2.68);
        assert_eq!(round_half_away(-2.5, 0), -3.0);
        assert_eq!(round_half_away(1.005, 2), 1.01);
        assert_eq!(round_half_away(1234.5678, -2), 1200.0);
        assert_eq!(round_half_away(0.125, 2), 0.13);
        assert_eq!(round_half_away(999.5, 0), 1000.0);
        assert_eq!(round_half_away(0.0004, 2), 0.0);
    }
}
