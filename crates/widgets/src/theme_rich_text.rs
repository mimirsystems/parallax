//! The rich text group of the theme (parallax-rich-text): the stream fade's timings and the description list's sizes.

use std::time::Duration;

use gpui::Pixels;

use crate::theme_text::TextTokens;
use crate::theme_tokens::{ControlSize, SizeTokens};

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
    /// The rich text of `text`, and `size`: the fade timings are the measured ones, the label column is a few body-sized digits wide, and a list's gaps and
    /// padding are half the control's own.
    pub fn derive(text: &TextTokens, size: &SizeTokens) -> Self {
        RichTextTokens {
            stream_fade: Duration::from_millis(280),
            stream_fade_stagger: Duration::from_millis(10),
            stream_fade_tick: Duration::from_millis(33),
            description_label_width: (text.body.size * 8.5).round(),
            description_gap: size.controls.map(|control| control.gap / 2.),
            description_padding: size
                .controls
                .map(|control| (control.padding_x / 2., control.gap / 2.)),
        }
    }

    /// The gap of a list of `size`.
    pub fn description_gap(&self, size: ControlSize) -> Pixels {
        self.description_gap[size as usize]
    }

    /// The cell padding of a list of `size`, across then down.
    pub fn description_padding(&self, size: ControlSize) -> (Pixels, Pixels) {
        self.description_padding[size as usize]
    }
}
