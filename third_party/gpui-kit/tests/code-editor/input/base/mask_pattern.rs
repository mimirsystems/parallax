#[cfg(test)]
mod tests {
    use super::{MaskPattern, MaskToken};

    #[test]
    fn test_is_match() {
        assert_eq!(MaskToken::Sep('(').is_match('('), true);
        assert_eq!(MaskToken::Sep('-').is_match('('), false);
        assert_eq!(MaskToken::Sep('-').is_match('3'), false);

        assert_eq!(MaskToken::Digit.is_match('0'), true);
        assert_eq!(MaskToken::Digit.is_match('9'), true);
        assert_eq!(MaskToken::Digit.is_match('a'), false);
        assert_eq!(MaskToken::Digit.is_match('C'), false);

        assert_eq!(MaskToken::Letter.is_match('a'), true);
        assert_eq!(MaskToken::Letter.is_match('Z'), true);
        assert_eq!(MaskToken::Letter.is_match('3'), false);
        assert_eq!(MaskToken::Letter.is_match('-'), false);

        assert_eq!(MaskToken::LetterOrDigit.is_match('0'), true);
        assert_eq!(MaskToken::LetterOrDigit.is_match('9'), true);
        assert_eq!(MaskToken::LetterOrDigit.is_match('a'), true);
        assert_eq!(MaskToken::LetterOrDigit.is_match('Z'), true);
        assert_eq!(MaskToken::LetterOrDigit.is_match('3'), true);

        assert_eq!(MaskToken::Any.is_match('a'), true);
        assert_eq!(MaskToken::Any.is_match('3'), true);
        assert_eq!(MaskToken::Any.is_match('-'), true);
        assert_eq!(MaskToken::Any.is_match(' '), true);
    }

    #[test]
    fn test_mask_none() {
        let mask = MaskPattern::None;
        assert_eq!(mask.is_none(), true);
        assert_eq!(mask.is_valid("1124124ASLDJKljk"), true);
        assert_eq!(mask.mask("hello-world"), "hello-world");
        assert_eq!(mask.unmask("hello-world"), "hello-world");
    }

    #[test]
    fn test_mask_pattern1() {
        let mask = MaskPattern::new("(AA)999-999");
        assert_eq!(
            mask.tokens(),
            Some(&vec![
                MaskToken::Sep('('),
                MaskToken::Letter,
                MaskToken::Letter,
                MaskToken::Sep(')'),
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Sep('-'),
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Digit,
            ])
        );

        assert_eq!(mask.is_valid_at('(', 0), true);
        assert_eq!(mask.is_valid_at('H', 0), true);
        assert_eq!(mask.is_valid_at('3', 0), false);
        assert_eq!(mask.is_valid_at('-', 0), false);
        assert_eq!(mask.is_valid_at(')', 1), false);
        assert_eq!(mask.is_valid_at('H', 1), true);
        assert_eq!(mask.is_valid_at('1', 1), false);
        assert_eq!(mask.is_valid_at('e', 2), true);
        assert_eq!(mask.is_valid_at(')', 3), true);
        assert_eq!(mask.is_valid_at('1', 3), true);
        assert_eq!(mask.is_valid_at('2', 4), true);

        assert_eq!(mask.is_valid("(AB)123-456"), true);

        assert_eq!(mask.mask("AB123456"), "(AB)123-456");
        assert_eq!(mask.mask("(AB)123-456"), "(AB)123-456");
        assert_eq!(mask.mask("(AB123456"), "(AB)123-456");
        assert_eq!(mask.mask("AB123-456"), "(AB)123-456");
        assert_eq!(mask.mask("AB123-"), "(AB)123-");
        assert_eq!(mask.mask("AB123--"), "(AB)123-");
        assert_eq!(mask.mask("AB123-4"), "(AB)123-4");

        let unmasked_text = mask.unmask("(AB)123-456");
        assert_eq!(unmasked_text, "AB123456");

        assert_eq!(mask.is_valid("12AB345"), false);
        assert_eq!(mask.is_valid("(11)123-456"), false);
        assert_eq!(mask.is_valid("##"), false);
        assert_eq!(mask.is_valid("(AB)123456"), true);
    }

