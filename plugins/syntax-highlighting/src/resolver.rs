// Ported from longbridge/gpui-kit crates/base/src/input/editor/highlighting.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: only `HighlightStyleResolver`, moved here so the highlighter and the editor share it.
use parallax::gpui::HighlightStyle;

/// Resolves semantic highlight names into renderable GPUI styles.
///
/// Base deliberately knows nothing about a concrete syntax theme. UI crates and
/// applications can provide any resolver, independently of their parser.
pub trait HighlightStyleResolver: Send + Sync {
    fn style(&self, name: &str) -> Option<HighlightStyle>;

    /// Whether this resolver says nothing, so the editor's style fills in the theme's syntax styles.
    fn is_unset(&self) -> bool {
        false
    }
}
