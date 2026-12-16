//! Syntax highlighting: tree-sitter grammars by feature, syntect, and the rope helpers they run on. See
//! docs/syntax-highlighting.md. Ported from GPUI Kit's highlighter (crates/component/src/highlighter) and the rope helpers of
//! its input (crates/base/src/input/base/rope_ext.rs).
#![allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::needless_borrow,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    dead_code,
    unused_variables,
    unused_imports,
    unreachable_pub,
    clippy::len_zero,
    clippy::should_implement_trait,
    clippy::manual_map,
    clippy::question_mark,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

mod language_name;
mod resolver;
mod rope_ext;
mod theme_glue;

pub use language_name::language_name;
pub use resolver::HighlightStyleResolver;
pub use rope_ext::*;
pub use theme_glue::*;

/// The lighter highlighter, used when tree-sitter is not enabled.
#[cfg(feature = "syntect")]
pub mod syntect_backend;

// Native implementation with full tree-sitter support
#[cfg(grammars)]
mod highlighter;
#[cfg(grammars)]
mod languages;
#[cfg(grammars)]
mod registry;

#[cfg(grammars)]
pub use highlighter::*;
#[cfg(grammars)]
pub use languages::*;
#[cfg(grammars)]
pub use registry::*;

// WASM stub implementation (no tree-sitter support or disabled)
#[cfg(not(grammars))]
mod wasm_stub;
#[cfg(not(grammars))]
pub use wasm_stub::*;
