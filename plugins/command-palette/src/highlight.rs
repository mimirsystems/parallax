// Ported from longbridge/gpui-kit crates/component/src/label.rs (`highlight_matches`, `match_ranges`, `lowercase_with_offsets`) @ e226cb2.
// Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE. Changed: the colour is the theme's primary; tests left out.
use std::ops::Range;

use parallax::gpui::{App, HighlightStyle, SharedString, StyledText};

use crate::kit_glue::ActiveTheme as _;

/// `text` with every occurrence of the search `query` drawn in the theme's
/// `list_highlight_foreground` color, matched the way searchable lists filter:
/// by case-insensitive substring.
pub fn highlight_matches(text: SharedString, query: &str, cx: &App) -> StyledText {
    let style = HighlightStyle {
        color: Some(cx.theme().colors.primary),
        ..Default::default()
    };
    let highlights = match_ranges(&text, query)
        .into_iter()
        .map(|range| (range, style))
        .collect::<Vec<_>>();

    StyledText::new(text).with_highlights(highlights)
}

/// `text` lowercased, with the byte range in `text` of the character behind
/// every byte of the lowercase form.
///
/// Lowercasing is not byte-for-byte: `İ` becomes two characters and `ẞ` a
/// shorter one. Mapping the lowercased offsets back keeps a match range on
/// character boundaries.
fn lowercase_with_offsets(text: &str) -> (String, Vec<Range<usize>>) {
    let lower = text.to_lowercase();
    let mut offsets = Vec::with_capacity(lower.len());
    for (start, ch) in text.char_indices() {
        let range = start..start + ch.len_utf8();
        for lower_ch in ch.to_lowercase() {
            for _ in 0..lower_ch.len_utf8() {
                offsets.push(range.clone());
            }
        }
    }
    debug_assert_eq!(offsets.len(), lower.len());
    (lower, offsets)
}

/// The byte ranges of `text` covering each case-insensitive occurrence of
/// `query`, at whole characters and without overlaps.
fn match_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let query = query.to_lowercase();
    let mut ranges = Vec::new();
    if query.is_empty() {
        return ranges;
    }

    let (lower, offsets) = lowercase_with_offsets(text);
    let mut search_start = 0;
    while let Some(pos) = lower[search_start..].find(&query) {
        let start = search_start + pos;
        let end = start + query.len();
        ranges.push(offsets[start].start..offsets[end - 1].end);

        // A match can end inside a character whose lowercase expands, so skip
        // the rest of that character and keep the ranges apart.
        search_start = end.max(start + 1);
        while search_start < lower.len() && offsets[search_start] == offsets[search_start - 1] {
            search_start += 1;
        }
    }

    ranges
}
