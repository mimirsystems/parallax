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
    clippy::should_implement_trait,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

#[path = "support/actions.rs"]
pub(crate) mod actions;
#[path = "support/auto_scroll.rs"]
mod auto_scroll;
mod beyond_window;
pub mod editor_view;
pub mod highlighter;
mod index_path;
pub mod input;
mod kit_glue;
mod list;
mod menu;
#[path = "support/text_boundary.rs"]
pub(crate) mod text_boundary;
mod touch_overlay;
#[path = "support/touch_selection.rs"]
pub(crate) mod touch_selection;
mod ui_glue;

pub(crate) use auto_scroll::AutoScroll;

pub(crate) use kit_glue::*;
pub use kit_glue::{NumberStep, ScrollbarPlacement, Side, StepAction};
pub(crate) use kit_glue::{overscroll, scroll_bounce, state_style};
pub(crate) use list::{ListDelegate, ListState};
pub(crate) use parallax::widgets::{Placement, Positioner};
pub(crate) use touch_selection::{SelectionEdge, TouchHandle, TouchSelectionSnapshot};
pub(crate) use ui_glue::*;
pub(crate) use ui_glue::{button, label, native_menu, root, scroll, skeleton, spinner, text};

/// Binds the editor's keys: call once at start-up, with the rest of the widgets' `init`.
pub fn init(cx: &mut parallax::gpui::App) {
    input::init(cx);
    editor_view::init(cx);
    list::init(cx);
}

/// The highlighter an editor takes with [`input::InputState::ensure_highlighter_factory`]: tree-sitter for the languages
/// whose grammar feature is on, `syntect` with that feature, else plain text.
pub fn highlighter_factory() -> input::InputHighlighterFactory {
    highlighter::input_highlighter_factory()
}

/// GPUI Kit's `t!`: the editor's own text (one table per language, in `parallax::widgets::i18n`).
macro_rules! t {
    ($key:literal) => {
        crate::ui_text($key)
    };
}
pub(crate) use t;

/// The text of a GPUI Kit key, in the app's language: one row of the widgets' text table each.
pub(crate) fn ui_text(key: &str) -> parallax::gpui::SharedString {
    use parallax::widgets::i18n::{Text, text};
    let row = match key {
        "Input.Clear" => Text::Clear,
        "Input.Cut" => Text::EditorCut,
        "Input.Copy" => Text::EditorCopy,
        "Input.Paste" => Text::EditorPaste,
        "Input.Select All" => Text::EditorSelectAll,
        "Input.Replace" => Text::EditorReplace,
        "Input.Replace All" => Text::EditorReplaceAll,
        "Input.Whole Word" => Text::EditorWholeWord,
        "Input.Go to Definition" => Text::EditorGoToDefinition,
        "Input.Show Code Actions" => Text::EditorShowCodeActions,
        "Input.Learn Spelling" => Text::EditorLearnSpelling,
        "Input.No Guesses Found" => Text::EditorNoGuessesFound,
        "Input.Show Password" => Text::EditorShowPassword,
        "Input.Hide Password" => Text::EditorHidePassword,
        "List.search_placeholder" => Text::EditorSearch,
        other => return other.to_string().into(),
    };
    text(row).into()
}
