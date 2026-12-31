pub mod dictionary;
pub mod justify;
pub mod segmenter;

pub use dictionary::{ThaiDictionary, ORST_REFERENCE_URL};
pub use justify::{
    estimate_visual_width, insert_thai_word_breaks, thai_distributed_justify, JustifiedLine,
    ThaiJustifyResult, ZWSP,
};
pub use segmenter::{is_thai_char, segment_tokens, segment_words, Token};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_orst_dictionary() {
        let dict = ThaiDictionary::new_orst_embedded();
        assert!(dict.len() > 250);
        assert!(dict.contains("พจนานุกรม"));
        assert!(dict.contains("ราชบัณฑิตยสถาน"));
        assert!(dict.contains("เอกสาร"));
        assert_eq!(dict.source_url(), ORST_REFERENCE_URL);
    }

    #[test]
    fn segments_thai_office_sentence() {
        let dict = ThaiDictionary::new_orst_embedded();
        let words = segment_words("ช่วยสร้างโปรแกรมจัดการเอกสารสำนักงานภาษาไทย", &dict);
        assert!(words.contains(&"โปรแกรม".to_string()));
        assert!(words.contains(&"จัดการ".to_string()));
        assert!(words.contains(&"เอกสาร".to_string()));
        assert!(words.contains(&"สำนักงาน".to_string()));
        assert!(words.contains(&"ภาษาไทย".to_string()));
    }

    #[test]
    fn preserves_tone_marks_and_vowels() {
        let dict = ThaiDictionary::new_orst_embedded();
        let input = "ผู้ใช้งานสามารถจัดคำกระจายแบบไทยได้อย่างถูกต้องแม่นยำ";
        let words = segment_words(input, &dict);
        let rejoined: String = words.concat();
        assert_eq!(rejoined, input);
        for w in words {
            if let Some(first) = w.chars().next() {
                assert!(
                    !matches!(first, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}'),
                    "Broken cluster at start of token: {}",
                    w
                );
            }
        }
    }

    #[test]
    fn thai_distributed_justify_splits_lines_and_computes_gaps() {
        let dict = ThaiDictionary::new_orst_embedded();
        let text = "โปรแกรมจัดการเอกสารสำนักงานรองรับการตัดคำภาษาไทยตามแบบพจนานุกรมราชบัณฑิตยสถานและรองรับการจัดคำกระจายแบบไทย";
        let res = thai_distributed_justify(text, 220.0, 12.0, &dict);
        assert!(res.lines.len() >= 2);
        assert!(res.lines[0].gap_per_break >= 0.0);
        assert!(!res.lines[0].is_last_line);
        assert!(res.lines.last().unwrap().is_last_line);
        assert!(res.with_zwsp.contains(ZWSP));
        assert!(res.dictionary_hit_count > 5);
    }

    #[test]
    fn mixed_thai_and_english_segmentation() {
        let dict = ThaiDictionary::new_orst_embedded();
        let words = segment_words("IngUn Kean รองรับไฟล์ .docx และ PDF", &dict);
        assert!(words.contains(&"IngUn".to_string()));
        assert!(words.contains(&"Kean".to_string()));
        assert!(words.contains(&"PDF".to_string()));
        assert!(words.contains(&"รองรับ".to_string()));
    }
}
