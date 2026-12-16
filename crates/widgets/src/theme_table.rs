//! The table group of the theme (parallax-data-table): the header, the rows, the active row and cell, and the column
//! drag line. Every default derives from the colour roles, so a look that changes them changes the tables.

use gpui::Hsla;

use crate::theme_tokens::ColorTokens;

/// Colours of the data table.
#[derive(Clone)]
#[non_exhaustive]
pub struct TableTokens {
    /// The table's background.
    pub background: Hsla,
    /// The header row's background.
    pub head: Hsla,
    /// The header row's text.
    pub head_foreground: Hsla,
    /// The line between two rows.
    pub row_border: Hsla,
    /// The selected row or cell.
    pub active: Hsla,
    /// The outline of the selected cell.
    pub active_border: Hsla,
    /// Every second row, when the table stripes.
    pub even: Hsla,
    /// The row under the pointer.
    pub hover: Hsla,
    /// The line that marks where a dragged column lands.
    pub drag_border: Hsla,
}

impl TableTokens {
    /// The table of `colors`: the page background, a muted header, the primary colour faintly on the selected row.
    pub fn derive(colors: &ColorTokens) -> Self {
        let faint = |color: Hsla, alpha: f32| Hsla { a: alpha, ..color };
        TableTokens {
            background: colors.background,
            head: colors.muted,
            head_foreground: colors.muted_foreground,
            row_border: faint(colors.border, 0.7),
            active: faint(colors.primary, 0.12),
            active_border: faint(colors.primary, 0.6),
            even: faint(colors.foreground, 0.03),
            hover: faint(colors.foreground, 0.06),
            drag_border: colors.primary,
        }
    }
}
