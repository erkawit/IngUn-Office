//! Excel date serials: 1 is 1 January 1900, and 60 is the 29 February 1900 that Excel
//! keeps for compatibility with Lotus 1-2-3, so later dates match Excel exactly.

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const EPOCH_1899_12_30: i64 = -25_569; // days_from_civil(1899, 12, 30)

/// DATE(y, m, d) with Excel's rules: months and days may overflow, years 0-1899 add 1900.
pub fn serial(y: i64, m: i64, d: i64) -> Option<f64> {
    let mut y = y;
    if (0..1900).contains(&y) {
        y += 1900;
    }
    if !(1900..=9999).contains(&y) {
        return None;
    }
    if y == 1900 && m == 2 && d == 29 {
        return Some(60.0);
    }
    // Carry the months over into years.
    let total_m = y * 12 + (m - 1);
    let (yy, mm) = (total_m.div_euclid(12), total_m.rem_euclid(12) + 1);
    let days = days_from_civil(yy, mm, 1) + (d - 1);
    let mut s = days - EPOCH_1899_12_30;
    // Before 1 March 1900 Excel is one day behind (it counts 29 Feb 1900).
    if s < 61 {
        s -= 1;
    }
    if !(0..=2_958_465).contains(&s) {
        return None;
    }
    Some(s as f64)
}

/// (year, month, day) of a serial.
pub fn ymd(serial: f64) -> Option<(i64, i64, i64)> {
    if !(0.0..2_958_466.0).contains(&serial) {
        return None;
    }
    let s = serial.floor() as i64;
    if s == 60 {
        return Some((1900, 2, 29));
    }
    if s == 0 {
        return Some((1900, 1, 0));
    }
    let days = if s < 60 { s + 1 } else { s } + EPOCH_1899_12_30;
    Some(civil_from_days(days))
}

/// 1 = Sunday ... 7 = Saturday.
pub fn weekday(serial: f64) -> i64 {
    // Serial 1 (1900-01-01) was a Sunday in Excel's counting.
    let s = serial.floor() as i64;
    ((s - 1).rem_euclid(7)) + 1
}

pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
    }
}

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const THAI_MONTHS: [&str; 12] = ["มกราคม", "กุมภาพันธ์", "มีนาคม", "เมษายน", "พฤษภาคม", "มิถุนายน", "กรกฎาคม", "สิงหาคม", "กันยายน", "ตุลาคม", "พฤศจิกายน", "ธันวาคม"];
pub const THAI_MONTHS_SHORT: [&str; 12] = ["ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค."];

/// A date or time written as text: 2024-01-31, 31/1/2024 (day first, as in Thailand),
/// 31/1/2567 (Buddhist year), 31 มกราคม 2567, 31 Jan 2024, 13:45, 1:30 PM.
pub fn parse_date_text(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    // Date and time together.
    if let Some((d, tm)) = t.rsplit_once(' ') {
        if tm.contains(':') || tm.eq_ignore_ascii_case("AM") || tm.eq_ignore_ascii_case("PM") {
            let (d2, tm2) = if tm.eq_ignore_ascii_case("AM") || tm.eq_ignore_ascii_case("PM") {
                match d.rsplit_once(' ') {
                    Some((dd, hh)) if hh.contains(':') => (dd, format!("{hh} {tm}")),
                    _ => ("", format!("{d} {tm}")),
                }
            } else {
                (d, tm.to_string())
            };
            let time = parse_time(&tm2)?;
            if d2.is_empty() {
                return Some(time);
            }
            return Some(parse_date_only(d2)? + time);
        }
    }
    if t.contains(':') {
        return parse_time(t);
    }
    parse_date_only(t)
}

fn year_fix(y: i64, had_four: bool) -> i64 {
    if !had_four {
        return if y < 30 { 2000 + y } else { 1900 + y };
    }
    // A Buddhist-era year (พ.ศ.) as written in Thailand.
    if y >= 2400 {
        y - 543
    } else {
        y
    }
}

fn month_from_name(w: &str) -> Option<i64> {
    let lw = w.trim_end_matches('.').to_lowercase();
    for (i, m) in MONTHS.iter().enumerate() {
        let ml = m.to_lowercase();
        if lw.len() >= 3 && ml.starts_with(&lw) {
            return Some(i as i64 + 1);
        }
    }
    for (i, m) in THAI_MONTHS.iter().enumerate() {
        if w == *m {
            return Some(i as i64 + 1);
        }
    }
    for (i, m) in THAI_MONTHS_SHORT.iter().enumerate() {
        if w == *m || w == m.trim_end_matches('.') {
            return Some(i as i64 + 1);
        }
    }
    None
}

