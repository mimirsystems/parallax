// The glue is Parallax's.
//! What GPUI Kit's diff viewer takes from the rest of its base and component crates, mapped to Parallax's in one place so the
//! ported files stay as GPUI Kit wrote them (docs/diff-viewer.md): our colour roles, scrollbar, buttons, icons and text table.

use parallax::gpui::{
    App, ElementId, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Window, px,
};

pub use parallax::widgets::{ActiveTheme, ScrollbarHandle, ScrollbarMode};
pub use parallax_kit_base::scroll::{ScrollBounce, ScrollableMask, Scrollbar};
pub use parallax_kit_base::{ElementExt, StyledExt, TestSupportExt, h_flex, v_flex};
pub use parallax_rich_text::{
    KeepTextSelectionExt, TextSelection, TextSelectionContentKey, TextSelectionEvent,
    TextSelectionHandle, TextSelectionRegistration, TextSelectionRun,
};
pub use parallax_syntax_highlighting as highlighter;
pub use parallax_syntax_highlighting::HighlightStyleResolver;
pub use ropey::Rope;

/// The text-observation hook of GPUI Kit's test kit: the element itself.
pub trait TestTextExt: IntoElement + Sized {
    fn test_text(self, _: impl Into<SharedString>) -> Self {
        self
    }
}

impl<E: IntoElement> TestTextExt for E {}

/// The input module's two actions, which the text view binds as well.
pub mod input {
    pub use parallax_rich_text::actions::{Copy, SelectAll};
}

/// A size for elements (GPUI Kit's `Size`).
#[derive(Clone, Default, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    XSmall,
    Small,
    #[default]
    Medium,
    Large,
}

/// An element with a [`Size`] (GPUI Kit's `Sizable`).
pub trait Sizable: Sized {
    fn with_size(self, size: impl Into<Size>) -> Self;

    fn xsmall(self) -> Self {
        self.with_size(Size::XSmall)
    }
}

/// The icons the diff viewer draws: the theme's icon set, by Lucide name.
#[derive(Clone, Copy)]
pub enum IconName {
    ArrowDown,
    ArrowUp,
    ChevronDown,
    ChevronRight,
    ChevronsUpDown,
    Plus,
}

/// GPUI Kit's `Icon`: the theme's icon of a name.
#[derive(Clone, IntoElement)]
pub struct Icon {
    name: IconName,
    size: parallax::widgets::ControlSize,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Icon {
            name,
            size: parallax::widgets::ControlSize::Medium,
        }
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
            Size::XSmall | Size::Small => parallax::widgets::ControlSize::Small,
            Size::Medium => parallax::widgets::ControlSize::Medium,
            Size::Large => parallax::widgets::ControlSize::Large,
        };
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        parallax::icons::icon(match self.name {
            IconName::ArrowDown => "arrow-down",
            IconName::ArrowUp => "arrow-up",
            IconName::ChevronDown => "chevron-down",
            IconName::ChevronRight => "chevron-right",
            IconName::ChevronsUpDown => "chevrons-up-down",
            IconName::Plus => "plus",
        })
        .size(cx.theme().size.control(self.size).icon_size)
        .color(cx.theme().colors.foreground)
    }
}

pub mod button {
    use super::*;
    use parallax::widgets::{Button as ThemedButton, ButtonVariant, ControlSize};

    pub trait ButtonVariants: Sized {
        fn ghost(self) -> Self;
    }

    /// GPUI Kit's `Button`, over ours: the calls the diff viewer makes.
    #[derive(IntoElement)]
    pub struct Button {
        inner: ThemedButton,
    }

    impl Button {
        pub fn new(id: impl Into<ElementId>) -> Self {
            Button {
                inner: ThemedButton::new(id),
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

        pub fn accessibility_label(mut self, text: impl Into<SharedString>) -> Self {
            self.inner = self.inner.accessibility_label(text);
            self
        }

        pub fn on_click(
            mut self,
            handler: impl Fn(&parallax::gpui::ClickEvent, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.inner = self.inner.on_click(handler);
            self
        }

        /// Ours sizes to its content.
        pub fn w_auto(self) -> Self {
            self
        }

        /// Ours takes the colour from its variant.
        pub fn text_color(self, _: Hsla) -> Self {
            self
        }
    }

    impl ButtonVariants for Button {
        fn ghost(mut self) -> Self {
            self.inner = self.inner.variant(ButtonVariant::Ghost);
            self
        }
    }

    impl Sizable for Button {
        fn with_size(mut self, _: impl Into<Size>) -> Self {
            self.inner = self.inner.size(ControlSize::Small);
            self
        }
    }

    impl RenderOnce for Button {
        fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
            self.inner
        }
    }
}

/// GPUI Kit's `t!` for the viewer's keys: one row of the widgets' text table each, with `{name}` style arguments filled in.
macro_rules! t {
    ($key:expr $(, $arg:ident = $value:expr)* $(,)?) => {{
        #[allow(unused_mut)]
        let mut text: String = $crate::ui_text($key);
        $( text = text.replace(concat!("{", stringify!($arg), "}"), &$value.to_string()); )*
        ::std::borrow::Cow::<'static, str>::Owned(text)
    }};
}
pub(crate) use t;

/// GPUI Kit's `A11yDisabledExt::track_control_focus`: the focus handle tracked, the node not disabled.
pub trait TrackControlFocus: parallax::gpui::InteractiveElement + Sized {
    fn track_control_focus(self, focus: &parallax::gpui::FocusHandle) -> Self::Output
    where
        Self: A11yDisabledExt,
    {
        self.track_focus(focus).a11y_disabled(false)
    }
}

impl<T: parallax::gpui::InteractiveElement> TrackControlFocus for T {}
pub use parallax::widgets::A11yDisabledExt;

/// `font_medium`: the medium weight.
pub trait FontMedium: parallax::gpui::Styled + Sized {
    fn font_medium(self) -> Self {
        self.font_weight(parallax::gpui::FontWeight::MEDIUM)
    }
}

impl<T: parallax::gpui::Styled> FontMedium for T {}

/// The colour roles of our theme under the names GPUI Kit's `Theme` fields had.
pub(crate) mod colors {
    use super::*;

    pub(crate) fn success(cx: &App) -> Hsla {
        cx.theme().feedback.status.success.fill
    }
    pub(crate) fn info(cx: &App) -> Hsla {
        cx.theme().feedback.status.info.fill
    }
    pub(crate) fn warning(cx: &App) -> Hsla {
        cx.theme().feedback.status.warning.fill
    }
    pub(crate) fn danger(cx: &App) -> Hsla {
        cx.theme().feedback.status.danger.fill
    }
}
