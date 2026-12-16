// Ported from longbridge/gpui-kit crates/base/src/input/base/change.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: names, theme and scrolling read through `kit_glue` (docs/code-editor.md); tests left out.
use std::fmt::Debug;

use crate::input::Selection;

/// One text replacement, in the coordinates of the document as it stood
/// immediately before the replacement was applied.
#[derive(Debug, PartialEq, Clone)]
pub(super) struct Change {
    pub(super) token_delta: Option<Box<super::inline_tokens::TokenDelta>>,
    pub(crate) old_range: Selection,
    pub(crate) old_text: String,
    pub(crate) new_range: Selection,
    pub(crate) new_text: String,
}

impl Change {
    pub(super) fn new(
        old_range: impl Into<Selection>,
        old_text: &str,
        new_range: impl Into<Selection>,
        new_text: &str,
    ) -> Self {
        Self {
            token_delta: None,
            old_range: old_range.into(),
            old_text: old_text.to_string(),
            new_range: new_range.into(),
            new_text: new_text.to_string(),
        }
    }

    /// The same change as it would read after `delta` bytes were inserted
    /// (positive) or removed (negative) ahead of it.
    pub(super) fn shifted(&self, delta: isize) -> Self {
        let shift = |offset: usize| (offset as isize + delta).max(0) as usize;
        Self {
            token_delta: self.token_delta.clone(),
            old_range: (shift(self.old_range.start)..shift(self.old_range.end)).into(),
            old_text: self.old_text.clone(),
            new_range: (shift(self.new_range.start)..shift(self.new_range.end)).into(),
            new_text: self.new_text.clone(),
        }
    }
}
