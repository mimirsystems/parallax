// Ported from longbridge/gpui-kit crates/component/src/input/popovers/mod.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui::` is `parallax::gpui::`, theme reads through `ui_glue` and `kit_glue` (docs/code-editor.md); tests stay beside the code, unbuilt.
mod caret_anchored;
mod code_action_menu;
mod completion_menu;
mod diagnostic_popover;
mod hover_popover;

pub(crate) use caret_anchored::*;
pub(crate) use code_action_menu::*;
pub(crate) use completion_menu::*;
pub(crate) use diagnostic_popover::*;
pub(crate) use hover_popover::*;

use parallax::gpui::{
    App, Div, ElementId, InteractiveElement as _, SharedString, Stateful, StyleRefinement,
    Styled as _, Window, div, rems,
};

use crate::text::{TextView, TextViewStyle};
use crate::{ActiveTheme, ThemeStyled as _};

pub(super) fn render_markdown(
    id: impl Into<ElementId>,
    markdown: impl Into<SharedString>,
    _: &mut Window,
    cx: &mut App,
) -> TextView {
    TextView::markdown(id, markdown)
        .style(
            TextViewStyle::default()
                .paragraph_gap(rems(0.5))
                .heading_font_size(|level, rem_size| match level {
                    1..=3 => rem_size * 1,
                    4 => rem_size * 0.9,
                    _ => rem_size * 0.8,
                })
                .code_block(
                    StyleRefinement::default()
                        .bg(parallax::gpui::transparent_black())
                        .p_0()
                        .border_0()
                        .rounded_none()
                        .text_size(rems(0.75)),
                ),
        )
        // A hover is already one contextual card. Keep fenced signatures
        // highlighted, but omit the repeated per-block language/action header.
        .code_block_actions(|_, _, _| parallax::gpui::Empty)
        .on_link_click(|destination, event, _, cx| {
            // Empty/unresolved Markdown references are not URLs. In particular,
            // NSURL accepts an empty relative URL which Launch Services rejects.
            let activate = match event {
                parallax::gpui::ClickEvent::Mouse(click) => matches!(
                    click.up.button,
                    parallax::gpui::MouseButton::Left | parallax::gpui::MouseButton::Middle
                ),
                parallax::gpui::ClickEvent::Keyboard(_) => true,
                parallax::gpui::ClickEvent::Touch(click) => !click.long_press,
            };
            if activate
                && (destination.starts_with("https://") || destination.starts_with("http://"))
            {
                cx.open_url(destination);
            }
        })
        .selectable(true)
}

pub(super) fn editor_popover(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .occlude()
        .popover_style(cx)
        .text_xs()
        .p_1()
}
