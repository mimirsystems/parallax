// Ported from longbridge/gpui-kit crates/component/src/input/token.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui::` is `parallax::gpui::`, theme reads through `ui_glue` and `kit_glue` (docs/code-editor.md); tests stay beside the code, unbuilt.
use super::InlineTokenContext;
use crate::{ActiveTheme as _, Disableable, Icon, Selectable, StyledExt as _};
use parallax::gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

/// The element an [`InlineToken`](super::InlineToken) renders as by default. Editing
/// and activation belong to the input.
///
/// [`InputToken::label`] draws the same token outside an input, for example in
/// an editor built on `editor_host`. There, focus, opening the reference, a
/// tooltip and the accessible name belong to the element that contains it.
#[derive(IntoElement)]
pub struct InputToken {
    label: SharedString,
    selected: bool,
    disabled: bool,
    icon: Option<Icon>,
    style: StyleRefinement,
}
impl InputToken {
    /// The token an input renders for `context`: its label, selected and
    /// disabled state, line height and the width of the row.
    pub fn new(context: &InlineTokenContext) -> Self {
        Self::label(context.token().label().clone())
            .selected(context.is_selected())
            .disabled(context.is_disabled())
            .h(context.line_height())
            .max_w(context.available_width())
    }
    /// A token that shows `label` outside an input, drawn as an input draws its
    /// tokens. It is one line of the surrounding text tall and as wide as its
    /// label; `max_w` cuts the label short.
    ///
    /// When rendering multiple tokens outside an input, wrap each occurrence in
    /// an element with a unique ID to give its retained state a separate scope.
    pub fn label(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            selected: false,
            disabled: false,
            icon: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}
impl Selectable for InputToken {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}
impl Disableable for InputToken {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl Styled for InputToken {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for InputToken {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .id("input-token")
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .h(window.line_height())
            .rounded(cx.theme().radius.md)
            .border_1()
            .map(|this| {
                // The selection color is translucent as a fill; its opaque form
                // is the matching border.
                if self.selected {
                    this.bg(cx.theme().colors.selection)
                        .border_color(cx.theme().colors.selection.alpha(1.))
                } else {
                    this.bg(cx.theme().colors.muted)
                        .border_color(cx.theme().colors.border)
                }
            })
            .text_color(cx.theme().colors.foreground)
            .when(self.disabled, |this| this.opacity(0.5))
            .when_some(self.icon, |this, icon| {
                this.child(div().flex_shrink_0().child(icon.size_3()))
            })
            .child(div().min_w_0().text_ellipsis().child(self.label))
            .refine_style(&self.style)
    }
}
