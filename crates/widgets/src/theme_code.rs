//! The code group of the theme (parallax-code-editor): the colour of each syntax capture, and the editor's gutter and
//! line colours. Every default derives from the colour roles, so a look that changes them changes the editor.

use gpui::{Hsla, Pixels, hsla};

use crate::theme_tokens::{ColorTokens, ControlSize, SizeTokens};

/// How one syntax capture is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CodeStyle {
    /// The text colour.
    pub color: Hsla,
    /// Whether the text is italic.
    pub italic: bool,
    /// Whether the text is bold.
    pub bold: bool,
}

/// Colours of the code editor.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CodeTokens {
    /// The style of each syntax capture by its name (`keyword`, `string.escape`, ...): a capture with no row is drawn in
    /// the text colour.
    pub syntax: Vec<(&'static str, CodeStyle)>,
    /// The background of the line the caret is on.
    pub active_line: Hsla,
    /// The line numbers in the gutter.
    pub line_number: Hsla,
    /// The line number of the line the caret is on.
    pub active_line_number: Hsla,
    /// Whitespace and other invisible characters, when shown.
    pub invisible: Hsla,
    /// The gutter's background.
    pub gutter_background: Hsla,
    /// The height of an input, per [`ControlSize`] (read with [`CodeTokens::input_height`]).
    pub input_height: [Pixels; 3],
    /// The padding of an input, left and right, per [`ControlSize`].
    pub input_padding_x: [Pixels; 3],
    /// The padding of an input, top and bottom, per [`ControlSize`].
    pub input_padding_y: [Pixels; 3],
}

impl CodeTokens {
    /// The height of an input of `size`.
    pub fn input_height(&self, size: ControlSize) -> Pixels {
        self.input_height[size as usize]
    }

    /// The padding of an input of `size`, left and right.
    pub fn input_padding_x(&self, size: ControlSize) -> Pixels {
        self.input_padding_x[size as usize]
    }

    /// The padding of an input of `size`, top and bottom.
    pub fn input_padding_y(&self, size: ControlSize) -> Pixels {
        self.input_padding_y[size as usize]
    }
}

/// Where a capture's colour comes from.
#[derive(Clone, Copy)]
enum Source {
    /// The n-th hue of the series, turning the primary colour's hue by the golden step.
    Hue(usize),
    Foreground,
    Muted,
    Danger,
}

/// One row per syntax capture: its name, where its colour comes from, italic, bold. Add a capture as a row.
const SYNTAX: [(&str, Source, bool, bool); 38] = [
    ("attribute", Source::Hue(2), false, false),
    ("boolean", Source::Hue(2), false, false),
    ("comment", Source::Muted, true, false),
    ("comment.doc", Source::Muted, true, false),
    ("constant", Source::Hue(2), false, false),
    ("constructor", Source::Hue(3), false, false),
    ("embedded", Source::Foreground, false, false),
    ("emphasis", Source::Foreground, true, false),
    ("emphasis.strong", Source::Foreground, false, true),
    ("enum", Source::Hue(4), false, false),
    ("function", Source::Hue(3), false, false),
    ("keyword", Source::Hue(0), false, false),
    ("label", Source::Hue(3), false, false),
    ("link_text", Source::Hue(3), false, false),
    ("link_uri", Source::Muted, true, false),
    ("number", Source::Hue(2), false, false),
    ("operator", Source::Foreground, false, false),
    ("preproc", Source::Hue(0), false, false),
    ("property", Source::Foreground, false, false),
    ("punctuation", Source::Muted, false, false),
    ("punctuation.bracket", Source::Muted, false, false),
    ("punctuation.delimiter", Source::Muted, false, false),
    ("punctuation.list_marker", Source::Hue(0), false, false),
    ("punctuation.special", Source::Hue(0), false, false),
    ("string", Source::Hue(1), false, false),
    ("string.escape", Source::Hue(1), false, true),
    ("string.regex", Source::Hue(1), false, false),
    ("string.special", Source::Danger, false, false),
    ("string.special.symbol", Source::Danger, false, false),
    ("tag", Source::Hue(0), false, false),
    ("tag.doctype", Source::Muted, false, false),
    ("text.code.span", Source::Hue(4), false, false),
    ("text.literal", Source::Hue(4), false, false),
    ("title", Source::Hue(0), false, true),
    ("type", Source::Hue(4), false, false),
    ("variable", Source::Foreground, false, false),
    ("variable.special", Source::Danger, false, false),
    ("variant", Source::Hue(4), false, false),
];

/// How far each series hue turns the primary colour's hue: the golden ratio's conjugate, so five hues stay apart.
const HUE_STEP: f32 = 0.381_966;

impl CodeTokens {
    /// The code colours of `colors`: keywords in the primary colour, the other captures in hues turned from it, comments
    /// and punctuation muted, and the gutter on the background.
    pub fn derive(colors: &ColorTokens, size: &SizeTokens) -> Self {
        let primary = colors.primary;
        let hue = |n: usize| Hsla {
            h: (primary.h + HUE_STEP * n as f32).fract(),
            s: primary.s.max(0.5),
            l: primary.l.clamp(0.4, 0.6),
            a: 1.,
        };
        let syntax = SYNTAX
            .iter()
            .map(|&(name, source, italic, bold)| {
                let color = match source {
                    Source::Hue(n) => hue(n),
                    Source::Foreground => colors.foreground,
                    Source::Muted => colors.muted_foreground,
                    Source::Danger => colors.danger,
                };
                (
                    name,
                    CodeStyle {
                        color,
                        italic,
                        bold,
                    },
                )
            })
            .collect();
        let faint = |color: Hsla, alpha: f32| hsla(color.h, color.s, color.l, alpha);
        CodeTokens {
            syntax,
            active_line: faint(colors.foreground, 0.05),
            line_number: colors.muted_foreground,
            active_line_number: colors.foreground,
            invisible: faint(colors.muted_foreground, 0.4),
            gutter_background: colors.background,
            // An input is a control's height and side padding; its top and bottom padding is a quarter of the control's gap.
            input_height: size.controls.map(|control| control.height),
            input_padding_x: size.controls.map(|control| control.padding_x),
            input_padding_y: size.controls.map(|control| control.gap / 4.),
        }
    }
}
