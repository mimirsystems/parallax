//! A command palette: a search field over a filtered list of commands, with
//! groups, Action keybinding hints and keyboard navigation.
//!
//! [`Command`] owns the entries and rendering policy; [`CommandState`] holds
//! interaction state such as the query, focus, selection, and scrolling.
#![allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::needless_borrow,
    clippy::new_without_default,
    clippy::expect_used,
    clippy::unwrap_used,
    dead_code,
    unused_variables,
    clippy::match_like_matches_macro,
    clippy::new_ret_no_self,
    clippy::field_reassign_with_default,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

#[allow(clippy::module_inception)]
mod command;
mod highlight;
mod index_path;
mod item;
mod kit_glue;
mod state;

pub use command::Command;
pub use index_path::IndexPath;
pub use item::{CommandEntry, CommandGroup, CommandItem};
pub use state::CommandState;

/// Binds the palette's keys: call once at start-up, with the rest of the widgets' `init`.
pub fn init(cx: &mut parallax::gpui::App) {
    state::init(cx);
}
