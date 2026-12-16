//! The rich text group of the theme (parallax-rich-text): the stream fade's timings and the description list's sizes.

use std::time::Duration;

use gpui::{Pixels, px};

use crate::theme_tokens::ControlSize;

/// Timings and sizes of rich text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RichTextTokens {
    /// How long a streamed word takes to fade in. It has to outlast the gap between chunks, or no gradient shows on the tail.
    pub stream_fade: Duration,
    /// The wait between one word of a chunk and the next, well under the gap between chunks.
    pub stream_fade_stagger: Duration,
    /// How often a fading view redraws.
    pub stream_fade_tick: Duration,
    /// The label column of a horizontal description list.
    pub description_label_width: Pixels,
    /// The gap between a description list's rows when it has no borders, per [`ControlSize`].
    pub description_gap: [Pixels; 3],
    /// A bordered description list's cell padding, across then down, per [`ControlSize`].
    pub description_padding: [(Pixels, Pixels); 3],
}

impl RichTextTokens {
    /// The neutral rich text.
    pub const NEUTRAL: Self = RichTextTokens {
        stream_fade: Duration::from_millis(280),
        stream_fade_stagger: Duration::from_millis(10),
        stream_fade_tick: Duration::from_millis(33),
        description_label_width: px(120.),
        description_gap: [px(2.), px(4.), px(8.)],
        description_padding: [(px(4.), px(2.)), (px(8.), px(4.)), (px(12.), px(6.))],
    };

    /// The gap of a list of `size`.
    pub fn description_gap(&self, size: ControlSize) -> Pixels {
        self.description_gap[size as usize]
    }

    /// The cell padding of a list of `size`, across then down.
    pub fn description_padding(&self, size: ControlSize) -> (Pixels, Pixels) {
        self.description_padding[size as usize]
    }
}
