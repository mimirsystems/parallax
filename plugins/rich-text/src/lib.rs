//! Rich text. See docs/rich-text.md.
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
    clippy::needless_return,
    clippy::question_mark,
    clippy::len_zero,
    clippy::assign_op_pattern,
    clippy::clone_on_copy,
    clippy::collapsible_match,
    clippy::doc_lazy_continuation,
    clippy::enum_variant_names,
    clippy::field_reassign_with_default,
    clippy::into_iter_on_ref,
    clippy::let_and_return,
    clippy::manual_is_multiple_of,
    clippy::new_ret_no_self,
    clippy::ptr_arg,
    clippy::redundant_field_names,
    clippy::redundant_static_lifetimes,
    clippy::single_match,
    clippy::unnecessary_map_or,
    clippy::unneeded_struct_pattern,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

pub mod a11y_text;
mod component;
mod kit_glue;
pub mod text;
mod text_selection;

pub use kit_glue::input as actions;
pub(crate) use kit_glue::*;
/// The actions the text view binds (copy, select all), which the diff viewer binds too.
pub use kit_glue::{KeepTextSelectionExt, Typography, typography};
pub use text_selection::*;

pub use component::*;

/// Binds the rich text's keys: call once at start-up, with the rest of the widgets' `init`.
pub fn init(cx: &mut parallax::gpui::App) {
    GlobalState::init(cx);
    text::init(cx);
}
