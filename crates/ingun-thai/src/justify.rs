use crate::dictionary::ThaiDictionary;
use crate::segmenter::{is_thai_combining_mark, segment_tokens, Token};
use serde::{Deserialize, Serialize};

/// Zero-Width Space (ZWSP) used by Word/HTML/PDF renderers for natural Thai line breaks.
pub const ZWSP: char = '\u{200B}';

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JustifiedLine {
    pub words: Vec<String>,
    /// Extra horizontal gap (in pixels/points) to add between word tokens for Thai distributed alignment.
    pub gap_per_break: f32,
    pub total_width: f32,
    pub is_last_line: bool,
    pub rendered: String,
    /// Number of visible character clusters on the line (tone marks and vowels above or
    /// below a consonant belong to that consonant's cluster).
    #[serde(default)]
    pub cluster_count: usize,
    /// Extra space to add after every cluster except the last one, the way Microsoft Word
    /// lays out `thaiDistribute` (จัดกระจายแบบไทย): the slack is spread over all characters,
    /// not only over the few spaces in a Thai line. Zero on the last line of a paragraph.
    #[serde(default)]
    pub gap_per_cluster: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThaiJustifyResult {
    pub original: String,
    pub with_zwsp: String,
    pub tokens: Vec<Token>,
    pub lines: Vec<JustifiedLine>,
    pub word_count: usize,
    pub dictionary_hit_count: usize,
    pub dictionary_source: String,
}

/// Inserts ZWSP (`\u{200B}`) at ORST-aligned Thai word boundaries so browsers,
/// Tauri WebView, and document renderers wrap Thai text cleanly without breaking words.
pub fn insert_thai_word_breaks(text: &str, dict: &ThaiDictionary) -> String {
    let tokens = segment_tokens(text, dict);
    let mut out = String::with_capacity(text.len() + tokens.len() * 3);
    for (idx, tok) in tokens.iter().enumerate() {
        out.push_str(&tok.text);
        if idx + 1 < tokens.len() {
            let next = &tokens[idx + 1];
            if !tok.is_whitespace && !next.is_whitespace && (tok.is_thai || next.is_thai) {
                out.push(ZWSP);
            }
        }
    }
    out
}

/// Counts visible character clusters: combining vowels and tone marks do not start a new
/// cluster, and ZWSP is not visible.
pub fn count_clusters(text: &str) -> usize {
    text.chars()
        .filter(|&c| c != ZWSP && !is_thai_combining_mark(c))
        .count()
}

/// Estimates visual Thai glyph width (combining marks take zero advance width).
pub fn estimate_visual_width(text: &str, char_width: f32) -> f32 {
    let mut units = 0.0_f32;
    for ch in text.chars() {
        if matches!(
            ch,
            '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}' | '\u{200B}'
        ) {
            continue;
        }
        units += if ch.is_whitespace() {
            0.45
        } else if ch.is_ascii() {
            0.62
        } else {
            1.0
        };
    }
    units * char_width
}

/// Performs Thai Distributed Justification (`จัดคำกระจายแบบไทย`) across target line width.
/// Unlike Western justification (which only widens spaces), Thai justification distributes
/// slack cleanly across segmented word boundaries while keeping tone marks/vowels attached.
pub fn thai_distributed_justify(
    text: &str,
    target_width: f32,
    char_width: f32,
    dict: &ThaiDictionary,
) -> ThaiJustifyResult {
    let tokens = segment_tokens(text, dict);
    let mut word_count = 0;
    let mut dictionary_hit_count = 0;
    for t in &tokens {
        if !t.is_whitespace {
            word_count += 1;
            if t.in_dictionary {
                dictionary_hit_count += 1;
            }
        }
    }

    let mut lines = Vec::new();
    for para in text.split('\n') {
        let para_tokens = segment_tokens(para, dict);
        let words: Vec<String> = para_tokens
            .into_iter()
            .filter(|t| !t.is_whitespace || t.text.contains(' '))
            .map(|t| t.text)
            .collect();

        if words.is_empty() {
            lines.push(JustifiedLine {
                words: vec![],
                gap_per_break: 0.0,
                total_width: 0.0,
                is_last_line: true,
                rendered: String::new(),
                cluster_count: 0,
                gap_per_cluster: 0.0,
            });
            continue;
        }

        let mut current: Vec<String> = Vec::new();
        let mut current_w = 0.0_f32;
        let mut para_lines: Vec<(Vec<String>, f32)> = Vec::new();

        for w in words {
            if w.trim().is_empty() && current.is_empty() {
                continue;
            }
            let ww = estimate_visual_width(&w, char_width);
            if !current.is_empty() && current_w + ww > target_width {
                // Trim trailing whitespace on wrapped line.
                while current.last().map(|s| s.trim().is_empty()).unwrap_or(false) {
                    if let Some(removed) = current.pop() {
                        current_w -= estimate_visual_width(&removed, char_width);
                    }
                }
                para_lines.push((current, current_w));
                current = Vec::new();
                current_w = 0.0;
                if w.trim().is_empty() {
                    continue;
                }
            }
            current_w += ww;
            current.push(w);
        }

        if !current.is_empty() {
            para_lines.push((current, current_w));
        }

        let last_idx = para_lines.len().saturating_sub(1);
        for (idx, (line_words, line_w)) in para_lines.into_iter().enumerate() {
            let is_last = idx == last_idx;
            let break_count = line_words.len().saturating_sub(1);
            let slack = (target_width - line_w).max(0.0);
            let gap_per_break = if !is_last && break_count > 0 {
                // Cap distributed gap so very sparse lines remain readable.
                (slack / break_count as f32).min(char_width * 1.4)
            } else {
                0.0
            };
            let rendered = line_words.join(&ZWSP.to_string());
            let cluster_count: usize = line_words.iter().map(|w| count_clusters(w)).sum();
            let gap_per_cluster = if !is_last && cluster_count > 1 {
                slack / (cluster_count - 1) as f32
            } else {
                0.0
            };
            lines.push(JustifiedLine {
                words: line_words,
                gap_per_break,
                total_width: line_w,
                is_last_line: is_last,
                rendered,
                cluster_count,
                gap_per_cluster,
            });
        }
    }

    ThaiJustifyResult {
        original: text.to_string(),
        with_zwsp: insert_thai_word_breaks(text, dict),
        tokens,
        lines,
        word_count,
        dictionary_hit_count,
        dictionary_source: dict.source_url().to_string(),
    }
}
