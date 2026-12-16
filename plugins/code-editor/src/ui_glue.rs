// The glue is Parallax's; `Size`, `Sizable` and the input sizes are ported from longbridge/gpui-kit crates/component/src/sizing.rs @ e226cb2 (Copyright 2024 - 2026 Longbridge, Apache-2.0).
//! What GPUI Kit's styled editor layer (`crates/component/src/input`, `list`) takes from the rest of its component crate,
//! mapped to Parallax's in one place so the ported files stay as GPUI Kit wrote them: sizes, icons, the button, the label,
//! the spinner, the popup surface, colour helpers, the context menu and the markdown view of a hover.

use parallax::gpui::{
    AnyElement, App, Deferred, Div, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, px,
};
use parallax::widgets::ControlSize;

pub use parallax::widgets::Disableable;
pub use parallax_kit_base::{ElementExt, StyledExt as LogicalStyledExt, h_flex, v_flex};

pub use crate::index_path::IndexPath;

/// An element that exposes controlled selected state (GPUI Kit's `Selectable`, crates/base/src/component_traits.rs), with
/// the secondary selection a right-clicked list row has.
pub trait Selectable: Sized {
    fn selected(self, selected: bool) -> Self;
    fn is_selected(&self) -> bool;

    fn secondary_selected(self, _: bool) -> Self {
        self
    }
}

/// A size for elements (GPUI Kit's `Size`). The padding and height of an input of each size are `Theme::code`'s rows.
#[derive(Clone, Default, Copy, PartialEq, Eq, Debug)]
#[allow(clippy::enum_variant_names, reason = "GPUI Kit's own name")]
pub enum Size {
    Size(Pixels),
    XSmall,
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// The theme's control size this size reads its input numbers from.
    fn control(&self) -> ControlSize {
        match self {
            Size::XSmall | Size::Small | Size::Size(_) => ControlSize::Small,
            Size::Medium => ControlSize::Medium,
            Size::Large => ControlSize::Large,
        }
    }

    /// The horizontal input padding.
    pub fn input_px(&self, cx: &App) -> Pixels {
        match self {
            Size::XSmall => cx.theme().code.input_padding_x(ControlSize::Small) / 2.,
            other => cx.theme().code.input_padding_x(other.control()),
        }
    }

    /// The vertical input padding.
    pub fn input_py(&self, cx: &App) -> Pixels {
        match self {
            Size::XSmall => px(0.),
            other => cx.theme().code.input_padding_y(other.control()),
        }
    }

    /// The height of an input.
    pub fn input_h(&self, cx: &App) -> Pixels {
        match self {
            Size::XSmall => cx.theme().code.input_height(ControlSize::Small) - px(4.),
            other => cx.theme().code.input_height(other.control()),
        }
    }
}

use parallax::widgets::ActiveTheme as _;

impl From<Pixels> for Size {
    fn from(size: Pixels) -> Self {
        Size::Size(size)
    }
}

/// An element with a [`Size`] (GPUI Kit's `Sizable`).
pub trait Sizable: Sized {
    fn with_size(self, size: impl Into<Size>) -> Self;

    fn xsmall(self) -> Self {
        self.with_size(Size::XSmall)
    }

    fn small(self) -> Self {
        self.with_size(Size::Small)
    }

    fn large(self) -> Self {
        self.with_size(Size::Large)
    }
}

/// GPUI Kit's `StyleSized`: the padding, height and text size of each [`Size`].
pub trait StyleSized<T: Styled>: Sized {
    fn input_text_size(self, size: Size) -> Self;
    fn input_size(self, size: Size, cx: &App) -> Self;
    fn input_px(self, size: Size, cx: &App) -> Self;
    fn input_py(self, size: Size, cx: &App) -> Self;
    fn input_h(self, size: Size, cx: &App) -> Self;
    fn list_size(self, size: Size, cx: &App) -> Self;
    fn list_px(self, size: Size, cx: &App) -> Self;
    fn list_py(self, size: Size, cx: &App) -> Self;
}

