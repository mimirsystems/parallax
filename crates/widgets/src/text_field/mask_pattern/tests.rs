// Ported from longbridge/gpui-kit crates/base/src/input/base/mask_pattern.rs @ 57db94a (its tests). Copyright 2024 -
// 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.

//! gpui-base's mask tests as tables: each row names the test it comes from.

use std::borrow::Cow;

use super::{MaskPattern, MaskToken, normalize_number_input};

fn number(separator: Option<char>, fraction: Option<usize>) -> MaskPattern {
    MaskPattern::Number {
        separator,
        fraction,
    }
}

/// (test, token, character, matches).
#[test]
fn is_match_rows() {
    use MaskToken::{Any, Digit, Letter, LetterOrDigit, Sep};
    let rows = [
        ("test_is_match", Sep('('), '(', true),
        ("test_is_match", Sep('-'), '(', false),
        ("test_is_match", Sep('-'), '3', false),
        ("test_is_match", Digit, '0', true),
        ("test_is_match", Digit, '9', true),
        ("test_is_match", Digit, 'a', false),
        ("test_is_match", Digit, 'C', false),
        ("test_is_match", Letter, 'a', true),
        ("test_is_match", Letter, 'Z', true),
        ("test_is_match", Letter, '3', false),
        ("test_is_match", Letter, '-', false),
        ("test_is_match", LetterOrDigit, '0', true),
        ("test_is_match", LetterOrDigit, '9', true),
        ("test_is_match", LetterOrDigit, 'a', true),
        ("test_is_match", LetterOrDigit, 'Z', true),
        ("test_is_match", LetterOrDigit, '3', true),
        ("test_is_match", Any, 'a', true),
        ("test_is_match", Any, '3', true),
        ("test_is_match", Any, '-', true),
        ("test_is_match", Any, ' ', true),
    ];
    for (name, token, character, matches) in rows {
        assert_eq!(
            token.is_match(character),
            matches,
            "{name}: {token:?} {character:?}"
        );
    }
}

/// (test, pattern, tokens).
#[test]
fn tokens_rows() {
    use MaskToken::{Any, Digit, Letter, Sep};
    let rows = [
        (
            "test_mask_pattern1",
            "(AA)999-999",
            vec![
                Sep('('),
                Letter,
                Letter,
                Sep(')'),
                Digit,
                Digit,
                Digit,
                Sep('-'),
                Digit,
                Digit,
                Digit,
            ],
        ),
        (
            "test_mask_pattern2",
            "999-999-******",
            vec![
                Digit,
                Digit,
                Digit,
                Sep('-'),
                Digit,
                Digit,
                Digit,
                Sep('-'),
                Any,
                Any,
                Any,
                Any,
                Any,
                Any,
            ],
        ),
    ];
    for (name, pattern, tokens) in rows {
        assert_eq!(MaskPattern::new(pattern).tokens(), Some(&tokens), "{name}");
    }
}

/// (test, pattern, character, position, valid).
#[test]
fn is_valid_at_rows() {
    let rows = [
        ('(', 0, true),
        ('H', 0, true),
        ('3', 0, false),
        ('-', 0, false),
        (')', 1, false),
        ('H', 1, true),
        ('1', 1, false),
        ('e', 2, true),
        (')', 3, true),
        ('1', 3, true),
        ('2', 4, true),
    ];
    let mask = MaskPattern::new("(AA)999-999");
    for (character, position, valid) in rows {
        assert_eq!(
            mask.is_valid_at(character, position),
            valid,
            "test_mask_pattern1: {character:?} at {position}"
        );
    }
}

