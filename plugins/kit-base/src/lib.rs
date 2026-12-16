//! The part of GPUI Kit's base crate under its data table: [`virtual_list`] (rows or columns of different sizes, only the
//! visible ones drawn) and the unstyled [`table`] parts. Ported near-verbatim (docs/kit-base.md).

#![allow(
    clippy::type_complexity,
    clippy::needless_borrow,
    clippy::let_and_return,
    clippy::new_without_default,
    clippy::wrong_self_convention,
    clippy::unwrap_or_default,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::expect_used,
    clippy::panic,
    clippy::manual_map,
    clippy::unused_unit,
    clippy::needless_range_loop,
    dead_code,
    unused_variables,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]
#![allow(
    clippy::unwrap_used,
    reason = "`VirtualList` has its id from `virtual_list(id, ..)`, so the element's global id is always set where it is unwrapped"
)]

pub mod auto_scroll;
pub mod dock;
mod kit_glue;
pub mod resizable;
pub mod scroll;
pub mod selection;
pub mod table;
pub mod text_boundary;
pub mod touch_selection;
pub mod virtual_list;

pub use kit_glue::{
    AxisExt, ElementExt, InteractiveElementExt, Placement, StyledExt, TestSupportExt, h_flex,
    v_flex,
};
pub use resizable::PANEL_MIN_SIZE;