impl<T: Styled> StyleSized<T> for T {
    fn input_text_size(self, size: Size) -> Self {
        match size {
            Size::XSmall => self.text_xs(),
            Size::Small => self.text_sm(),
            Size::Medium => self.text_base(),
            Size::Large => self.text_lg(),
            Size::Size(size) => self.text_size(size * 0.875),
        }
    }

    fn input_size(self, size: Size, cx: &App) -> Self {
        self.input_px(size, cx).input_py(size, cx).input_h(size, cx)
    }

    fn input_px(self, size: Size, cx: &App) -> Self {
        self.px(size.input_px(cx))
    }

    fn input_py(self, size: Size, cx: &App) -> Self {
        self.py(size.input_py(cx))
    }

    fn input_h(self, size: Size, cx: &App) -> Self {
        self.h(size.input_h(cx))
    }

    fn list_size(self, size: Size, cx: &App) -> Self {
        self.list_px(size, cx)
            .list_py(size, cx)
            .input_text_size(size)
    }

    fn list_px(self, size: Size, cx: &App) -> Self {
        self.px(size.input_px(cx) + px(1.) - DROPDOWN_LIST_PADDING)
    }

    fn list_py(self, size: Size, cx: &App) -> Self {
        self.py(size.input_py(cx))
    }
}

/// The inset between an input's dropdown popup and its list rows.
pub(crate) const DROPDOWN_LIST_PADDING: Pixels = px(4.);

/// The icons the editor's layer draws: the theme's icon set, by Lucide name.
#[derive(Clone, Copy)]
pub enum IconName {
    CaseSensitive,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Close,
    Eye,
    EyeOff,
    Inbox,
    Replace,
    Search,
    WholeWord,
}

/// An icon's size: a control size's icon in the theme, or an exact length.
#[derive(Clone, Copy)]
enum IconSize {
    Control(parallax::widgets::ControlSize),
    Fixed(Pixels),
}

/// GPUI Kit's `Icon`: the theme's icon of a name, which takes sizes as GPUI Kit's does.
#[derive(Clone, IntoElement)]
pub struct Icon {
    name: IconName,
    size: IconSize,
    color: Option<Hsla>,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Icon {
            name,
            size: IconSize::Control(parallax::widgets::ControlSize::Medium),
            color: None,
        }
    }

    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = IconSize::Fixed(size.into());
        self
    }

    pub fn size_12(self) -> Self {
        self.size(px(48.))
    }

    pub fn size_3(self) -> Self {
        self.size(px(12.))
    }

    pub fn text_color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl From<IconName> for Icon {
    fn from(name: IconName) -> Self {
        Icon::new(name)
    }
}

impl Sizable for Icon {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        // The icon of the control size that is nearest: the theme's, not a fixed pixel count.
        self.size = match size.into() {
            Size::XSmall | Size::Small => IconSize::Control(parallax::widgets::ControlSize::Small),
            Size::Medium => IconSize::Control(parallax::widgets::ControlSize::Medium),
            Size::Large => IconSize::Control(parallax::widgets::ControlSize::Large),
            Size::Size(size) => IconSize::Fixed(size),
        };
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let icon = parallax::icons::icon(match self.name {
            IconName::CaseSensitive => "case-sensitive",
            IconName::ChevronDown => "chevron-down",
            IconName::ChevronLeft => "chevron-left",
            IconName::ChevronRight => "chevron-right",
            IconName::Close => "x",
            IconName::Eye => "eye",
            IconName::EyeOff => "eye-off",
            IconName::Inbox => "inbox",
            IconName::Replace => "replace",
            IconName::Search => "search",
            IconName::WholeWord => "whole-word",
        });
        let size = match self.size {
            IconSize::Control(control) => cx.theme().size.control(control).icon_size,
            IconSize::Fixed(size) => size,
        };
        icon.size(size)
            .color(self.color.unwrap_or(cx.theme().colors.foreground))
    }
}

