//! A code editor. See docs/code-editor.md.
#![allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::needless_borrow,
    clippy::new_without_default,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    dead_code,
    unused_variables,
    unused_imports,
    unreachable_pub,
    clippy::module_inception,
    clippy::single_range_in_vec_init,
    clippy::needless_return,
    clippy::let_unit_value,
    clippy::field_reassign_with_default,
    clippy::question_mark,
    clippy::useless_conversion,
    clippy::ptr_arg,
    clippy::len_zero,
    clippy::unnecessary_mut_passed,
    clippy::wrong_self_convention,
    clippy::match_result_ok,
    clippy::manual_map,
    clippy::single_match,
    clippy::default_constructed_unit_structs,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

#[path = "support/actions.rs"]
pub(crate) mod actions;
#[path = "support/auto_scroll.rs"]
mod auto_scroll;
pub mod input;
mod kit_glue;
#[path = "support/text_boundary.rs"]
pub(crate) mod text_boundary;
#[path = "support/touch_selection.rs"]
pub(crate) mod touch_selection;

pub(crate) use auto_scroll::AutoScroll;

pub(crate) use kit_glue::*;
pub use kit_glue::{NumberStep, ScrollbarPlacement, Side, StepAction};
pub(crate) use kit_glue::{overscroll, scroll_bounce, state_style};
