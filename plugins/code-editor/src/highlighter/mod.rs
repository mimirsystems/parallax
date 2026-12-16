// Ported from longbridge/gpui-kit crates/component/src/highlighter/mod.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: the highlighter itself is `parallax-syntax-highlighting`; this keeps the editor's adapters over it
// (docs/code-editor.md); tests left out.
pub use crate::input::{
    Diagnostic, DiagnosticEntry, DiagnosticRelatedInformation, DiagnosticSet, DiagnosticSeverity,
    DiagnosticSummary, DiagnosticTag, RelatedInformation,
};
pub use parallax_syntax_highlighting::*;

mod diagnostic_styles;
pub(crate) use diagnostic_styles::*;

#[cfg(grammars)]
mod input_adapter;
#[cfg(grammars)]
pub(crate) use input_adapter::input_highlighter_factory;

// The lighter highlighter, used when tree-sitter is not enabled.
#[cfg(all(feature = "syntect", not(grammars)))]
mod syntect_adapter;
#[cfg(all(feature = "syntect", not(grammars)))]
pub(crate) use syntect_adapter::input_highlighter_factory;

#[cfg(not(any(grammars, feature = "syntect")))]
pub(crate) fn input_highlighter_factory() -> crate::input::InputHighlighterFactory {
    std::rc::Rc::new(|_| None)
}