/// GPUI Kit's `ElementExt` lives in kit base; this is its `Colorize`, the three calls the editor makes.
pub trait Colorize {
    fn opacity(&self, opacity: f32) -> Hsla;
    fn mix_oklab(&self, other: Hsla, factor: f32) -> Hsla;
}

impl Colorize for Hsla {
    fn opacity(&self, opacity: f32) -> Hsla {
        Hsla {
            a: self.a * opacity.clamp(0., 1.),
            ..*self
        }
    }

    fn mix_oklab(&self, other: Hsla, factor: f32) -> Hsla {
        let mix = |a: f32, b: f32| a + (b - a) * factor;
        let (this, that) = (
            parallax::gpui::Rgba::from(*self),
            parallax::gpui::Rgba::from(other),
        );
        Hsla::from(parallax::gpui::Rgba {
            r: mix(this.r, that.r),
            g: mix(this.g, that.g),
            b: mix(this.b, that.b),
            a: mix(this.a, that.a),
        })
    }
}

/// GPUI Kit's `ThemeStyled`: the surfaces and rings the theme draws.
pub trait ThemeStyled: Styled + Sized {
    /// The one surface every popup shares.
    fn popover_style(self, cx: &App) -> Self {
        let theme = cx.theme();
        self.bg(theme.colors.surface)
            .text_color(theme.colors.surface_foreground)
            .border_1()
            .border_color(theme.colors.border)
            .rounded(theme.radius.md)
            .shadow_md()
    }

    /// The theme's focus ring on the element's border.
    fn focus_ring_style(self, _: &Window, cx: &App) -> Self {
        let theme = cx.theme();
        self.border(theme.size.focus_ring_width)
            .border_color(theme.colors.ring)
    }
}

impl<T: Styled> ThemeStyled for T {}

/// GPUI Kit's `beyond_window` module's trait (`crate::beyond_window`), also the popups' `Deferred`.
pub(crate) type DeferredLayer = Deferred;

/// GPUI Kit's `Button`, on the theme's: the builder the editor calls, mapped onto `parallax::widgets::Button`.
pub mod button {
    use super::*;
    use parallax::widgets::{Button as ThemedButton, ButtonVariant};

    /// How round a button's corners are.
    #[derive(Clone, Copy)]
    pub enum ButtonRounded {
        Small,
    }

    pub trait ButtonVariants: Sized {
        fn ghost(self) -> Self;
        fn text(self) -> Self;
    }

    pub struct Button {
        inner: ThemedButton,
        size: Size,
    }

    impl Button {
        pub fn new(id: impl Into<ElementId>) -> Self {
            Button {
                inner: ThemedButton::new(id),
                size: Size::Medium,
            }
        }

        pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
            self.inner = self.inner.icon(icon.into());
            self
        }

        pub fn label(mut self, label: impl Into<SharedString>) -> Self {
            self.inner = self.inner.label(label);
            self
        }

