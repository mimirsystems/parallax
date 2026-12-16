//! The dock group of the theme (parallax-dock-panels): the tab bar, the active tab, where a dragged panel would land, and
//! how the drop placeholder travels. Every default derives from the colour roles, so a look that changes them changes
//! the docks.

use gpui::Hsla;
use parallax_motion::Spring;

use crate::theme_tokens::ColorTokens;

/// Colours and motion of the dockable panels.
#[derive(Clone)]
#[non_exhaustive]
pub struct DockTokens {
    /// The tab bar's background.
    pub tab_bar: Hsla,
    /// The displayed tab's background, and the dragged tab's preview.
    pub tab_active: Hsla,
    /// A tab's text.
    pub tab_foreground: Hsla,
    /// What a place a dragged panel could be dropped on is tinted with.
    pub drop_target: Hsla,
    /// The line at the start of the tab a dragged tab would go before.
    pub drag_border: Hsla,
    /// The spring the drop placeholder follows the drop it would land in with.
    pub placeholder: Spring,
}

impl DockTokens {
    /// The docks of `colors`: a secondary tab bar with the background for the displayed tab, the primary colour faintly
    /// over a drop target and fully on the drag line; the placeholder moves with a snappy spring.
    pub fn derive(colors: &ColorTokens) -> Self {
        DockTokens {
            tab_bar: colors.secondary,
            tab_active: colors.background,
            tab_foreground: colors.secondary_foreground,
            drop_target: Hsla {
                a: 0.2,
                ..colors.primary
            },
            drag_border: colors.primary,
            placeholder: Spring::SNAPPY,
        }
    }
}
