//! The charts group of the theme (parallax-charts): the series palette, the grid, the up and down colours of a
//! candlestick, and how a chart's hover and first paint move. Every default derives from the colour and motion
//! roles, so a look that changes them changes the charts.

use std::time::Duration;

use gpui::{Hsla, hsla};
use parallax_motion::{Curves, Spring, Timing, Transition};

use crate::theme_tokens::{ColorTokens, MotionTokens};

/// Colours and motion of the chart widgets.
#[derive(Clone)]
#[non_exhaustive]
pub struct ChartTokens {
    /// The series colours, in order: a chart takes the first that its series count needs, then repeats them.
    pub palette: [Hsla; 5],
    /// The grid and axis lines.
    pub grid: Hsla,
    /// A rising candle.
    pub bullish: Hsla,
    /// A falling candle.
    pub bearish: Hsla,
    /// The spring a crosshair, highlight band or hover dot follows the hovered datum with.
    pub pointer: Spring,
    /// How the hover fades in when the cursor lands on a datum.
    pub enter: Transition,
    /// How the hover fades out after the cursor leaves.
    pub exit: Transition,
    /// How a chart's marks appear the first time it is painted.
    pub appear: Transition,
}

/// How far each series colour turns the primary colour's hue: the golden ratio's conjugate, so five colours stay apart.
const HUE_STEP: f32 = 0.381_966;

impl ChartTokens {
    /// The charts of `colors` and `motion`: the palette turns the primary colour's hue by the golden step, the grid is
    /// the border, a falling candle is the danger colour and a rising one its hue turned to green; the pointer is a
    /// snappy spring, the hover and the first paint the theme's.
    pub fn derive(colors: &ColorTokens, motion: &MotionTokens) -> Self {
        let primary = colors.primary;
        let palette = std::array::from_fn(|i| Hsla {
            h: (primary.h + HUE_STEP * i as f32).fract(),
            s: primary.s.max(0.5),
            l: primary.l.clamp(0.4, 0.6),
            a: 1.,
        });
        ChartTokens {
            palette,
            grid: colors.border,
            bullish: hsla(0.38, colors.danger.s.max(0.5), colors.danger.l, 1.),
            bearish: colors.danger,
            pointer: Spring::SNAPPY,
            enter: motion.hover.clone(),
            exit: motion.hover.clone(),
            appear: Timing::new(Duration::from_millis(500), Curves::EASE_OUT).into(),
        }
    }
}
