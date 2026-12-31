use crate::dictionary::ThaiDictionary;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub text: String,
    pub is_thai: bool,
    pub is_whitespace: bool,
    pub in_dictionary: bool,
}

#[inline]
pub fn is_thai_char(ch: char) -> bool {
    ('\u{0E00}'..='\u{0E7F}').contains(&ch)
}

#[inline]
fn is_thai_leading_vowel(ch: char) -> bool {
    matches!(ch, 'เ' | 'แ' | 'โ' | 'ใ' | 'ไ')
}

#[inline]
fn is_thai_combining_mark(ch: char) -> bool {
    matches!(
        ch,
        '\u{0E31}' // ั
        | '\u{0E34}'..='\u{0E3A}' // ิ ี ึ ื ุ ู ฺ
        | '\u{0E47}'..='\u{0E4E}' // ็ ่ ้ ๊ ๋ ์ ํ ๎
    )
}

#[inline]
fn is_thai_follow_vowel(ch: char) -> bool {
    matches!(ch, 'ะ' | 'า' | 'ำ' | 'ๅ' | 'ๆ' | 'ฯ')
}

#[inline]
fn is_thai_consonant(ch: char) -> bool {
    ('\u{0E01}'..='\u{0E2E}').contains(&ch)
}

/// Checks whether a break boundary at `idx` cuts inside a Thai Character Cluster (TCC)
/// so we never split a vowel, tone mark, or thanthakhat away from its base consonant.
fn is_safe_thai_break(chars: &[char], idx: usize) -> bool {
    if idx == 0 || idx >= chars.len() {
        return true;
    }
    let prev = chars[idx - 1];
    let curr = chars[idx];
    if is_thai_combining_mark(curr) || is_thai_follow_vowel(curr) {
        return false;
    }
    if is_thai_leading_vowel(prev) {
        return false;
    }
    // Keep karan/thanthakhat consonant clusters together (e.g., ร์, ต์, พ์).
    if idx + 1 < chars.len() && chars[idx + 1] == '\u{0E4C}' {
        return false;
    }
    // Keep Mai Yamok / Paiyannoi attached if preceding char is Thai.
    if curr == 'ๆ' || curr == 'ฯ' {
        return false;
    }
    true
}

/// Segments Thai text using ORST-aligned dictionary + dynamic programming
/// (minimizing unknown runs and token count) while preserving non-Thai runs and TCC safety.
pub fn segment_tokens(text: &str, dict: &ThaiDictionary) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if n == 0 {
        return Vec::new();
    }

    let mut tokens = Vec::new();
    let mut i = 0;

    while i < n {
        let ch = chars[i];
        if ch.is_whitespace() {
            let start = i;
            while i < n && chars[i].is_whitespace() {
                i += 1;
            }
            tokens.push(Token {
                text: chars[start..i].iter().collect(),
                is_thai: false,
                is_whitespace: true,
                in_dictionary: false,
            });
            continue;
        }

        if is_thai_char(ch) {
            let start = i;
            while i < n && is_thai_char(chars[i]) {
                i += 1;
            }
            let thai_slice = &chars[start..i];
            tokens.extend(segment_thai_run(thai_slice, dict));
            continue;
        }

        // Latin / digits / symbols
        let start = i;
        if ch.is_ascii_alphanumeric() {
            while i < n && chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
        } else {
            while i < n && !chars[i].is_whitespace() && !is_thai_char(chars[i]) && !chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
        }
        tokens.push(Token {
            text: chars[start..i].iter().collect(),
            is_thai: false,
            is_whitespace: false,
            in_dictionary: false,
        });
    }

    tokens
}

/// Convenience helper returning segmented word strings.
pub fn segment_words(text: &str, dict: &ThaiDictionary) -> Vec<String> {
    segment_tokens(text, dict)
        .into_iter()
        .map(|t| t.text)
        .collect()
}

fn segment_thai_run(chars: &[char], dict: &ThaiDictionary) -> Vec<Token> {
    let n = chars.len();
    // DP cost: (unknown_chars, token_count, negative_dict_bonus)
    // Lower tuple is better.
    const INF: (usize, usize) = (usize::MAX / 4, usize::MAX / 4);
    let mut dp = vec![INF; n + 1];
    let mut prev: Vec<Option<(usize, bool)>> = vec![None; n + 1];
    dp[0] = (0, 0);

    for i in 0..n {
        if dp[i] == INF {
            continue;
        }
        let matches = dict.match_lengths(chars, i);
        let mut matched_any = false;
        for len in matches {
            let end = i + len;
            if !is_safe_thai_break(chars, end) {
                continue;
            }
            matched_any = true;
            let cand = (dp[i].0, dp[i].1 + 1);
            if cand <= dp[end] {
                dp[end] = cand;
                prev[end] = Some((i, true));
            }
        }

        // Advance one TCC cluster as an unknown fallback so we always reach n.
        let mut end = i + 1;
        while end < n && !is_safe_thai_break(chars, end) {
            end += 1;
        }
        // Also avoid consuming a standalone leading consonant if next is dictionary word unless needed.
        let step_len = end - i;
        let unknown_cost = if matched_any { step_len + 1 } else { step_len };
        let cand = (dp[i].0 + unknown_cost, dp[i].1 + 1);
        if cand < dp[end] {
            dp[end] = cand;
            prev[end] = Some((i, false));
        }

        // If unknown run starts with Thai digits, allow grouping digits together.
        if ('\u{0E50}'..='\u{0E59}').contains(&chars[i]) {
            let mut d = i + 1;
            while d < n && ('\u{0E50}'..='\u{0E59}').contains(&chars[d]) {
                d += 1;
            }
            let cand_d = (dp[i].0, dp[i].1 + 1);
            if cand_d < dp[d] {
                dp[d] = cand_d;
                prev[d] = Some((i, true));
            }
        }
    }

    // Reconstruct path backwards.
    let mut raw = Vec::new();
    let mut cur = n;
    while cur > 0 {
        if let Some((start, in_dict)) = prev[cur] {
            raw.push((start, cur, in_dict));
            cur = start;
        } else {
            raw.push((0, cur, false));
            break;
        }
    }
    raw.reverse();

    // Merge consecutive unknown single-cluster pieces so unknown names/loanwords stay intact.
    let mut merged: Vec<Token> = Vec::new();
    for (start, end, in_dict) in raw {
        let piece: String = chars[start..end].iter().collect();
        if !in_dict {
            if let Some(last) = merged.last_mut() {
                if last.is_thai && !last.in_dictionary && !is_thai_digit_word(&piece) && !is_thai_digit_word(&last.text) {
                    last.text.push_str(&piece);
                    continue;
                }
            }
        }
        // Keep Thai consonant cluster intact: single consonant alone rarely stands as a word when glued.
        merged.push(Token {
            text: piece,
            is_thai: true,
            is_whitespace: false,
            in_dictionary: in_dict,
        });
    }

    // Guard check: is_thai_consonant used for readability in future refinements.
    let _ = is_thai_consonant;
    merged
}

fn is_thai_digit_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ('\u{0E50}'..='\u{0E59}').contains(&c))
}
