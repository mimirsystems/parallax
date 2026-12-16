#[cfg(test)]
mod tests {
    use super::{
        Point, next_grapheme_boundary, next_word_end, previous_grapheme_boundary,
        previous_word_start,
    };
    use ropey::Rope;
    use sum_tree::Bias;

    use crate::input::{Position, RopeExt};

    #[test]
    fn test_slice_line() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope");
        assert_eq!(rope.slice_line(0).to_string(), "Hello");
        assert_eq!(rope.slice_line(1).to_string(), "World\r");
        assert_eq!(rope.slice_line(2).to_string(), "This is a test 中文");
        assert_eq!(rope.slice_line(3).to_string(), "Rope");

        // over bounds
        assert_eq!(rope.slice_line(6).to_string(), "");

        // only have \r end
        let rope = Rope::from("Hello\r");
        assert_eq!(rope.slice_line(0).to_string(), "Hello\r");
        assert_eq!(rope.slice_line(1).to_string(), "");
    }

    #[test]
    fn test_lines_len() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope");
        assert_eq!(rope.lines_len(), 4);
        let rope = Rope::from("");
        assert_eq!(rope.lines_len(), 1);
        let rope = Rope::from("Single line");
        assert_eq!(rope.lines_len(), 1);

        // only have \r end
        let rope = Rope::from("Hello\r");
        assert_eq!(rope.lines_len(), 1);
    }

    #[test]
    fn test_lines() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope\r");
        let lines: Vec<_> = rope.iter_lines().map(|r| r.to_string()).collect();
        assert_eq!(
            lines,
            vec!["Hello", "World\r", "This is a test 中文", "Rope\r"]
        );
    }

    #[test]
    fn test_eq() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope");
        assert!(rope.eq(&Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope")));
        assert!(!rope.eq(&Rope::from("Hello\nWorld")));

        let rope1 = rope.clone();
        assert!(rope.eq(&rope1));
    }

    #[test]
    fn test_iter_lines() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope");
        let lines: Vec<_> = rope
            .iter_lines()
            .skip(1)
            .take(2)
            .map(|r| r.to_string())
            .collect();
        assert_eq!(lines, vec!["World\r", "This is a test 中文"]);
    }

    #[test]
    fn test_line_start_end_offset() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope");
        assert_eq!(rope.line_start_offset(0), 0);
        assert_eq!(rope.line_end_offset(0), 5);

        assert_eq!(rope.line_start_offset(1), 6);
        assert_eq!(rope.line_end_offset(1), 12);

        assert_eq!(rope.line_start_offset(2), 13);
        assert_eq!(rope.line_end_offset(2), 34);

        assert_eq!(rope.line_start_offset(3), 35);
        assert_eq!(rope.line_end_offset(3), 39);

        assert_eq!(rope.line_start_offset(4), 39);
        assert_eq!(rope.line_end_offset(4), 39);
    }

    #[test]
    fn test_line_column() {
        let rope = Rope::from("a 中文🎉 test\nRope");
        assert_eq!(rope.position_to_offset(&Position::new(0, 3)), "a 中".len());
        assert_eq!(
            rope.position_to_offset(&Position::new(0, 5)),
            "a 中文🎉".len()
        );
        assert_eq!(
            rope.position_to_offset(&Position::new(1, 1)),
            "a 中文🎉 test\nR".len()
        );
        assert_eq!(
            rope.position_to_offset(&Position::new(0, u32::MAX)),
            "a 中文🎉 test".len()
        );

        assert_eq!(
            rope.offset_to_position("a 中文🎉 test\nR".len()),
            Position::new(1, 1)
        );
        assert_eq!(
            rope.offset_to_position("a 中文🎉".len()),
            Position::new(0, 5)
        );
    }

    #[test]
    fn test_offset_to_point() {
        let rope = Rope::from("a 中文🎉 test\nRope");
        assert_eq!(rope.offset_to_point(0), Point::new(0, 0));
        assert_eq!(rope.offset_to_point(1), Point::new(0, 1));
        assert_eq!(rope.offset_to_point("a 中".len()), Point::new(0, 5));
        assert_eq!(rope.offset_to_point("a 中文🎉".len()), Point::new(0, 12));
        assert_eq!(
            rope.offset_to_point("a 中文🎉 test\nR".len()),
            Point::new(1, 1)
        );
    }

    #[test]
    fn test_point_to_offset() {
        let rope = Rope::from("a 中文🎉 test\nRope");
        assert_eq!(rope.point_to_offset(Point::new(0, 0)), 0);
        assert_eq!(rope.point_to_offset(Point::new(0, 1)), 1);
        assert_eq!(rope.point_to_offset(Point::new(0, 5)), "a 中".len());
        assert_eq!(rope.point_to_offset(Point::new(0, 12)), "a 中文🎉".len());
        assert_eq!(
            rope.point_to_offset(Point::new(1, 1)),
            "a 中文🎉 test\nR".len()
        );
    }

    #[test]
    fn test_char_at() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文🎉\nRope");
        assert_eq!(rope.char_at(0), Some('H'));
        assert_eq!(rope.char_at(5), Some('\n'));
        assert_eq!(rope.char_at(13), Some('T'));
        assert_eq!(rope.char_at(28), Some('中'));
        assert_eq!(rope.char_at(34), Some('🎉'));
        assert_eq!(rope.char_at(38), Some('\n'));
        assert_eq!(rope.char_at(50), None);
    }

    #[test]
    fn test_word_at() {
        let rope = Rope::from("Hello\nWorld\r\nThis is a test 中文 世界\nRope");
        assert_eq!(rope.word_at(0), "Hello");
        assert_eq!(rope.word_range(0), Some(0..5));
        assert_eq!(rope.word_at(8), "World");
        assert_eq!(rope.word_range(8), Some(6..11));
        assert_eq!(rope.word_at(12), "");
        assert_eq!(rope.word_range(12), None);
        assert_eq!(rope.word_at(13), "This");
        assert_eq!(rope.word_range(13), Some(13..17));
        assert_eq!(rope.word_at(31), "中文");
        assert_eq!(rope.word_range(31), Some(28..34));
        assert_eq!(rope.word_at(38), "世界");
        assert_eq!(rope.word_range(38), Some(35..41));
        assert_eq!(rope.word_at(44), "Rope");
        assert_eq!(rope.word_range(44), Some(42..46));
        assert_eq!(rope.word_at(45), "Rope");
    }

    #[test]
    fn test_word_at_keeps_combining_marks() {
        // A decomposed accent is part of the word it modifies.
        let rope = Rope::from("cafe\u{301} time");
        assert_eq!(rope.word_range(4), Some(0..6));
        assert_eq!(rope.word_at(4), "cafe\u{301}");
        assert_eq!(rope.word_at(0), "cafe\u{301}");
        // Standing right after the word, before the space, still reads it.
        assert_eq!(rope.word_range(6), Some(0..6));

        // Hebrew niqqud and Arabic harakat are combining marks too.
        let rope = Rope::from("שָׁלוֹם world");
        assert_eq!(rope.word_at(2), "שָׁלוֹם");
        let rope = Rope::from("مَرْحَبًا!");
        assert_eq!(rope.word_at(1), "مَرْحَبًا");
    }

    #[test]
    fn test_offset_utf16_conversion() {
        let rope = Rope::from("hello 中文🎉 test\nRope");
        assert_eq!(rope.offset_to_offset_utf16("hello".len()), 5);
        assert_eq!(rope.offset_to_offset_utf16("hello 中".len()), 7);
        assert_eq!(rope.offset_to_offset_utf16("hello 中文".len()), 8);
        assert_eq!(rope.offset_to_offset_utf16("hello 中文🎉".len()), 10);
        assert_eq!(rope.offset_to_offset_utf16(100), 20);

        assert_eq!(rope.offset_utf16_to_offset(5), "hello".len());
        assert_eq!(rope.offset_utf16_to_offset(7), "hello 中".len());
        assert_eq!(rope.offset_utf16_to_offset(8), "hello 中文".len());
        assert_eq!(rope.offset_utf16_to_offset(10), "hello 中文🎉".len());
        assert_eq!(rope.offset_utf16_to_offset(100), rope.len());
    }

    #[test]
    fn test_replace() {
        let mut rope = Rope::from("Hello\nWorld\r\nThis is a test 中文\nRope");
        rope.replace(6..11, "Universe");
        assert_eq!(
            rope.to_string(),
            "Hello\nUniverse\r\nThis is a test 中文\nRope"
        );

        rope.replace(0..5, "Hi");
        assert_eq!(
            rope.to_string(),
            "Hi\nUniverse\r\nThis is a test 中文\nRope"
        );

        rope.replace(rope.len() - 4..rope.len(), "String");
        assert_eq!(
            rope.to_string(),
            "Hi\nUniverse\r\nThis is a test 中文\nString"
        );

        // Test for not on a char boundary
        let mut rope = Rope::from("中文");
        rope.replace(0..1, "New");
        // autocorrect-disable
        assert_eq!(rope.to_string(), "New文");
        let mut rope = Rope::from("中文");
        rope.replace(0..2, "New");
        assert_eq!(rope.to_string(), "New文");
        let mut rope = Rope::from("中文");
        rope.replace(0..3, "New");
        assert_eq!(rope.to_string(), "New文");
        // autocorrect-enable
        let mut rope = Rope::from("中文");
        rope.replace(1..4, "New");
        assert_eq!(rope.to_string(), "New");
    }

    #[test]
    fn test_clip_offset() {
        let rope = Rope::from("Hello 中文🎉 test\nRope");
        // Inside multi-byte character '中' (3 bytes)
        assert_eq!(rope.clip_offset(5, Bias::Left), 5);
        assert_eq!(rope.clip_offset(7, Bias::Left), 6);
        assert_eq!(rope.clip_offset(7, Bias::Right), 9);
        assert_eq!(rope.clip_offset(9, Bias::Left), 9);

        // Inside multi-byte character '🎉' (4 bytes)
        assert_eq!(rope.clip_offset(13, Bias::Left), 12);
        assert_eq!(rope.clip_offset(13, Bias::Right), 16);
        assert_eq!(rope.clip_offset(16, Bias::Left), 16);

        // At character boundary
        assert_eq!(rope.clip_offset(5, Bias::Left), 5);
        assert_eq!(rope.clip_offset(5, Bias::Right), 5);

        // Out of bounds
        assert_eq!(rope.clip_offset(26, Bias::Left), 26);
        assert_eq!(rope.clip_offset(100, Bias::Left), 26);
    }

    #[test]
    fn test_grapheme_boundaries_match_unicode_segmentation() {
        use unicode_segmentation::UnicodeSegmentation as _;

        let text = "x".repeat(1500) + "🇸🇪🇸🇪🇸🇪" + "👨‍👩‍👧".repeat(200).as_str() + "e\u{301}\r\nend";
        let rope = Rope::from(text.as_str());
        let mut boundaries: Vec<usize> = text.grapheme_indices(true).map(|(ix, _)| ix).collect();
        boundaries.push(text.len());

        for pair in boundaries.windows(2) {
            assert_eq!(next_grapheme_boundary(&rope, pair[0]), pair[1]);
            assert_eq!(previous_grapheme_boundary(&rope, pair[1]), pair[0]);
            for inside in pair[0] + 1..pair[1] {
                assert_eq!(previous_grapheme_boundary(&rope, inside), pair[0]);
            }
        }
        assert_eq!(previous_grapheme_boundary(&rope, 0), 0);
        assert_eq!(next_grapheme_boundary(&rope, text.len()), text.len());
    }

    fn reference_previous_word_start(rope: &Rope, offset: usize) -> usize {
        use unicode_segmentation::UnicodeSegmentation;

        let offset = rope.offset_utf16_to_offset(rope.offset_to_offset_utf16(offset));
        let left_part = rope.slice(0..offset).to_string();
        UnicodeSegmentation::split_word_bound_indices(left_part.as_str())
            .rfind(|(_, s)| !s.trim_start().is_empty())
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    fn reference_next_word_end(rope: &Rope, offset: usize) -> usize {
        use unicode_segmentation::UnicodeSegmentation;

        let offset = rope.offset_utf16_to_offset(rope.offset_to_offset_utf16(offset));
        let right_part = rope.slice(offset..rope.len()).to_string();
        UnicodeSegmentation::split_word_bound_indices(right_part.as_str())
            .find(|(_, s)| !s.trim_start().is_empty())
            .map(|(i, s)| offset + i + s.len())
            .unwrap_or(rope.len())
    }

    #[test]
    fn test_word_boundaries_match_unicode_segmentation_across_edge_cases() {
        let cases = [
            "",
            "   \t\r\n  ",
            "\u{3000}\u{3000}\u{00A0}\u{202F}",
            "hello world",
            "don't 3.14159 1,000.50 foo_bar baz:qux",
            " \u{0301}  a  \u{0301}  b\n\u{0301}c\r\n\u{0301}d\t\u{0301}e\x0C\u{0301}f\x0Bg",
            "a\u{0301}'b 1\u{202F}000   \u{202F}123\u{202F}   \u{05D0}'\u{05D1} \u{05D0}\"\u{05D1}",
            "中文🎉 🇸🇪🇸🇪🇸 👨‍👩‍👧‍👦 e\u{0301} مرحبا عالم",
            "hello\n\u{3000}\u{3000}\u{3000}",
        ];

        for text in cases {
            let rope = Rope::from(text);
            for offset in 0..=text.len() + 2 {
                assert_eq!(
                    previous_word_start(&rope, offset),
                    reference_previous_word_start(&rope, offset),
                    "previous_word_start mismatch at offset {offset} for {text:?}"
                );
                assert_eq!(
                    next_word_end(&rope, offset),
                    reference_next_word_end(&rope, offset),
                    "next_word_end mismatch at offset {offset} for {text:?}"
                );
            }
        }
    }

    #[test]
    fn test_word_boundaries_match_across_chunk_boundaries_and_long_runs() {
        // Build a multi-chunk rope (> 8 KB) whose chunks split long words,
        // long whitespace runs, punctuation chains without spaces, combining
        // marks, ZWJ emoji, and odd/even Regional Indicator runs.
        let mut text = String::new();
        text.push_str(&"a".repeat(1500));
        text.push_str(" don't 1,000.50 ");
        text.push_str(&" ".repeat(1500));
        text.push_str("\u{0301}  tail ");
        text.push_str(&"w1,w2.w3:w4'".repeat(120));
        text.push_str(" x");
        text.push_str(&"🇸🇪".repeat(200));
        text.push('🇸');
        text.push_str(" ");
        text.push_str(&"👨‍👩‍👧‍👦".repeat(120));
        text.push_str(&"\u{3000}".repeat(400));
        text.push_str("1\u{202F}000\r\nfinal");

        let rope = Rope::from(text.as_str());
        // Verify every byte offset around chunk boundaries and sampled offsets
        // across the whole rope.
        let mut offsets = Vec::new();
        let mut pos = 0;
        while pos < text.len() {
            let (chunk, chunk_start) = rope.chunk(pos);
            let chunk_end = chunk_start + chunk.len();
            for delta in 0..=48 {
                if chunk_start >= delta {
                    offsets.push(chunk_start - delta);
                }
                offsets.push((chunk_start + delta).min(text.len()));
                if chunk_end >= delta {
                    offsets.push(chunk_end - delta);
                }
                offsets.push((chunk_end + delta).min(text.len()));
            }
            pos = chunk_end;
        }
        // Also sample evenly across the entire rope.
        for offset in (0..=text.len()).step_by(19) {
            offsets.push(offset);
        }
        offsets.sort_unstable();
        offsets.dedup();

        for offset in offsets {
            assert_eq!(
                previous_word_start(&rope, offset),
                reference_previous_word_start(&rope, offset),
                "previous_word_start mismatch at offset {offset}"
            );
            assert_eq!(
                next_word_end(&rope, offset),
                reference_next_word_end(&rope, offset),
                "next_word_end mismatch at offset {offset}"
            );
        }
    }

    #[test]
    fn test_char_index_to_offset() {
        let rope = Rope::from("a 中文🎉 test\nRope");
        assert_eq!(rope.char_index_to_offset(0), 0);
        assert_eq!(rope.char_index_to_offset(1), 1);
        assert_eq!(rope.char_index_to_offset(3), "a 中".len());
        assert_eq!(rope.char_index_to_offset(5), "a 中文🎉".len());
        assert_eq!(rope.char_index_to_offset(6), "a 中文🎉 ".len());

        assert_eq!(rope.offset_to_char_index(0), 0);
        assert_eq!(rope.offset_to_char_index(1), 1);
        assert_eq!(rope.offset_to_char_index(3), 3);
        assert_eq!(rope.offset_to_char_index(4), 3);
        assert_eq!(rope.offset_to_char_index(5), 3);
        assert_eq!(rope.offset_to_char_index(6), 4);
        assert_eq!(rope.offset_to_char_index(10), 5);
    }
}
