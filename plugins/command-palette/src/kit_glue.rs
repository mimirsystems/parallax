//! What GPUI Kit's command palette takes from the rest of its component and base crates, mapped to Parallax's in one place:
//! its search field is our `TextField`, its icons the theme's, its key binding hint is the menus' shortcut text, its list the
//! kit base's `VirtualList` and its scrollbar the theme's.

use parallax::gpui::{
    AnyElement, App, Bounds, FocusHandle, IntoElement, Keystroke, ParentElement, Pixels, Styled,
    Window, canvas, div,
};
use parallax::widgets::ScrollbarHandle;

pub use parallax::widgets::ActiveTheme;
pub use parallax::widgets::text_field::TextField as InputState;
pub use parallax::widgets::text_field::TextFieldEvent as InputEvent;
pub use parallax_kit_base::virtual_list::{VirtualListScrollHandle, v_virtual_list};
pub use parallax_kit_base::{StyledExt as KitStyledExt, TestSupportExt};

/// An element that can be turned off (GPUI Kit's `Disableable`).
pub trait Disableable: Sized {
    fn disabled(self, disabled: bool) -> Self;
}

/// `h_flex`, `v_flex` and `refine_style` as GPUI Kit's `StyledExt` has them.
pub trait StyledExt: Styled + Sized {
    fn refine_style(self, style: &parallax::gpui::StyleRefinement) -> Self {
        KitStyledExt::refine_style(self, style)
    }

    fn h_flex(self) -> Self {
        self.flex().flex_row().items_center()
    }

    fn v_flex(self) -> Self {
        self.flex().flex_col()
    }

    fn font_medium(self) -> Self {
        self.font_weight(parallax::gpui::FontWeight::MEDIUM)
    }

    /// A row that runs right to left in a right-to-left layout.
    fn flex_row_dir(self, cx: &App) -> Self {
        if parallax::widgets::LayoutDirection::global(cx).is_rtl() {
            self.flex().flex_row_reverse()
        } else {
            self.flex().flex_row()
        }
    }
}

/// GPUI Kit's `ScrollBounce`, the overscroll bounce around a list: ours is the fork's (patch 0017), so it leaves the list as it is.
pub struct ScrollBounce;

impl ScrollBounce {
    pub fn new<E>(_: &'static str, _: &impl ScrollbarHandle, rows: E) -> KeptRows<E> {
        KeptRows(rows)
    }
}

/// The rows [`ScrollBounce`] was handed, unchanged.
pub struct KeptRows<E>(E);

impl<E> KeptRows<E> {
    pub fn enabled(self, _: bool) -> Self {
        self
    }
}

impl<E: IntoElement> IntoElement for KeptRows<E> {
    type Element = E::Element;

    fn into_element(self) -> Self::Element {
        self.0.into_element()
    }
}

impl<T: Styled> StyledExt for T {}

pub fn h_flex() -> parallax::gpui::Div {
    div().h_flex()
}

pub fn v_flex() -> parallax::gpui::Div {
    div().v_flex()
}

/// GPUI Kit's `ElementExt::on_prepaint`.
pub trait ElementExt: ParentElement + Sized {
    fn on_prepaint<F>(self, callback: F) -> Self
    where
        F: FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    {
        self.child(
            canvas(
                move |bounds, window, cx| callback(bounds, window, cx),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

impl<T: ParentElement> ElementExt for T {}

/// The icons the palette draws: the theme's icon set.
#[derive(Clone, Copy)]
pub enum IconName {
    Check,
    Search,
}

/// GPUI Kit's `Icon`, which is the theme's icon.
pub type Icon = parallax::icons::Icon;

/// GPUI Kit's `Icon::new(name)`.
pub fn icon(name: IconName) -> Icon {
    parallax::icons::icon(match name {
        IconName::Check => "check",
        IconName::Search => "search",
    })
}

/// GPUI Kit's `Scrollbar::vertical`, on the theme's scrollbar.
pub struct Scrollbar;

impl Scrollbar {
    pub fn vertical(handle: &(impl ScrollbarHandle + Clone)) -> parallax::widgets::Scrollbar {
        parallax::widgets::Scrollbar::new("command-scrollbar", handle)
    }
}

/// A key binding hint: the keystroke an action is bound to, shown as the menus show a shortcut.
#[derive(Clone)]
pub struct Kbd {
    keystroke: Keystroke,
    text: String,
}

impl Kbd {
    pub fn keystroke(&self) -> &Keystroke {
        &self.keystroke
    }

    fn of(binding: parallax::gpui::KeyBinding, cx: &App) -> Option<Self> {
        let keystroke = binding.keystrokes().first()?.clone().inner().clone();
        let text = parallax::widgets::menu::shortcut_text(
            &keystroke.modifiers,
            &keystroke.key,
            cx.platform_info().os,
        );
        Some(Kbd { keystroke, text })
    }

    /// The binding of `action` where it would be dispatched from `focus`.
    pub fn binding_for_action_in(
        action: &dyn parallax::gpui::Action,
        focus: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> Option<Self> {
        Self::of(
            window.highest_precedence_binding_for_action_in(action, focus)?,
            cx,
        )
    }

    /// The binding of `action` with no key context.
    pub fn binding_for_action(
        action: &dyn parallax::gpui::Action,
        window: &Window,
        cx: &App,
    ) -> Option<Self> {
        Self::of(
            window.highest_precedence_binding_for_action_in_context(
                action,
                parallax::gpui::KeyContext::default(),
            )?,
            cx,
        )
    }
}

impl IntoElement for Kbd {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        div().text_xs().child(self.text).into_any_element()
    }
}