/// (test, mask, text, valid).
#[test]
fn is_valid_rows() {
    let pattern = MaskPattern::new;
    let signed = || number(Some(','), Some(2));
    let rows = [
        (
            "test_mask_none",
            MaskPattern::None,
            "1124124ASLDJKljk",
            true,
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "(AB)123-456",
            true,
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "12AB345",
            false,
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "(11)123-456",
            false,
        ),
        ("test_mask_pattern1", pattern("(AA)999-999"), "##", false),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "(AB)123456",
            true,
        ),
        (
            "test_mask_pattern2",
            pattern("999-999-******"),
            "123-456-A(111)",
            true,
        ),
        (
            "test_is_valid_with_non_ascii_text",
            pattern("9999年99月"),
            "2024年",
            true,
        ),
        (
            "test_is_valid_with_non_ascii_text",
            pattern("9999年99月"),
            "2024年12月",
            true,
        ),
        (
            "test_is_valid_with_non_ascii_text",
            pattern("9999年99月"),
            "2024年1x",
            false,
        ),
        (
            "test_is_valid_with_non_ascii_text",
            pattern("*999"),
            "€",
            true,
        ),
        (
            "test_is_valid_with_non_ascii_text",
            pattern("*999"),
            "€123",
            true,
        ),
        ("test_signed_number_numbers", signed(), "-", true),
        ("test_signed_number_numbers", signed(), "-1234567", true),
        ("test_signed_number_numbers", signed(), "-1,234,567", true),
        ("test_signed_number_numbers", signed(), "-1234567.", true),
        ("test_signed_number_numbers", signed(), "-1234567.89", true),
        ("test_signed_number_numbers", signed(), "+", true),
        ("test_signed_number_numbers", signed(), "+1234567", true),
        ("test_signed_number_numbers", signed(), "+1,234,567", true),
        ("test_signed_number_numbers", signed(), "+1234567.", true),
        ("test_signed_number_numbers", signed(), "+1234567.89", true),
        (
            "test_signed_number_numbers: one sign",
            signed(),
            "+-",
            false,
        ),
        (
            "test_signed_number_numbers: one sign",
            signed(),
            "-+",
            false,
        ),
        (
            "test_signed_number_numbers: one sign",
            signed(),
            "+-1234567",
            false,
        ),
        (
            "test_signed_number_numbers: no sign inside",
            signed(),
            "1,-234,567",
            false,
        ),
        (
            "test_signed_number_numbers: no sign inside",
            signed(),
            "12-34567.89",
            false,
        ),
        (
            "test_signed_number_numbers: no sign in fractions",
            signed(),
            "+1234567.-",
            false,
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            ".",
            true,
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            ".5",
            true,
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            "-.",
            true,
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            "-.5",
            true,
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            "1.2.3",
            false,
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            "1..",
            false,
        ),
    ];
    for (name, mask, text, valid) in rows {
        assert_eq!(mask.is_valid(text), valid, "{name}: {text:?}");
    }
}

/// (test, mask, text, masked).
#[test]
fn mask_rows() {
    let pattern = MaskPattern::new;
    let rows = [
        (
            "test_mask_none",
            MaskPattern::None,
            "hello-world",
            "hello-world",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "AB123456",
            "(AB)123-456",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "(AB)123-456",
            "(AB)123-456",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "(AB123456",
            "(AB)123-456",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "AB123-456",
            "(AB)123-456",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "AB123-",
            "(AB)123-",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "AB123--",
            "(AB)123-",
        ),
        (
            "test_mask_pattern1",
            pattern("(AA)999-999"),
            "AB123-4",
            "(AB)123-4",
        ),
        (
            "test_mask_pattern2",
            pattern("999-999-******"),
            "123456A(111)",
            "123-456-A(111)",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(',')),
            "1234567",
            "1,234,567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(',')),
            "1,234,567",
            "1,234,567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(',')),
            "1234567.89",
            "1,234,567.89",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(' ')),
            "1234567",
            "1 234 567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(' ')),
            "1234567.89",
            "1 234 567.89",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(None),
            "1234567",
            "1234567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(None),
            "1234567.89",
            "1234567.89",
        ),
        (
            "test_number_with_fraction_digits, no separator",
            number(None, Some(2)),
            "1234567.891234",
            "1234567.89",
        ),
        (
            "test_number_with_fraction_digits, no separator, none kept",
            number(None, Some(0)),
            "1234567.89",
            "1234567",
        ),
        (
            "test_number_with_fraction_digits, no separator, a bare point",
            number(None, Some(2)),
            "1234567.",
            "1234567.",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1234567",
            "1,234,567",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1234567.",
            "1,234,567.",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1234567.89",
            "1,234,567.89",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1234567.891",
            "1,234,567.891",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1234567.891234",
            "1,234,567.8912",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), None),
            "1234567.1234567",
            "1,234,567.1234567",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(0)),
            "1234567.1234567",
            "1,234,567",
        ),
        (
            "test_signed_number_numbers: no separator before the sign",
            number(Some(','), Some(2)),
            "-123",
            "-123",
        ),
        (
            "test_signed_number_numbers",
            number(Some(','), Some(2)),
            "-1234567",
            "-1,234,567",
        ),
        (
            "test_signed_number_numbers",
            number(Some(','), Some(2)),
            "+1234567",
            "+1,234,567",
        ),
        (
            "test_signed_number_numbers",
            number(Some(','), Some(2)),
            "-1234567.",
            "-1,234,567.",
        ),
        (
            "test_signed_number_numbers",
            number(Some(','), Some(2)),
            "-1234567.89",
            "-1,234,567.89",
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            ".",
            ".",
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            ".5",
            ".5",
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            "-.5",
            "-.5",
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(None),
            "+.5",
            "+.5",
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(Some(',')),
            ".5",
            ".5",
        ),
        (
            "test_number_leading_dot",
            MaskPattern::number(Some(',')),
            "-.5",
            "-.5",
        ),
    ];
    for (name, mask, text, masked) in rows {
        assert_eq!(mask.mask(text).as_ref(), masked, "{name}: {text:?}");
    }
}

