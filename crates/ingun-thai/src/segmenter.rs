use crate::dictionary::ThaiDictionary;
use icu_segmenter::options::WordBreakInvariantOptions;
use icu_segmenter::WordSegmenter;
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

/// Thai marks that must never start a token: they belong to the consonant before them.
#[inline]
pub fn is_thai_combining_mark(ch: char) -> bool {
    matches!(
        ch,
        '\u{0E31}' // ั
        | '\u{0E34}'..='\u{0E3A}' // ิ ี ึ ื ุ ู ฺ
        | '\u{0E47}'..='\u{0E4E}' // ็ ่ ้ ๊ ๋ ์ ํ ๎
    )
}

/// Segments text into word tokens.
///
/// Word boundaries come from the Unicode ICU4X word segmenter, which carries the same
/// large Thai dictionary that ICU uses in web browsers and operating systems. The old
/// code relied only on the 711-word list in `data/thai_words.txt`, so most real
/// sentences fell through to "unknown" and were glued into one long token with no
/// break opportunity inside it (up to 30 characters in real memos). ICU boundaries
/// never split a vowel or tone mark away from its consonant (UAX #29 keeps grapheme
/// clusters whole).
///
/// The custom word list still matters: when several ICU pieces in a row form a word
/// from `dict` (for example "ราชบัณฑิตยสถาน" or a name the user added), they are kept as
/// one token, so a user can fix how a term breaks by adding it to the word list.
pub fn segment_tokens(text: &str, dict: &ThaiDictionary) -> Vec<Token> {
    if text.is_empty() {
        return Vec::new();
    }
    let segmenter = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    let chars: Vec<(usize, char)> = text.char_indices().collect();

    let mut out: Vec<Token> = Vec::new();
    let mut pos = 0usize; // byte offset where the next ICU pass starts
    'outer: while pos < text.len() {
        // Raw ICU pieces for the rest of the text, as absolute byte ranges.
        let rest = &text[pos..];
        let mut pieces: Vec<(usize, usize, bool)> = Vec::new();
        let mut iter = segmenter.segment_str(rest);
        let mut prev = iter.next().unwrap_or(0);
        while let Some(next) = iter.next() {
            pieces.push((pos + prev, pos + next, iter.is_word_like()));
            prev = next;
        }

        let mut k = 0;
        while k < pieces.len() {
            let (b, e, word_like) = pieces[k];
            // A word from the custom list may start at any ICU boundary. If it ends exactly
            // on a later ICU boundary we glue those pieces; if it ends inside a piece we cut
            // there and run ICU again on what follows.
            if let Some(len) = custom_match_bytes(text, &chars, b, dict) {
                let end = b + len;
                if end > e || pieces[k..].iter().any(|p| p.1 == end) && end != e {
                    out.push(thai_token(&text[b..end], true));
                    if let Some(off) = pieces[k..].iter().position(|p| p.1 == end) {
                        k += off + 1;
                        continue;
                    }
                    pos = end;
                    continue 'outer;
                }
            }
            push_piece(&mut out, &text[b..e], word_like, dict);
            k += 1;
        }
        break;
    }
    out
}

fn thai_token(text: &str, in_dictionary: bool) -> Token {
    Token { text: text.to_string(), is_thai: true, is_whitespace: false, in_dictionary }
}

fn push_piece(out: &mut Vec<Token>, piece: &str, word_like: bool, dict: &ThaiDictionary) {
    let is_ws = piece.chars().all(char::is_whitespace);
    let is_thai = !is_ws && piece.chars().next().map(is_thai_char).unwrap_or(false);
    if is_thai_digit_word(piece) {
        if let Some(last) = out.last_mut() {
            if is_thai_digit_word(&last.text) {
                last.text.push_str(piece);
                return;
            }
        }
    }
    out.push(Token {
        text: piece.to_string(),
        is_thai,
        is_whitespace: is_ws,
        in_dictionary: is_thai && (word_like || dict.contains(piece)),
    });
}

/// Longest word from the custom list starting at byte offset `b`, as a byte length.
/// Only multi-cluster matches that end where a word may end (not before a vowel or tone
/// mark that belongs to the previous consonant) are accepted.
fn custom_match_bytes(text: &str, chars: &[(usize, char)], b: usize, dict: &ThaiDictionary) -> Option<usize> {
    if dict.is_empty() {
        return None;
    }
    let ci = chars.binary_search_by_key(&b, |c| c.0).ok()?;
    if !is_thai_char(chars[ci].1) {
        return None;
    }
    let plain: Vec<char> = chars[ci..chars.len().min(ci + 64)].iter().map(|c| c.1).collect();
    let mut best = None;
    for len in dict.match_lengths(&plain, 0) {
        if len < 2 {
            continue;
        }
        if let Some(&next) = plain.get(len) {
            if is_thai_combining_mark(next) || matches!(next, 'ะ' | 'า' | 'ำ' | 'ๅ') {
                continue;
            }
        }
        let end_byte = chars.get(ci + len).map(|c| c.0).unwrap_or(text.len());
        best = Some(end_byte - b);
    }
    best
}

/// Convenience helper returning segmented word strings.
pub fn segment_words(text: &str, dict: &ThaiDictionary) -> Vec<String> {
    segment_tokens(text, dict).into_iter().map(|t| t.text).collect()
}

/// Byte offsets inside `text` where a line may break between two words.
/// For renderers (PDF, measuring) that need break opportunities without inserting ZWSP.
pub fn thai_break_offsets(text: &str, dict: &ThaiDictionary) -> Vec<usize> {
    let tokens = segment_tokens(text, dict);
    let mut offsets = Vec::with_capacity(tokens.len());
    let mut pos = 0;
    for (idx, t) in tokens.iter().enumerate() {
        pos += t.text.len();
        if idx + 1 < tokens.len() {
            offsets.push(pos);
        }
    }
    offsets
}

fn is_thai_digit_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ('\u{0E50}'..='\u{0E59}').contains(&c))
}
