// Ported from longbridge/gpui-kit crates/component/src/input/clear_button.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui::` is `parallax::gpui::`, theme reads through `ui_glue` and `kit_glue` (docs/code-editor.md); tests stay beside the code, unbuilt.
use crate::t;
use parallax::gpui::App;

use crate::{
    Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
};

#[inline]
pub(crate) fn clear_button(_: &App) -> Button {
    Button::new("clean")
        .icon(Icon::new(IconName::Close))
        // Icon-only: screen readers have nothing else to announce.
        .accessibility_label(t!("Input.Clear"))
        .text()
        .xsmall()
        .tab_stop(false)
}
