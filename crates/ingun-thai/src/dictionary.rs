use std::collections::HashMap;

pub const ORST_REFERENCE_URL: &str = "https://dictionary.orst.go.th/";
const EMBEDDED_WORDS: &str = include_str!("../data/thai_words.txt");

#[derive(Default)]
struct TrieNode {
    children: HashMap<char, TrieNode>,
    is_word: bool,
}

/// Fast Trie-backed Thai dictionary aligned with the Royal Institute Dictionary (ORST).
pub struct ThaiDictionary {
    root: TrieNode,
    word_count: usize,
    source: String,
}

impl Default for ThaiDictionary {
    fn default() -> Self {
        Self::new_orst_embedded()
    }
}

impl ThaiDictionary {
    pub fn empty() -> Self {
        Self {
            root: TrieNode::default(),
            word_count: 0,
            source: ORST_REFERENCE_URL.to_string(),
        }
    }

    pub fn new_orst_embedded() -> Self {
        let mut dict = Self::empty();
        dict.load_word_list(EMBEDDED_WORDS);
        dict
    }

    pub fn source_url(&self) -> &str {
        &self.source
    }

    pub fn len(&self) -> usize {
        self.word_count
    }

    pub fn is_empty(&self) -> bool {
        self.word_count == 0
    }

    pub fn add_word(&mut self, word: &str) {
        let trimmed = word.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return;
        }
        let mut node = &mut self.root;
        for ch in trimmed.chars() {
            node = node.children.entry(ch).or_default();
        }
        if !node.is_word {
            node.is_word = true;
            self.word_count += 1;
        }
    }

    pub fn load_word_list(&mut self, content: &str) {
        for line in content.lines() {
            self.add_word(line);
        }
    }

    pub fn contains(&self, word: &str) -> bool {
        let mut node = &self.root;
        for ch in word.chars() {
            match node.children.get(&ch) {
                Some(next) => node = next,
                None => return false,
            }
        }
        node.is_word
    }

    /// Returns character lengths of all dictionary words starting at `chars[start..]`.
    pub fn match_lengths(&self, chars: &[char], start: usize) -> Vec<usize> {
        let mut lengths = Vec::new();
        let mut node = &self.root;
        let mut offset = 0;
        while start + offset < chars.len() {
            let ch = chars[start + offset];
            match node.children.get(&ch) {
                Some(next) => {
                    offset += 1;
                    if next.is_word {
                        lengths.push(offset);
                    }
                    node = next;
                }
                None => break,
            }
        }
        lengths
    }
}