/// (test, mask, masked text, unmasked).
#[test]
fn unmask_rows() {
    let rows = [
        (
            "test_mask_none",
            MaskPattern::None,
            "hello-world",
            "hello-world",
        ),
        (
            "test_mask_pattern1",
            MaskPattern::new("(AA)999-999"),
            "(AB)123-456",
            "AB123456",
        ),
        (
            "test_mask_pattern2",
            MaskPattern::new("999-999-******"),
            "123-456-A(111)",
            "123456A(111)",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(',')),
            "1,234,567",
            "1234567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(',')),
            "1,234,567.89",
            "1234567.89",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(' ')),
            "1 234 567",
            "1234567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(Some(' ')),
            "1 234 567.89",
            "1234567.89",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(None),
            "1234567",
            "1234567",
        ),
        (
            "test_number_with_group_separator",
            MaskPattern::number(None),
            "1234567.89",
            "1234567.89",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1,234,567",
            "1234567",
        ),
        (
            "test_number_with_fraction_digits",
            number(Some(','), Some(4)),
            "1,234,567.890",
            "1234567.89",
        ),
        (
            "test_signed_number_numbers",
            number(Some(','), Some(2)),
            "-1,234,567",
            "-1234567",
        ),
    ];
    for (name, mask, text, unmasked) in rows {
        assert_eq!(mask.unmask(text), unmasked, "{name}: {text:?}");
    }
}

/// test_mask_none's `is_none`, and test_normalize_number_input: (input, normalized, borrowed).
#[test]
fn normalize_number_input_rows() {
    assert!(MaskPattern::None.is_none(), "test_mask_none");
    let rows = [
        (
            "fast path: nothing to normalize",
            "-1,234.5",
            "-1,234.5",
            true,
        ),
        (
            "full-width digits",
            "０１２３４５６７８９",
            "0123456789",
            false,
        ),
        ("full-width signs, dot and comma", "＋1．5", "+1.5", false),
        (
            "full-width signs, dot and comma",
            "－1，234",
            "-1,234",
            false,
        ),
        ("minus sign (U+2212)", "−1.5", "-1.5", false),
        ("ideographic full stop", "12。5", "12.5", false),
        (
            "other characters are kept as-is",
            "ab 中 1",
            "ab 中 1",
            true,
        ),
    ];
    for (name, input, normalized, borrowed) in rows {
        let output = normalize_number_input(input);
        assert_eq!(output, normalized, "test_normalize_number_input: {name}");
        assert_eq!(
            matches!(output, Cow::Borrowed(_)),
            borrowed,
            "test_normalize_number_input: {name}: borrowed"
        );
    }
}
