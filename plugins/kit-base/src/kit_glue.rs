//! What GPUI Kit's `virtual_list.rs` and `table.rs` take from the rest of its base crate, in one place so the ported files
//! stay as GPUI Kit wrote them.

use parallax::gpui::{Axis, InteractiveElement, Stateful, StatefulInteractiveElement};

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
}

impl<T: parallax::gpui::Styled> StyledExt for T {}
