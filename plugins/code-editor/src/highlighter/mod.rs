// Ported from longbridge/gpui-kit crates/component/src/highlighter/mod.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: theme, status colours and grammar cfg read through `kit_glue` (docs/code-editor.md); tests left out.
mod language_name;
pub use crate::input::{
    Diagnostic, DiagnosticEntry, DiagnosticRelatedInformation, DiagnosticSet, DiagnosticSeverity,
    DiagnosticSummary, DiagnosticTag, RelatedInformation,
};
pub(crate) use language_name::language_name;

mod diagnostic_styles;
pub(crate) use diagnostic_styles::*;

#[cfg(grammars)]
mod input_adapter;
#[cfg(grammars)]
pub(crate) use input_adapter::input_highlighter_factory;

// The lighter highlighter, used when tree-sitter is not enabled.
#[cfg(all(feature = "syntect", not(grammars)))]
mod syntect_backend;
#[cfg(all(feature = "syntect", not(grammars)))]
pub(crate) use syntect_backend::{highlight_code, input_highlighter_factory};

#[cfg(not(any(grammars, feature = "syntect")))]
pub(crate) fn input_highlighter_factory() -> crate::input::InputHighlighterFactory {
    std::rc::Rc::new(|_| None)
}

// Native implementation with full tree-sitter support
#[cfg(grammars)]
mod highlighter;
#[cfg(grammars)]
mod languages;
#[cfg(grammars)]
mod registry;

#[cfg(grammars)]
pub(crate) use highlighter::parse_input_bytes;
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
