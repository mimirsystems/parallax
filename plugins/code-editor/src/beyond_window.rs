// Ported from longbridge/gpui-kit crates/component/src/beyond_window.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: only the default engine's branch (the fork's popups stay in their window); tests left out.
//! Popup layers that extend past their window.
//!
//! With GPUI Fast, a `deferred` layer can be shown beyond its window where the
//! platform can draw there; its input, focus and accessibility stay the
//! window's. The default engine cannot, and the layer stays in the window.

use parallax::gpui::{App, Bounds, Deferred, Pixels, Window};

/// Lets a popup layer extend past its window.
pub(crate) trait ExtendBeyondWindow {
    /// Shows the layer beyond its window where the engine and platform can
    /// and the application allows it, in the window elsewhere.
    fn extend_beyond_window(self, cx: &App) -> Self;
}

impl ExtendBeyondWindow for Deferred {
    fn extend_beyond_window(self, _: &App) -> Self {
        self
    }
}

/// While a layer shown beyond its window prepaints: the area it may be placed
/// in, in window coordinates. `None` for a layer in the window.
pub(crate) fn beyond_window_area(_: &Window) -> Option<Bounds<Pixels>> {
    None
}
