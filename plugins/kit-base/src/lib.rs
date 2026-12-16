//! The part of GPUI Kit's base crate under its data table: [`virtual_list`] (rows or columns of different sizes, only the
//! visible ones drawn) and the unstyled [`table`] parts. Ported near-verbatim (docs/kit-base.md).

#![allow(
    clippy::type_complexity,
    clippy::needless_borrow,
    clippy::let_and_return,
    clippy::new_without_default,
    clippy::wrong_self_convention,
    clippy::unwrap_or_default,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]
#![allow(
    clippy::unwrap_used,
    reason = "`VirtualList` has its id from `virtual_list(id, ..)`, so the element's global id is always set where it is unwrapped"
)]

mod kit_glue;
pub mod table;
pub mod virtual_list;

pub use kit_glue::{AxisExt, InteractiveElementExt, StyledExt, TestSupportExt};