        /// The tooltip's text is what a screen reader says of an icon.
        pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
            self.inner = self.inner.accessibility_label(text);
            self
        }

        pub fn accessibility_label(mut self, text: impl Into<SharedString>) -> Self {
            self.inner = self.inner.accessibility_label(text);
            self
        }

        pub fn toggled(mut self, toggled: bool) -> Self {
            self.inner = self.inner.toggled(toggled);
            self
        }

        pub fn tab_stop(mut self, tab_stop: bool) -> Self {
            self.inner = self.inner.tab_stop(tab_stop);
            self
        }

        pub fn compact(self) -> Self {
            self
        }

        pub fn rounded(self, _: ButtonRounded) -> Self {
            self
        }

        pub fn size(self, _: Pixels) -> Self {
            self
        }

        pub fn on_click(
            mut self,
            handler: impl Fn(&parallax::gpui::ClickEvent, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.inner = self.inner.on_click(handler);
            self
        }
    }

    impl ButtonVariants for Button {
        fn ghost(mut self) -> Self {
            self.inner = self.inner.variant(ButtonVariant::Ghost);
            self
        }

        fn text(self) -> Self {
            self.ghost()
        }
    }

    impl Sizable for Button {
        fn with_size(mut self, size: impl Into<Size>) -> Self {
            let size = size.into();
            self.size = size;
            self.inner = self.inner.size(match size {
                Size::XSmall | Size::Small | Size::Size(_) => ControlSize::Small,
                Size::Medium => ControlSize::Medium,
                Size::Large => ControlSize::Large,
            });
            self
        }
    }

    impl Selectable for Button {
        fn selected(mut self, selected: bool) -> Self {
            self.inner = self.inner.selected(selected);
            self
        }

        fn is_selected(&self) -> bool {
            parallax::widgets::Selectable::is_selected(&self.inner)
        }
    }

    impl Disableable for Button {
        fn disabled(mut self, disabled: bool) -> Self {
            self.inner = self.inner.disabled(disabled);
            self
        }
    }

    impl IntoElement for Button {
        type Element = <ThemedButton as IntoElement>::Element;

        fn into_element(self) -> Self::Element {
            self.inner.into_element()
        }
    }
}

/// GPUI Kit's `Label`: a line of text that takes styles.
pub mod label {
    use super::*;

    #[derive(IntoElement)]
    pub struct Label {
        base: Div,
        text: SharedString,
    }

    impl Label {
        pub fn new(text: impl Into<SharedString>) -> Self {
            Label {
                base: div(),
                text: text.into(),
            }
        }
    }

    impl Styled for Label {
        fn style(&mut self) -> &mut StyleRefinement {
            self.base.style()
        }
    }

    impl RenderOnce for Label {
        fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
            self.base.child(self.text)
        }
    }
}

/// GPUI Kit's `Spinner`, on the theme's.
pub mod spinner {
    use super::*;

    pub struct Spinner {
        color: Option<Hsla>,
    }

    impl Spinner {
        pub fn new() -> Self {
            Spinner { color: None }
        }

        pub fn color(mut self, color: Hsla) -> Self {
            self.color = Some(color);
            self
        }
    }

    impl IntoElement for Spinner {
        type Element = <parallax::widgets::spinner::Spinner as IntoElement>::Element;

        fn into_element(self) -> Self::Element {
            parallax::widgets::spinner::Spinner::new("input-spinner").into_element()
        }
    }
}

pub use parallax::widgets::{LayoutDirection, POPUP_PRIORITY};

/// GPUI Kit's `FocusableExt`: whether an element draws the theme's focus ring.
pub trait FocusableExt: Sized {
    fn focus_ring(self, enabled: bool) -> Self;
    fn is_focus_ring_enabled(&self) -> bool;
}

/// GPUI Kit's `ListSettings` (crates/base/src/list_settings.rs): whether list items use the active highlight by default.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ListSettings {
    pub active_highlight: bool,
}

impl Default for ListSettings {
    fn default() -> Self {
        Self {
            active_highlight: true,
        }
    }
}

/// GPUI Kit's `Skeleton`, on the theme's muted colour.
pub mod skeleton {
    use super::*;

    #[derive(IntoElement)]
    pub struct Skeleton {
        base: Div,
        secondary: bool,
    }

    impl Skeleton {
        pub fn new() -> Self {
            Skeleton {
                base: div().rounded_md(),
                secondary: false,
            }
        }

        pub fn secondary(mut self) -> Self {
            self.secondary = true;
            self
        }
    }

    impl Styled for Skeleton {
        fn style(&mut self) -> &mut StyleRefinement {
            self.base.style()
        }
    }

