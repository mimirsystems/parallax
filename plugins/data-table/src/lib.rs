//! A data table for a Parallax app, ported from GPUI Kit (docs/data-table.md).

#![allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::needless_range_loop,
    clippy::needless_borrow,
    clippy::new_without_default,
    clippy::redundant_static_lifetimes,
    clippy::question_mark,
    clippy::manual_is_multiple_of,
    clippy::len_zero,
    clippy::enum_variant_names,
    clippy::new_ret_no_self,
    dead_code,
    clippy::expect_used,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

mod column;
mod data_table;
mod delegate;

mod kit_glue;
mod loading;
mod state;
mod table;

pub use column::*;
pub use data_table::*;
pub use delegate::*;
pub use state::*;
pub use table::*;

/// Binds the table's keys: call once at start-up, with the rest of the widgets' `init`.
pub fn init(cx: &mut parallax::gpui::App) {
    data_table::init(cx);
}
