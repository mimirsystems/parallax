//! The table group of the theme (parallax-data-table): the header, the rows, the active row and cell, and the column
//! drag line. Every default derives from the colour roles, so a look that changes them changes the tables.

use gpui::{Edges, Hsla, Pixels};

use crate::theme_tokens::{ColorTokens, ControlSize, SizeTokens};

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
    /// The height of a row, per [`ControlSize`] (read with [`TableTokens::row_height`]).
    pub row_height: [Pixels; 3],
    /// The padding of a cell, per [`ControlSize`] (read with [`TableTokens::cell_padding`]).
    pub cell_padding: [Edges<Pixels>; 3],
}

impl TableTokens {
    /// The height of a row of `size`.
    pub fn row_height(&self, size: ControlSize) -> Pixels {
        self.row_height[size as usize]
    }

    /// The padding of a cell of `size`.
    pub fn cell_padding(&self, size: ControlSize) -> Edges<Pixels> {
        self.cell_padding[size as usize]
    }

    /// The table of `colors`: the page background, a muted header, the primary colour faintly on the selected row.
    pub fn derive(colors: &ColorTokens, size: &SizeTokens) -> Self {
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
            // A row is a control's height; a cell's padding is half the control's own, across and between its children.
            row_height: size.controls.map(|control| control.height),
            cell_padding: size.controls.map(|control| Edges {
                top: control.gap / 2.,
                bottom: control.gap / 2.,
                left: control.padding_x / 2.,
                right: control.padding_x / 2.,
            }),
        }
    }
}