    impl RenderOnce for Skeleton {
        fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
            let muted = cx.theme().colors.muted;
            self.base.bg(if self.secondary {
                muted.opacity(0.5)
            } else {
                muted
            })
        }
    }
}

/// GPUI Kit's `scroll::ScrollableElement`: a scrolling element. The scrollbar is the fork's own on every scroll area.
pub mod scroll {
    use super::*;
    use parallax::gpui::{Stateful, StatefulInteractiveElement as _};

    pub trait ScrollableElement: Sized {
        fn overflow_y_scrollbar(self) -> Stateful<Div>;
    }

    impl ScrollableElement for Div {
        fn overflow_y_scrollbar(self) -> Stateful<Div> {
            self.id("scrollable").overflow_y_scroll()
        }
    }
}

/// GPUI Kit's `NativeMenu`, which the engine's context-menu hook hands over as the model in `crate::input`. We draw it
/// with `parallax-widgets`' in-app [`ContextMenu`](parallax::widgets::ContextMenu) around the editor (docs/code-editor.md),
/// so `into_items` turns the model into its rows and `show` has nothing left to do.
pub mod native_menu {
    use super::*;
    use parallax::gpui::Point;
    use parallax::widgets::MenuItem;

    pub use crate::input::{NativeMenu, NativeMenuItem};

    impl NativeMenu {
        /// The in-app menu's rows for this model.
        pub fn into_items(self) -> Vec<MenuItem> {
            self.items
                .into_iter()
                .map(|item| match item {
                    NativeMenuItem::Separator => MenuItem::separator(),
                    NativeMenuItem::Action {
                        label,
                        disabled,
                        action,
                    } => MenuItem::new(label).disabled(disabled).action(action),
                })
                .collect()
        }

        /// The editor's `ContextMenu` opens itself on the right click, so the engine's hook draws nothing.
        pub fn show(self, _: Point<Pixels>, _: &mut Window, _: &mut App) {}
    }
}

/// GPUI Kit's `WindowState`: which input holds focus in a window, for [`crate::editor_view::AnyInputState`].
pub mod root {
    use super::*;
    use parallax::gpui::{Global, WindowId};
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct WindowState {
        pub focused_input: Option<crate::editor_view::AnyInputState>,
    }

    #[derive(Default)]
    struct Windows(HashMap<WindowId, WindowState>);

    impl Global for Windows {}

    impl WindowState {
        pub fn try_read<'a>(window: &Window, cx: &'a App) -> Option<&'a WindowState> {
            cx.try_global::<Windows>()?
                .0
                .get(&window.window_handle().window_id())
        }

        pub fn try_update<R>(
            window: &Window,
            cx: &mut App,
            update: impl FnOnce(&mut WindowState, &mut Window, &mut App) -> R,
        ) -> Option<R> {
            // The state leaves the global while `update` runs, so it may use the app.
            let id = window.window_handle().window_id();
            let mut state = cx
                .default_global::<Windows>()
                .0
                .remove(&id)
                .unwrap_or_default();
            let handle = window.window_handle();
            let result = handle
                .update(cx, |_, window, cx| update(&mut state, window, cx))
                .ok();
            cx.default_global::<Windows>().0.insert(id, state);
            result
        }
    }
}

/// GPUI Kit's `text::TextView`, for a hover's Markdown: `parallax-rich-text`'s.
pub mod text {
    pub use parallax_rich_text::{TextView, TextViewStyle};
}

/// GPUI Kit's `LogicalStyledExt::pe`: padding at the end of the line, which is the left in a right-to-left layout.
pub trait LogicalPadding: Styled + Sized {
    fn pe(self, length: impl Into<parallax::gpui::DefiniteLength>, cx: &App) -> Self {
        let length: parallax::gpui::DefiniteLength = length.into();
        if LayoutDirection::global(cx).is_rtl() {
            self.pl(length)
        } else {
            self.pr(length)
        }
    }
}

impl<T: Styled> LogicalPadding for T {}
