pub mod dictionary;
pub mod justify;
pub mod segmenter;

pub use dictionary::{ThaiDictionary, ORST_REFERENCE_URL};
pub use justify::{
    count_clusters, estimate_visual_width, insert_thai_word_breaks, thai_distributed_justify,
    JustifiedLine, ThaiJustifyResult, ZWSP,
};
pub use segmenter::{
    is_thai_char, is_thai_combining_mark, segment_tokens, segment_words, thai_break_offsets, Token,
};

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

    /// Sentences written for these tests in the style of Thai official memos.
    const OFFICIAL_SAMPLES: [&str; 4] = [
        "ด้วยสำนักงานได้รับแจ้งจากกรมบัญชีกลางว่าการเบิกจ่ายเงินค่าตอบแทนเจ้าหน้าที่ประจำปีงบประมาณจะต้องดำเนินการให้แล้วเสร็จภายในวันที่สามสิบเอ็ดธันวาคม",
        "จึงเรียนมาเพื่อโปรดทราบและพิจารณาอนุมัติให้เบิกจ่ายเงินตามบัญชีรายชื่อที่แนบมาพร้อมนี้",
        "ผู้ร้องขอให้ศาลมีคำสั่งเรียกพยานบุคคลมาเบิกความเพิ่มเติมในวันนัดสืบพยานครั้งต่อไป",
        "เจ้าพนักงานบังคับคดีได้ส่งหมายเรียกและสำเนาคำฟ้องให้แก่จำเลยโดยวิธีปิดหมายเมื่อวันที่ ๑๔ ธันวาคม ๒๕๖๙",
    ];

    #[test]
    fn real_sentences_get_word_sized_tokens() {
        let dict = ThaiDictionary::new_orst_embedded();
        for s in OFFICIAL_SAMPLES {
            let tokens = segment_tokens(s, &dict);
            assert_eq!(tokens.iter().map(|t| t.text.as_str()).collect::<String>(), s);
            let longest = tokens.iter().map(|t| t.text.chars().count()).max().unwrap();
            // The old 711-word segmenter glued unknown words into runs of 20-30 characters,
            // which left the line breaker nowhere to break.
            assert!(longest <= 14, "token too long ({} chars) in {:?}", longest, tokens);
            for t in &tokens {
                let first = t.text.chars().next().unwrap();
                assert!(!is_thai_combining_mark(first), "token starts with a mark: {:?}", t.text);
            }
        }
    }

    #[test]
    fn common_words_are_separate_tokens() {
        let dict = ThaiDictionary::new_orst_embedded();
        let words = segment_words(OFFICIAL_SAMPLES[1], &dict);
        for w in ["จึง", "เรียน", "เพื่อ", "ทราบ", "อนุมัติ", "เบิก", "จ่าย", "แนบ"] {
            assert!(words.iter().any(|x| x == w), "{} missing from {:?}", w, words);
        }
    }

    #[test]
    fn custom_word_list_keeps_terms_whole() {
        let dict = ThaiDictionary::new_orst_embedded();
        let words = segment_words("ตามพจนานุกรมฉบับราชบัณฑิตยสถาน", &dict);
        assert!(words.contains(&"ราชบัณฑิตยสถาน".to_string()), "{:?}", words);

        let mut dict = ThaiDictionary::empty();
        dict.add_word("อิงอุ่นซอฟต์เทค");
        let words = segment_words("บริษัทอิงอุ่นซอฟต์เทคจำกัด", &dict);
        assert!(words.contains(&"อิงอุ่นซอฟต์เทค".to_string()), "{:?}", words);
    }

    #[test]
    fn thai_digits_stay_together() {
        let dict = ThaiDictionary::new_orst_embedded();
        let words = segment_words("เลขที่ ๓๓๔๖/๒๕๖๙", &dict);
        assert!(words.iter().any(|w| w == "๓๓๔๖"), "{:?}", words);
        assert!(words.iter().any(|w| w == "๒๕๖๙"), "{:?}", words);
    }

    #[test]
    fn break_offsets_fall_on_char_boundaries() {
        let dict = ThaiDictionary::new_orst_embedded();
        let s = OFFICIAL_SAMPLES[0];
        let offs = thai_break_offsets(s, &dict);
        assert!(offs.len() > 10);
        for o in offs {
            assert!(s.is_char_boundary(o));
            let next = s[o..].chars().next().unwrap();
            assert!(!is_thai_combining_mark(next));
        }
    }

    #[test]
    fn distributed_justify_spreads_slack_over_characters() {
        let dict = ThaiDictionary::new_orst_embedded();
        let res = thai_distributed_justify(OFFICIAL_SAMPLES[0], 300.0, 12.0, &dict);
        assert!(res.lines.len() >= 3);
        for line in &res.lines[..res.lines.len() - 1] {
            assert!(line.cluster_count > 5);
            assert!(line.gap_per_cluster >= 0.0);
            let filled = line.total_width + line.gap_per_cluster * (line.cluster_count - 1) as f32;
            assert!((filled - 300.0).abs() < 0.5 || line.total_width > 300.0, "{:?}", line);
        }
        assert_eq!(res.lines.last().unwrap().gap_per_cluster, 0.0);
    }
}
