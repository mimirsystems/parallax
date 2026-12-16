//! The rich text group of the theme (parallax-rich-text): the stream fade's timings and the description list's sizes.

use std::time::Duration;

use gpui::{Pixels, px};

use crate::theme_tokens::ControlSize;

/// Timings and sizes of rich text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RichTextTokens {
    /// How long a word of streamed text takes to reach full color, and how much later each further
    /// word of the same chunk starts. Measured frame by frame from claude.ai: a chunk lands as
    /// ~6 words every ~100 ms and goes from transparent to solid in ~250-300 ms, its words lighting
    /// up a few milliseconds apart rather than all at once.
    ///
    /// The two pull in opposite directions and both matter.
    ///
    /// `stagger × words` is how long a chunk takes to light up end to end, and it has to stay well
    /// under the interval between chunks: let it reach that and chunks overlap into one continuous
    /// drip of single words, which is what staggering was meant to avoid. At 10 ms a 6-word chunk
    /// lights up in 60 ms -- one gesture, with a visible gradient inside it.
    ///
    /// The fade has to outlast that interval instead. How many words are visibly mid-fade at any
    /// moment is the reveal rate times the fade, so a short fade leaves a couple of grey glyphs on
    /// the tail and no gradient to speak of.
    pub stream_fade: Duration,
    /// The wait between one word of a chunk and the next (see [`RichTextTokens::stream_fade`]).
    pub stream_fade_stagger: Duration,
    /// How often a fading view redraws: about 30 fps, not the display's refresh rate.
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
