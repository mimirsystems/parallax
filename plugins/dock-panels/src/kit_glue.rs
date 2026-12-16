// The glue is Parallax's; `LogicalStyledExt` is ported from longbridge/gpui-kit crates/base/src/layout_direction.rs @ e226cb2 (Copyright 2024 - 2026 Longbridge, Apache-2.0).
//! What GPUI Kit's dock skin takes from the rest of its component and base crates, mapped to Parallax's in one place so the
//! ported files stay as GPUI Kit wrote them: its `Button`, `Tab`, `TabBar` and `PopupMenu` are thin builders over our
//! button, drop-down menu and `Theme::dock`; its logical (start and end) styling helpers, icon names and motion helpers are
//! here. Strings are the widgets' text table, colours and motion `Theme::dock` and `Theme::colors`.

use std::{rc::Rc, sync::Arc};

use parallax::gpui::{
    Action, Anchor, AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla,
    InteractiveElement, Interactivity, IntoElement, ParentElement, Pixels, Refineable, RenderOnce,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder, px,
};
use parallax::motion::{Motion, Spring, Transition};
use parallax::widgets::{
    ButtonPart, ButtonVariant, ControlSize, DropdownMenu, LayoutDirection, MenuBuilder, MenuItem,
    State, Tooltip,
};

pub use parallax::widgets::ActiveTheme;
pub use parallax::widgets::i18n::{Text, text};

/// A row (GPUI Kit's `h_flex`).
pub fn h_flex() -> Div {
    div().flex().flex_row().items_center()
}

// ---- Logical edges: GPUI Kit's `LogicalStyledExt`, as it wrote it (crates/base/src/layout_direction.rs @ e226cb2). ----