fn parse_date_only(t: &str) -> Option<f64> {
    let parts: Vec<&str> = t.split(['/', '-', ' ', ',']).filter(|p| !p.is_empty()).collect();
    if parts.len() == 3 {
        let nums: Vec<Option<i64>> = parts.iter().map(|p| p.parse::<i64>().ok()).collect();
        match (nums[0], nums[1], nums[2]) {
            (Some(a), Some(b), Some(c)) => {
                if parts[0].len() == 4 {
                    // 2024-01-31
                    let y = year_fix(a, true);
                    return valid(y, b, c);
                }
                // 31/1/2024: day first (Thai and British order).
                let y = year_fix(c, parts[2].len() >= 3);
                if a > 12 || b <= 12 {
                    return valid(y, b, a);
                }
                return None;
            }
            (Some(d), None, Some(y)) => {
                let m = month_from_name(parts[1])?;
                return valid(year_fix(y, parts[2].len() >= 3), m, d);
            }
            (None, Some(d), Some(y)) => {
                let m = month_from_name(parts[0])?;
                return valid(year_fix(y, parts[2].len() >= 3), m, d);
            }
            _ => {}
        }
    }
    None
}

fn valid(y: i64, m: i64, d: i64) -> Option<f64> {
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    serial(y, m, d)
}

fn parse_time(t: &str) -> Option<f64> {
    let up = t.trim().to_uppercase();
    let (body, pm, am) = if let Some(b) = up.strip_suffix("PM") {
        (b.trim().to_string(), true, false)
    } else if let Some(b) = up.strip_suffix("AM") {
        (b.trim().to_string(), false, true)
    } else {
        (up.clone(), false, false)
    };
    let p: Vec<&str> = body.split(':').collect();
    if p.is_empty() || p.len() > 3 {
        return None;
    }
    let mut h: f64 = p[0].trim().parse().ok()?;
    let m: f64 = p.get(1).map(|x| x.trim().parse()).transpose().ok()?.unwrap_or(0.0);
    let s: f64 = p.get(2).map(|x| x.trim().parse()).transpose().ok()?.unwrap_or(0.0);
    if (pm || am) && !(1.0..=12.0).contains(&h) {
        return None;
    }
    if pm && h < 12.0 {
        h += 12.0;
    }
    if am && h == 12.0 {
        h = 0.0;
    }
    if m >= 60.0 || s >= 60.0 || h < 0.0 {
        return None;
    }
    Some((h * 3600.0 + m * 60.0 + s) / 86_400.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serials_match_excel() {
        assert_eq!(serial(1900, 1, 1), Some(1.0));
        assert_eq!(serial(1900, 2, 28), Some(59.0));
        assert_eq!(serial(1900, 2, 29), Some(60.0));
        assert_eq!(serial(1900, 3, 1), Some(61.0));
        assert_eq!(serial(2024, 1, 31), Some(45322.0));
        assert_eq!(serial(2024, 2, 29), Some(45351.0));
        assert_eq!(serial(2024, 13, 1), Some(45658.0)); // 2025-01-01
        assert_eq!(serial(2024, 3, 0), Some(45351.0)); // day 0 = last day of Feb
        assert_eq!(serial(124, 1, 1), serial(2024, 1, 1));
        assert_eq!(ymd(45322.0), Some((2024, 1, 31)));
        assert_eq!(ymd(61.0), Some((1900, 3, 1)));
        assert_eq!(ymd(59.0), Some((1900, 2, 28)));
        assert_eq!(ymd(1.0), Some((1900, 1, 1)));
        assert_eq!(weekday(45322.0), 4); // Wednesday
        assert_eq!(weekday(1.0), 1);
    }

    #[test]
    fn dates_typed_as_text() {
        assert_eq!(parse_date_text("2024-01-31"), Some(45322.0));
        assert_eq!(parse_date_text("31/1/2024"), Some(45322.0));
        assert_eq!(parse_date_text("31/1/2567"), Some(45322.0));
        assert_eq!(parse_date_text("31 มกราคม 2567"), Some(45322.0));
        assert_eq!(parse_date_text("31 Jan 2024"), Some(45322.0));
        assert_eq!(parse_date_text("12:00"), Some(0.5));
        assert_eq!(parse_date_text("1:30 PM"), Some(13.5 / 24.0));
        assert_eq!(parse_date_text("31/31/2024"), None);
    }
}