    #[test]
    fn test_mask_pattern2() {
        let mask = MaskPattern::new("999-999-******");
        assert_eq!(
            mask.tokens(),
            Some(&vec![
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Sep('-'),
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Digit,
                MaskToken::Sep('-'),
                MaskToken::Any,
                MaskToken::Any,
                MaskToken::Any,
                MaskToken::Any,
                MaskToken::Any,
                MaskToken::Any,
            ])
        );

        let text = "123456A(111)";
        let masked_text = mask.mask(text);
        assert_eq!(masked_text, "123-456-A(111)");
        let unmasked_text = mask.unmask(&masked_text);
        assert_eq!(unmasked_text, "123456A(111)");
        assert_eq!(mask.is_valid(&masked_text), true);
    }

    #[test]
    fn test_unmask_pattern_text_without_separators() {
        // `is_valid` accepts a text that leaves out the pattern's separators,
        // so `unmask` must not shift the following characters onto separator
        // tokens and drop them.
        let mask = MaskPattern::new("999-999");
        assert_eq!(mask.is_valid("123456"), true);
        assert_eq!(mask.unmask("123456"), "123456");

        let mask = MaskPattern::new("(AA)999-999");
        assert_eq!(mask.is_valid("(AB)123456"), true);
        assert_eq!(mask.unmask("(AB)123456"), "AB123456");
        // The fully masked text round-trips as before.
        assert_eq!(mask.unmask("(AB)123-456"), "AB123456");
    }

    #[test]
    fn test_is_valid_with_non_ascii_text() {
        let mask = MaskPattern::new("9999年99月");
        assert_eq!(mask.is_valid("2024年"), true);
        assert_eq!(mask.is_valid("2024年12月"), true);
        assert_eq!(mask.is_valid("2024年1x"), false);

        let mask = MaskPattern::new("*999");
        assert_eq!(mask.is_valid("€"), true);
        assert_eq!(mask.is_valid("€123"), true);
    }

    #[test]
    fn test_number_with_group_separator() {
        // Use comma as group separator
        let mask = MaskPattern::number(Some(','));
        assert_eq!(mask.mask("1234567"), "1,234,567");
        assert_eq!(mask.mask("1,234,567"), "1,234,567");
        assert_eq!(mask.unmask("1,234,567"), "1234567");
        let mask = MaskPattern::number(Some(','));
        assert_eq!(mask.mask("1234567.89"), "1,234,567.89");
        assert_eq!(mask.unmask("1,234,567.89"), "1234567.89");

        // Use space as group separator
        let mask = MaskPattern::number(Some(' '));
        assert_eq!(mask.mask("1234567"), "1 234 567");
        assert_eq!(mask.unmask("1 234 567"), "1234567");
        let mask = MaskPattern::number(Some(' '));
        assert_eq!(mask.mask("1234567.89"), "1 234 567.89");
        assert_eq!(mask.unmask("1 234 567.89"), "1234567.89");

        // No group separator
        let mask = MaskPattern::number(None);
        assert_eq!(mask.mask("1234567"), "1234567");
        assert_eq!(mask.unmask("1234567"), "1234567");
        let mask = MaskPattern::number(None);
        assert_eq!(mask.mask("1234567.89"), "1234567.89");
        assert_eq!(mask.unmask("1234567.89"), "1234567.89");
    }