macro_rules! logical_edge {
    ($(#[$doc:meta])* $name:ident, $start:ident, $end:ident, $len:ty) => {
        $(#[$doc])*
        fn $name(self, length: impl Into<$len> + Clone, cx: &App) -> Self {
            if !LayoutDirection::global(cx).is_rtl() {
                self.$start(length)
            } else {
                self.$end(length)
            }
        }
    };
}

/// Styling helpers that follow [`LayoutDirection::global`]: `s` (start) is the left edge in LTR and the right edge in RTL,
/// `e` (end) the opposite.
pub trait LogicalStyledExt: Styled + Sized {
    logical_edge!(
        /// Padding on the start edge.
        ps,
        pl,
        pr,
        parallax::gpui::DefiniteLength
    );
    logical_edge!(
        /// Padding on the end edge.
        pe,
        pr,
        pl,
        parallax::gpui::DefiniteLength
    );
    logical_edge!(
        /// Margin on the start edge.
        ms,
        ml,
        mr,
        parallax::gpui::Length
    );
    logical_edge!(
        /// Margin on the end edge.
        me,
        mr,
        ml,
        parallax::gpui::Length
    );
    logical_edge!(
        /// Inset from the end edge of the positioned ancestor.
        inset_e,
        right,
        left,
        parallax::gpui::Length
    );

    /// Border width on the start edge.
    fn border_s(mut self, width: impl Into<parallax::gpui::AbsoluteLength>, cx: &App) -> Self {
        let width = Some(width.into());
        let widths = &mut self.style().border_widths;
        if !LayoutDirection::global(cx).is_rtl() {
            widths.left = width;
        } else {
            widths.right = width;
        }
        self
    }

    /// Border width on the end edge.
    fn border_e(mut self, width: impl Into<parallax::gpui::AbsoluteLength>, cx: &App) -> Self {
        let width = Some(width.into());
        let widths = &mut self.style().border_widths;
        if !LayoutDirection::global(cx).is_rtl() {
            widths.right = width;
        } else {
            widths.left = width;
        }
        self
    }

    /// Corner radius of both start corners.
    fn rounded_s(
        self,
        radius: impl Into<parallax::gpui::AbsoluteLength> + Clone,
        cx: &App,
    ) -> Self {
        if !LayoutDirection::global(cx).is_rtl() {
            self.rounded_l(radius)
        } else {
            self.rounded_r(radius)
        }
    }

    /// A horizontal flex row whose first child sits on the start edge.
    fn flex_row_dir(self, cx: &App) -> Self {
        if LayoutDirection::global(cx).is_rtl() {
            self.flex().flex_row_reverse()
        } else {
            self.flex().flex_row()
        }
    }
}

impl<T: Styled> LogicalStyledExt for T {}

// ---- Icons: the theme's, by the names GPUI Kit's dock asks for. ----

/// The icons the dock draws.
#[derive(Clone, Copy)]
pub enum IconName {
    Close,
    Ellipsis,
    Maximize,
    Minimize,
    PanelBottom,
    PanelBottomOpen,
    PanelLeft,
    PanelLeftOpen,
    PanelRight,
    PanelRightOpen,
}

impl IconName {
    fn element(self) -> parallax::icons::Icon {
        parallax::icons::icon(match self {
            IconName::Close => "x",
            IconName::Ellipsis => "ellipsis",
            IconName::Maximize => "maximize",
            IconName::Minimize => "minimize",
            IconName::PanelBottom => "panel-bottom",
            IconName::PanelBottomOpen => "panel-bottom-open",
            IconName::PanelLeft => "panel-left",
            IconName::PanelLeftOpen => "panel-left-open",
            IconName::PanelRight => "panel-right",
            IconName::PanelRightOpen => "panel-right-open",
        })
    }
}

// ---- Menus: GPUI Kit's `PopupMenu` is a list of our `MenuItem`s. ----

/// GPUI Kit's `PopupMenu`, the builder a panel fills for its ellipsis menu.
#[derive(Default)]
pub struct PopupMenu {
    items: Vec<MenuItem>,
    /// How many of `items` are commands that can be chosen.
    enabled: usize,
}

impl FluentBuilder for PopupMenu {}

impl PopupMenu {
    pub fn new(_: &mut App) -> Self {
        Self::default()
    }

    /// A menu that is only asked what it holds: ours takes no focus handle.
    pub fn with_focus_handle(_: FocusHandle) -> Self {
        Self::default()
    }

    /// A command that dispatches `action`.
    pub fn menu(self, label: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        self.menu_with_disabled(label, action, false)
    }

    pub fn menu_with_disabled(
        mut self,
        label: impl Into<SharedString>,
        action: Box<dyn Action>,
        disabled: bool,
    ) -> Self {
        self.enabled += usize::from(!disabled);
        self.items
            .push(MenuItem::new(label).action(action).disabled(disabled));
        self
    }

    pub fn separator(mut self) -> Self {
        self.items.push(MenuItem::separator());
        self
    }

    /// Whether a command that can be chosen is in the menu.
    pub fn has_enabled_items(&self) -> bool {
        self.enabled > 0
    }
}

// ---- Buttons ----

/// What a custom button variant paints: its text and the fill under the pointer and under a press.
pub struct ButtonCustomVariant {
    foreground: Option<Hsla>,
    hover: Option<Hsla>,
    active: Option<Hsla>,
}

impl ButtonCustomVariant {
    pub fn new(_: &App) -> Self {
        Self {
            foreground: None,
            hover: None,
            active: None,
        }
    }

    pub fn foreground(mut self, color: Hsla) -> Self {
        self.foreground = Some(color);
        self
    }

    pub fn hover(mut self, color: Hsla) -> Self {
        self.hover = Some(color);
        self
    }

    pub fn active(mut self, color: Hsla) -> Self {
        self.active = Some(color);
        self
    }
}

type BuildMenu = Rc<dyn Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu>;

/// GPUI Kit's `Button` as the dock uses it: an icon button that is extra small and ghost, with a tooltip and optionally
/// the menu it opens.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    inner: parallax::widgets::Button,
    tooltip: Option<SharedString>,
    menu: Option<(BuildMenu, Anchor)>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            inner: parallax::widgets::Button::new(id.clone()),
            id,
            tooltip: None,
            menu: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.inner = self.inner.icon(icon.element());
        self
    }

    /// The smallest control size the theme has.
    pub fn xsmall(mut self) -> Self {
        self.inner = self.inner.size(ControlSize::Small);
        self
    }

    pub fn ghost(mut self) -> Self {
        self.inner = self.inner.variant(ButtonVariant::Ghost);
        self
    }

    pub fn custom(mut self, variant: ButtonCustomVariant) -> Self {
        let ButtonCustomVariant {
            foreground,
            hover,
            active,
        } = variant;
        self.inner = self.inner.variant(ButtonVariant::Ghost);
        if let Some(color) = foreground {
            self.inner = self
                .inner
                .part(ButtonPart::Surface, |style| style.text_color(color));
        }
        for (state, color) in [(State::Hovered, hover), (State::Pressed, active)] {
            if let Some(color) = color {
                self.inner = self
                    .inner
                    .part_state(ButtonPart::Surface, state, |style| style.bg(color));
            }
        }
        self
    }

    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.inner = self.inner.tab_stop(tab_stop);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.inner = self.inner.selected(selected);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.inner = self.inner.accessibility_label(label);
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// The tooltip; ours shows no key binding in it (the menus show theirs).
    pub fn tooltip_with_action(
        self,
        text: impl Into<SharedString>,
        _: &dyn Action,
        _: Option<&str>,
    ) -> Self {
        self.tooltip(text)
    }

    /// A name for GPUI Kit's tests to find the button by; ours find it by its element id, so this names nothing.
    pub fn debug_selector(self, _: impl FnOnce() -> String) -> Self {
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.inner = self.inner.on_click(handler);
        self
    }

    /// The menu the button opens, built when it is drawn.
    pub fn dropdown_menu(
        mut self,
        build: impl Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + 'static,
    ) -> Self {
        self.menu = Some((Rc::new(build), Anchor::TopLeft));
        self
    }

    /// The corner of the menu that hangs from the button.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        if let Some((_, current)) = &mut self.menu {
            *current = anchor;
        }
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Button {
            id,
            inner,
            tooltip,
            menu,
        } = self;
        match (menu, tooltip) {
            (Some((build, anchor)), _) => {
                let items = build(PopupMenu::new(cx), window, cx).items;
                DropdownMenu::new(id)
                    .anchor(anchor)
                    .trigger(inner)
                    .items(items)
                    .into_any_element()
            }
            (None, Some(text)) => Tooltip::new(id, text).trigger(inner).into_any_element(),
            (None, None) => inner.into_any_element(),
        }
    }
}

