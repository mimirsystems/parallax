//! What GPUI Kit's `virtual_list.rs` and `table.rs` take from the rest of its base crate, in one place so the ported files
//! stay as GPUI Kit wrote them.

use parallax::gpui::{
    App, Axis, Bounds, Div, InteractiveElement, ParentElement, Pixels, Stateful,
    StatefulInteractiveElement, Styled, Window, canvas, div,
};

/// `Axis::is_horizontal` and `is_vertical`.
pub trait AxisExt {
    fn is_horizontal(self) -> bool;
    fn is_vertical(self) -> bool;
}

impl AxisExt for Axis {
    #[inline]
    fn is_horizontal(self) -> bool {
        self == Axis::Horizontal
    }

    #[inline]
    fn is_vertical(self) -> bool {
        self == Axis::Vertical
    }
}

/// GPUI Kit's `InteractiveElementExt::lock_scroll_axis`: scrolling locks to the gesture's dominant axis where the platform
/// has the filter (not on wasm32, as GPUI Kit's).
pub trait InteractiveElementExt: InteractiveElement {
    fn lock_scroll_axis(self) -> Self
    where
        Self: Sized + StatefulInteractiveElement,
    {
        #[cfg(target_family = "wasm")]
        {
            self
        }
        #[cfg(not(target_family = "wasm"))]
        {
            self.restrict_scroll_to_axis()
        }
    }
}

impl<E: InteractiveElement> InteractiveElementExt for Stateful<E> {}

/// GPUI Kit's `TestSupportExt::test_support`, which marks an element for its test driver: ours is `parallax::test`
/// (queries by element id), so it marks nothing.
pub trait TestSupportExt: Sized {
    fn test_support(self) -> Self {
        self
    }
}

impl<T> TestSupportExt for T {}

/// `StyledExt::refine_style`.
pub trait StyledExt: parallax::gpui::Styled + Sized {
    fn refine_style(mut self, style: &parallax::gpui::StyleRefinement) -> Self {
        parallax::gpui::Refineable::refine(self.style(), style);
        self
    }

    /// A row that runs right to left in a right-to-left layout.
    fn flex_row_dir(self, cx: &parallax::gpui::App) -> Self {
        if parallax::widgets::LayoutDirection::global(cx).is_rtl() {
            self.flex().flex_row_reverse()
        } else {
            self.flex().flex_row()
        }
    }
}

impl<T: parallax::gpui::Styled> StyledExt for T {}

/// A row (GPUI Kit's `h_flex`).
pub fn h_flex() -> Div {
    div().flex().flex_row().items_center()
}

/// A column (GPUI Kit's `v_flex`).
pub fn v_flex() -> Div {
    div().flex().flex_col()
}

/// GPUI Kit's `ElementExt::on_prepaint`: `callback` runs during prepaint with the element's resolved bounds.
pub trait ElementExt: ParentElement + Styled + Sized {
    fn on_prepaint<F>(self, callback: F) -> Self
    where
        F: FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    {
        self.child(
            canvas(
                move |bounds, window, cx| callback(bounds, window, cx),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

impl<T: ParentElement + Styled> ElementExt for T {}

/// Where an element sits against its container (GPUI Kit's `Placement`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Placement {
    #[serde(rename = "top")]
    Top,
    #[serde(rename = "bottom")]
    Bottom,
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
}

impl std::fmt::Display for Placement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Placement::Top => "Top",
            Placement::Bottom => "Bottom",
            Placement::Left => "Left",
            Placement::Right => "Right",
        })
    }
}

impl Placement {
    pub fn is_horizontal(&self) -> bool {
        matches!(self, Placement::Left | Placement::Right)
    }

    pub fn is_vertical(&self) -> bool {
        matches!(self, Placement::Top | Placement::Bottom)
    }

    pub fn axis(&self) -> Axis {
        match self {
            Placement::Top | Placement::Bottom => Axis::Vertical,
            Placement::Left | Placement::Right => Axis::Horizontal,
        }
    }
}