    #[test]
    fn test_number_with_fraction_digits() {
        let mask = MaskPattern::Number {
            separator: Some(','),
            fraction: Some(4),
        };

        assert_eq!(mask.mask("1234567"), "1,234,567");
        assert_eq!(mask.unmask("1,234,567"), "1234567");
        assert_eq!(mask.mask("1234567."), "1,234,567.");
        assert_eq!(mask.mask("1234567.89"), "1,234,567.89");
        assert_eq!(mask.unmask("1,234,567.890"), "1234567.89");
        assert_eq!(mask.mask("1234567.891"), "1,234,567.891");
        assert_eq!(mask.mask("1234567.891234"), "1,234,567.8912");

        let mask = MaskPattern::Number {
            separator: Some(','),
            fraction: None,
        };

        assert_eq!(mask.mask("1234567.1234567"), "1,234,567.1234567");

        let mask = MaskPattern::Number {
            separator: Some(','),
            fraction: Some(0),
        };

        assert_eq!(mask.mask("1234567.1234567"), "1,234,567");
    }

    #[test]
    fn test_unmask_number_drops_a_zero_fraction() {
        let mask = MaskPattern::Number {
            separator: Some(','),
            fraction: Some(2),
        };

        // The fraction's zeros are not part of the value, and neither is the
        // point they leave behind.
        assert_eq!(mask.unmask("1,234.00"), "1234");
        assert_eq!(mask.unmask("0.00"), "0");
        // Significant fraction digits stay.
        assert_eq!(mask.unmask("1,234.50"), "1234.5");
        assert_eq!(mask.unmask("1,234.05"), "1234.05");
        // A leading-dot number keeps one digit after the point, so it still
        // reads as a number.
        assert_eq!(mask.unmask(".00"), ".0");
        assert_eq!(mask.unmask("-.0"), "-.0");
        // A point with no fraction at all is left as typed.
        assert_eq!(mask.unmask("."), ".");
    }

    #[test]
    fn test_signed_number_numbers() {
        let mask = MaskPattern::Number {
            separator: Some(','),
            fraction: Some(2),
        };

        assert_eq!(mask.is_valid("-"), true);
        assert_eq!(mask.is_valid("-1234567"), true);
        assert_eq!(mask.is_valid("-1,234,567"), true);
        assert_eq!(mask.is_valid("-1234567."), true);
        assert_eq!(mask.is_valid("-1234567.89"), true);

        assert_eq!(mask.is_valid("+"), true);
        assert_eq!(mask.is_valid("+1234567"), true);
        assert_eq!(mask.is_valid("+1,234,567"), true);
        assert_eq!(mask.is_valid("+1234567."), true);
        assert_eq!(mask.is_valid("+1234567.89"), true);

        // Only one sign is valid
        assert_eq!(mask.is_valid("+-"), false);
        assert_eq!(mask.is_valid("-+"), false);
        assert_eq!(mask.is_valid("+-1234567"), false);

        // No sign is valid in the middle of the number
        assert_eq!(mask.is_valid("1,-234,567"), false);
        assert_eq!(mask.is_valid("12-34567.89"), false);

        // Signs in fractions are invalid
        assert_eq!(mask.is_valid("+1234567.-"), false);

        // The separator does not show up before the sign i.e. -,123
        assert_eq!(mask.mask("-123"), "-123");

        assert_eq!(mask.mask("-1234567"), "-1,234,567");
        assert_eq!(mask.mask("+1234567"), "+1,234,567");
        assert_eq!(mask.unmask("-1,234,567"), "-1234567");
        assert_eq!(mask.mask("-1234567."), "-1,234,567.");
        assert_eq!(mask.mask("-1234567.89"), "-1,234,567.89");
    }