// ---- Tabs ----

/// GPUI Kit's `Tab`: one tab of a [`TabBar`], with an optional suffix (a close button). Call [`Tab::ix`] first.
#[derive(IntoElement)]
pub struct Tab {
    base: Stateful<Div>,
    selected: bool,
    prefixed: bool,
    suffix: Option<AnyElement>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Tab {
    pub fn new() -> Self {
        Self {
            base: div().id("dock-tab"),
            selected: false,
            prefixed: false,
            suffix: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The tab's position in its bar, which is its element id. Takes the place of the id `new` gave, so it comes first.
    pub fn ix(mut self, ix: usize) -> Self {
        self.base = div().id(("dock-tab", ix));
        self
    }

    /// Whether a prefix sits before the first tab, so the first tab's start border is not doubled.
    pub fn tab_bar_prefix(mut self, prefixed: bool) -> Self {
        self.prefixed = prefixed;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// A name for GPUI Kit's tests to find the tab by; ours find it by its element id.
    pub fn debug_selector(self, _: impl FnOnce() -> String) -> Self {
        self
    }
}

impl Styled for Tab {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Tab {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for Tab {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Tab {}

impl RenderOnce for Tab {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = theme.size.control(ControlSize::Small);
        let (dock, colors) = (&theme.dock, &theme.colors);
        let (selected, tab_foreground, active, border) = (
            self.selected,
            dock.tab_foreground,
            dock.tab_active,
            colors.border,
        );
        let mut tab = self
            .base
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .h(metrics.height)
            .px(metrics.padding_x)
            .gap(metrics.gap)
            .flex_shrink_0()
            .cursor_pointer()
            .border_e(px(1.), cx)
            .border_color(border)
            .when(!self.prefixed, |tab| tab.border_s(px(0.), cx))
            .text_color(tab_foreground)
            .when(selected, |tab| tab.bg(active))
            .when(!selected, |tab| tab.opacity(0.7))
            .children(self.children)
            .children(self.suffix);
        tab.style().refine(&self.style);
        tab
    }
}

/// GPUI Kit's `TabBar`: a prefix, a strip of tabs that scrolls, the empty space after the last tab, and a suffix.
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    scroll: Option<ScrollHandle>,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    last_empty_space: Option<AnyElement>,
    tabs: Vec<AnyElement>,
}

impl TabBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            scroll: None,
            prefix: None,
            suffix: None,
            last_empty_space: None,
            tabs: Vec::new(),
        }
    }

    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }

    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    pub fn last_empty_space(mut self, space: impl IntoElement) -> Self {
        self.last_empty_space = Some(space.into_any_element());
        self
    }

    pub fn children(mut self, tabs: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.tabs
            .extend(tabs.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for TabBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let TabBar {
            id,
            scroll,
            prefix,
            suffix,
            last_empty_space,
            tabs,
        } = self;
        let theme = cx.theme();
        let (dock, border) = (&theme.dock, theme.colors.border);
        let rtl = LayoutDirection::global(cx).is_rtl();
        // The strip's children in layout order. A right-to-left strip is laid out as it reads, last tab first, with the
        // empty space before them, so a scroll handle indexes them where the dock skin expects.
        let strip: Vec<AnyElement> = match rtl {
            true => last_empty_space
                .into_iter()
                .chain(tabs.into_iter().rev())
                .collect(),
            false => tabs.into_iter().chain(last_empty_space).collect(),
        };
        div()
            .id(id)
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .w_full()
            .h(theme.size.control(ControlSize::Small).height)
            .flex_shrink_0()
            .bg(dock.tab_bar)
            .border_b_1()
            .border_color(border)
            .children(prefix)
            .child(
                div()
                    .id("dock-tab-strip")
                    .flex()
                    .flex_row()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .when_some(scroll, |strip, handle| strip.track_scroll(&handle))
                    .children(strip),
            )
            .children(suffix)
    }
}

// ---- Motion: GPUI Kit's `motion::spring`, over our `Motion`. ----

/// A motion's key: an element id, or one with a name under it (GPUI Kit's `TransitionId`).
pub struct TransitionId(ElementId);

impl From<ElementId> for TransitionId {
    fn from(id: ElementId) -> Self {
        TransitionId(id)
    }
}

impl From<&'static str> for TransitionId {
    fn from(name: &'static str) -> Self {
        TransitionId(ElementId::from(name))
    }
}

impl<A: Into<ElementId>, B: Into<SharedString>> From<(A, B)> for TransitionId {
    fn from((id, name): (A, B)) -> Self {
        TransitionId(ElementId::NamedChild(Arc::new(id.into()), name.into()))
    }
}

/// A value a spring moves: a length.
pub trait SpringTarget: Copy {
    fn to_f32(self) -> f32;
    fn from_f32(value: f32) -> Self;
}

impl SpringTarget for f32 {
    fn to_f32(self) -> f32 {
        self
    }
    fn from_f32(value: f32) -> Self {
        value
    }
}

impl SpringTarget for Pixels {
    fn to_f32(self) -> f32 {
        f32::from(self)
    }
    fn from_f32(value: f32) -> Self {
        px(value)
    }
}

/// A motion kept in the window's element state, and the target it was last sent to.
struct Keyed {
    motion: Motion<f32>,
    target: f32,
}

/// `target` followed by a motion kept under `id` in the window's element state: the first value is adopted at once, a
/// new target moves from the value sampled now.
fn follow<T: SpringTarget>(
    id: impl Into<TransitionId>,
    target: T,
    transition: Transition,
    window: &mut Window,
    cx: &mut App,
) -> T {
    let target = target.to_f32();
    let state = window.use_keyed_state(id.into().0, cx, |_, _| Keyed {
        motion: Motion::new(target),
        target,
    });
    let now = cx.background_executor().now();
    let reduce = parallax::motion::AppReduceMotion::resolve(cx);
    let (value, moving) = state.update(cx, |keyed, _| {
        if keyed.target != target {
            keyed.target = target;
            keyed.motion.to(target, transition);
        }
        let moving = keyed.motion.tick(now, reduce);
        (keyed.motion.value(), moving)
    });
    if moving {
        window.request_animation_frame();
    }
    T::from_f32(value)
}

/// `target` sprung to under `policy`, keyed by `id` (GPUI Kit's `motion::spring`).
pub fn spring<T: SpringTarget>(
    id: impl Into<TransitionId>,
    target: T,
    policy: Spring,
    window: &mut Window,
    cx: &mut App,
) -> T {
    follow(id, target, Transition::from(policy), window, cx)
}

/// `target` eased to along `policy`, keyed by `id` (GPUI Kit's `motion::transition`).
pub fn transition<T: SpringTarget>(
    id: impl Into<TransitionId>,
    target: T,
    policy: Transition,
    window: &mut Window,
    cx: &mut App,
) -> T {
    follow(id, target, policy, window, cx)
}
