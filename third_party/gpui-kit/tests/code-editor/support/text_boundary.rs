#[cfg(test)]
pub(crate) mod tests {
    use super::word_range_at;

    /// The text, where a double-click lands (at the start of the first match, or
    /// at the end of the text for `None`), and the word it selects.
    pub(crate) const RTL_WORD_CASES: &[(&str, Option<&str>, Option<&str>)] = &[
        ("مرحبا بالعالم", Some("حبا"), Some("مرحبا")),
        ("مرحبا بالعالم", Some("بالعالم"), Some("بالعالم")),
        ("قَالَ مُحَمَّدٌ", Some("حَمَّدٌ"), Some("مُحَمَّدٌ")),
        ("قَالَ مُحَمَّدٌ", Some("\u{064F}"), Some("مُحَمَّدٌ")),
        ("שלום עולם", Some("לום"), Some("שלום")),
        ("שָׁלוֹם עוֹלָם", Some("וֹלָם"), Some("עוֹלָם")),
        ("مرحبا، كيف حالك؟", Some("حبا"), Some("مرحبا")),
        ("مرحبا، كيف حالك؟", Some("،"), Some("،")),
        ("مرحبا، كيف حالك؟", Some("حالك"), Some("حالك")),
        ("العام ٢٠٢٦", Some("٢٠"), Some("٢٠٢٦")),
        ("Hello مرحبا world", Some("مرحبا"), Some("مرحبا")),
        ("Hello مرحبا world", Some("world"), Some("world")),
        ("Hello שלום, world", Some("שלום"), Some("שלום")),
        ("تجربة اللغة العربية 2026", None, Some("2026")),
        ("مرحبا GPUI", None, Some("GPUI")),
        ("שלום עולם", None, Some("עולם")),
        ("hello ", None, Some(" ")),
        ("", None, None),
        ("مرحبا\n", None, None),
        ("مرحبا\r\n", None, None),
    ];

    #[test]
    fn test_word_range_at_rtl() {
        for &(text, clicked, expected) in RTL_WORD_CASES {
            let offset = clicked.map_or(text.len(), |clicked| text.find(clicked).unwrap());
            let actual = word_range_at(text, offset).map(|range| &text[range]);
            assert_eq!(actual, expected, "{text:?} at {offset}");
        }
    }

    #[test]
    fn test_word_range_at_hangul() {
        // Syllables, compatibility jamo, and conjoining jamo as in NFD text.
        let nfd = "\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}";
        let text = format!("GPUI 안녕하세요, ㅋㅋㅋ {nfd}");
        for (clicked, expected) in [("녕하", "안녕하세요"), ("ㅋ", "ㅋㅋㅋ"), ("\u{1161}", nfd)]
        {
            let offset = text.find(clicked).unwrap();
            let actual = word_range_at(&text, offset).map(|range| &text[range]);
            assert_eq!(actual, Some(expected), "offset {offset}");
        }
    }

    #[test]
    fn test_word_range_at_greek() {
        for (text, clicked, expected) in [
            ("Ελληνικά είναι ωραία", "λλην", "Ελληνικά"),
            ("Ελληνικά είναι ωραία", "ραί", "ωραία"),
            // Polytonic Greek in the Greek Extended block.
            ("Ἑλληνικὴ γλῶσσα", "λλην", "Ἑλληνικὴ"),
            // The Greek question mark is punctuation, not part of the word.
            ("κάνεις\u{037E} ναι", "άνε", "κάνεις"),
        ] {
            let offset = text.find(clicked).unwrap();
            let actual = word_range_at(text, offset).map(|range| &text[range]);
            assert_eq!(actual, Some(expected), "{text:?} at {offset}");
        }
    }

    #[test]
    fn test_word_range_at_devanagari() {
        for (text, clicked, expected) in [
            // Matras are combining marks or spacing marks of the word.
            ("नमस्ते दुनिया", "मस्त", "नमस्ते"),
            ("नमस्ते दुनिया", "निया", "दुनिया"),
            // The danda is punctuation, not part of the word.
            ("नमस्ते। दुनिया", "स्ते", "नमस्ते"),
        ] {
            let offset = text.find(clicked).unwrap();
            let actual = word_range_at(text, offset).map(|range| &text[range]);
            assert_eq!(actual, Some(expected), "{text:?} at {offset}");
        }
    }
}