    #[test]
    fn test_number_leading_dot() {
        let mask = MaskPattern::number(None);
        assert_eq!(mask.is_valid("."), true);
        assert_eq!(mask.is_valid(".5"), true);
        assert_eq!(mask.is_valid("-."), true);
        assert_eq!(mask.is_valid("-.5"), true);
        assert_eq!(mask.is_valid("1.2.3"), false);
        assert_eq!(mask.is_valid("1.."), false);

        // A bare leading dot is kept as-is (not completed to "0."), so that
        // deleting the integer part of "1.2" keeps ".2" and stays editable.
        assert_eq!(mask.mask("."), ".");
        assert_eq!(mask.mask(".5"), ".5");
        assert_eq!(mask.mask("-.5"), "-.5");
        assert_eq!(mask.mask("+.5"), "+.5");

        let mask = MaskPattern::number(Some(','));
        assert_eq!(mask.mask(".5"), ".5");
        assert_eq!(mask.mask("-.5"), "-.5");
    }

    #[test]
    fn test_normalize_number_input() {
        use std::borrow::Cow;

        use super::normalize_number_input;

        // Fast path: no allocation when nothing to normalize
        assert!(matches!(
            normalize_number_input("-1,234.5"),
            Cow::Borrowed(_)
        ));

        // Full-width digits
        assert_eq!(normalize_number_input("0123456789"), "0123456789");
        // Full-width signs, dot and comma
        assert_eq!(normalize_number_input("＋1．5"), "+1.5");
        assert_eq!(normalize_number_input("－1，234"), "-1,234");
        // Minus sign (U+2212)
        assert_eq!(normalize_number_input("−1.5"), "-1.5");
        // Ideographic full stop
        assert_eq!(normalize_number_input("12。5"), "12.5");
        // Other characters are kept as-is
        assert_eq!(normalize_number_input("ab 中 1"), "ab 中 1");
    }

    #[test]
    fn test_mask_with_cursor() {
        let mask = |pattern: &MaskPattern, text: &str, cursor: usize| {
            let (masked, cursor) = pattern.mask_with_cursor(text, cursor);
            (masked.to_string(), cursor)
        };

        // Separators the pattern inserts before the cursor move it, the
        // ones after it do not.
        let phone = MaskPattern::new("(999)999-999");
        assert_eq!(mask(&phone, "1234", 4), ("(123)4".into(), 6));
        assert_eq!(mask(&phone, "1234", 3), ("(123)4".into(), 4));
        assert_eq!(mask(&phone, "(123)4", 3), ("(123)4".into(), 3));
        assert_eq!(mask(&phone, "1234", 0), ("(123)4".into(), 0));
        // Input the pattern drops leaves the cursor at the end.
        assert_eq!(mask(&phone, "12a4", 4), ("(12".into(), 3));
        // A separator the text already has, where the pattern has not reached
        // its own yet, is skipped instead of ending the mask: inserting a
        // digit just before it must not drop the text after it.
        assert_eq!(mask(&phone, "1239)4", 4), ("(123)94".into(), 6));
        let phone3 = MaskPattern::new("999-999-999");
        assert_eq!(mask(&phone3, "1239-456", 4), ("123-945-6".into(), 5));
        let date = MaskPattern::new("9999年99月");
        assert_eq!(mask(&date, "202412", 6), ("2024年12".into(), 9));

        // Regrouping counts only the digits before the cursor.
        let number = MaskPattern::number(Some('\u{2019}'));
        assert_eq!(
            mask(&number, "1\u{2019}34\u{2019}567", 4),
            ("134\u{2019}567".into(), 1)
        );
        assert_eq!(mask(&number, "9234", 1), ("9\u{2019}234".into(), 1));
        assert_eq!(mask(&number, "-1234", 1), ("-1\u{2019}234".into(), 1));
        let number = MaskPattern::Number {
            separator: Some(','),
            fraction: Some(2),
        };
        assert_eq!(mask(&number, "1.2345", 6), ("1.23".into(), 4));

        // Without a separator the number is not rewritten.
        assert_eq!(
            mask(&MaskPattern::number(None), "1234", 2),
            ("1234".into(), 2)
        );
        assert_eq!(mask(&MaskPattern::None, "abc", 9), ("abc".into(), 3));
    }
}
