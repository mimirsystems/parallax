//! The diff viewer group of the theme (parallax-diff-viewer): row height, gutter and scroll steps. Every number is a field;
//! lengths in `em` follow the mono font's size and lengths in `rem` follow the window's, so a look that changes the type
//! ramp changes the diff.

use gpui::Pixels;

/// Sizes of the diff viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DiffTokens {
    /// A row's height, in mono font sizes.
    pub row_height_em: f32,
    /// The width of one line-number digit, in mono font sizes.
    pub digit_width_em: f32,
    /// What a line-number gutter adds to its digits, in rem.
    pub gutter_padding_rem: f32,
    /// Space around the code that the content width keeps on each side, in rem.
    pub content_margin_rem: f32,
    /// Space a gutter marker keeps beside the code, in rem.
    pub marker_gap_rem: f32,
    /// The status colour strip at a changed row's edge.
    pub status_strip: Pixels,
    /// How far a press may move and still be a click, not a selection drag.
    pub click_slop: Pixels,
    /// An arrow key's vertical scroll, in rem.
    pub line_step_rem: f32,
    /// An arrow key's horizontal scroll, in rem.
    pub column_step_rem: f32,
    /// A page key's scroll, as a share of the viewport.
    pub page_step: f32,
    /// The least and the most of the width the original column of a split diff takes.
    pub split_ratio: [f32; 2],
}

impl DiffTokens {
    /// The neutral diff viewer.
    pub const NEUTRAL: Self = DiffTokens {
        row_height_em: 1.6,
        digit_width_em: 0.7,
        gutter_padding_rem: 1.,
        content_margin_rem: 2.,
        marker_gap_rem: 0.5,
        status_strip: gpui::px(3.),
        click_slop: gpui::px(3.),
        line_step_rem: 1.5,
        column_step_rem: 3.,
        page_step: 0.9,
        split_ratio: [0.1, 0.9],
    };
}
