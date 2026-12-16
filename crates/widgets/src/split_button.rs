// Behaviour from libadwaita's public `AdwSplitButton` documentation (read 2026-12-04, see
// third_party/libadwaita/PORTED.md): a button joined to a dropdown arrow that pops up a menu (`menu-model`), the
// `clicked` signal for the main part, a tooltip for the dropdown part (`dropdown-tooltip`), the group role, the nodes
// `button`, `separator` and the arrow's `menubutton`. libadwaita (LGPL): docs only. The arrow's
// `aria-haspopup="menu"` and name follow WAI-ARIA's menu button pattern. Written for Parallax on `Button` and
// `DropdownMenu`.

//! A split button: a main action joined with a dropdown arrow that opens a menu of related actions. See
//! docs/widgets-spin-split.md.

use crate::i18n::{Text, text};
use std::rc::Rc;

use gpui::{
    AbsoluteLength, Anchor, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ControlSize, DropdownMenu,
    LayoutDirection, MenuBuilder, MenuOptions, Placement, State, StyleSheet, StyledExt as _,
    part_draw::triangle,
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A split button's pieces, for [`SplitButton::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SplitButtonPart {
    /// The main action's surface (forwarded to its `ButtonPart::Surface`).
    Main,
    /// The dropdown arrow's surface (forwarded to its `ButtonPart::Surface`).
    Arrow,
    /// The line between the two.
    Separator,
    /// The joined edges' corners: its rounding (`rounded`, or `rounded_t` and `rounded_b`) goes on the main
    /// action's end corners and the arrow's start corners, mirrored in right to left, so a look never writes
    /// physical corners. Square without a row; rows on `Main` or `Arrow` still beat it. Other styles on it are
    /// ignored.
    Joint,
}

type Corners = fn(crate::StateStyle, AbsoluteLength, AbsoluteLength) -> crate::StateStyle;

/// The joined edges, (main action's, arrow's), per direction: the join is at the main action's end.
fn joined_rows(
    direction: LayoutDirection,
    joint: &StyleRefinement,
) -> (StyleSheet<ButtonPart>, StyleSheet<ButtonPart>) {
    let start: Corners = |s, top, bottom| s.rounded_tl(top).rounded_bl(bottom);
    let end: Corners = |s, top, bottom| s.rounded_tr(top).rounded_br(bottom);
    let (main, arrow) = match direction {
        LayoutDirection::Ltr => (end, start),
        LayoutDirection::Rtl => (start, end),
    };
    let radii = &joint.corner_radii;
    let square = AbsoluteLength::from(px(0.));
    let top = radii.top_left.or(radii.top_right).unwrap_or(square);
    let bottom = radii.bottom_left.or(radii.bottom_right).unwrap_or(square);
    (
        StyleSheet::default().part(ButtonPart::Surface, move |s| main(s, top, bottom)),
        StyleSheet::default().part(ButtonPart::Surface, move |s| {
            arrow(s, top, bottom).px(px(8.))
        }),
    )
}

/// A split button. Screen readers hear a group holding two buttons: the main action, named by its label, and the
/// arrow, named by [`SplitButton::dropdown_label`] ("More options" by default), which has a menu popup.
///
/// ```ignore
/// SplitButton::new("open").label("Open").on_click(open)
///     .items([MenuItem::new("Open in New Window").on_select(new_window)])
/// ```
#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    style: StyleRefinement,
    parts: StyleSheet<SplitButtonPart>,
    label: Option<SharedString>,
    icon: Option<AnyElement>,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
    on_click: Option<ClickHandler>,
    dropdown_label: SharedString,
    menu: DropdownMenu,
}

impl SplitButton {
    /// A secondary, medium split button with an empty menu.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            menu: DropdownMenu::new((id.clone(), "menu")).anchor(Anchor::TopRight),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            label: None,
            icon: None,
            variant: ButtonVariant::Secondary,
            size: ControlSize::Medium,
            disabled: false,
            on_click: None,
            dropdown_label: text(Text::MoreOptions).into(),
        }
    }

    /// The main action's text, also its accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// An icon before the main action's text.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Both halves' variant (AdwSplitButton takes `suggested-action`, `destructive-action`, `flat`).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Both halves' size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Disables both halves.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs the main action (pointer, touch, Enter, Space).
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The arrow's accessible name (AdwSplitButton's `dropdown-tooltip`).
    pub fn dropdown_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dropdown_label = label.into();
        self
    }
}

/// The menu's rows, name and open state: every [`MenuBuilder`] option of the [`DropdownMenu`] the arrow opens.
impl MenuBuilder for SplitButton {
    fn options(&mut self) -> &mut MenuOptions {
        self.menu.options()
    }
}

crate::state_style::stylable!(
    SplitButton,
    SplitButtonPart,
    parts,
    "Refines `part` in `state`; `Main` and `Arrow` take the button's states (`Hovered`, `Pressed`, `FocusVisible`, `Selected` on the open arrow, `Disabled`).",
);

impl Styled for SplitButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SplitButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.split_button.then(&self.parts);
        let theme = cx.theme();
        let (colors, size) = (theme.colors, theme.size);
        let foreground = self.variant.colors(&colors).foreground;
        let direction = LayoutDirection::global(cx);
        let rtl = direction.is_rtl();
        let (main_edge, arrow_edge) = joined_rows(
            direction,
            &parts.resolve(SplitButtonPart::Joint, &[] as &[State]),
        );
        // Each button's own defaults, then the forwarded part rows over them.
        let joined = |defaults: StyleSheet<ButtonPart>, part| {
            defaults.then(&parts.forward(part, ButtonPart::Surface))
        };
        let main = Button::new((self.id.clone(), "main"))
            .debug_selector(|| "split-button-main".into())
            .variant(self.variant)
            .size(self.size)
            .disabled(self.disabled)
            .min_w(px(0.))
            .parts(joined(main_edge, SplitButtonPart::Main))
            .when_some(self.label.clone(), |b, label| {
                b.accessibility_label(label.clone()).label(label)
            })
            .when_some(self.icon, |b, icon| b.icon(icon))
            .when_some(self.on_click, |b, handler| {
                b.on_click(move |event, window, cx| handler(event, window, cx))
            });
        let arrow = Button::new((self.id.clone(), "arrow"))
            .debug_selector(|| "split-button-arrow".into())
            .variant(self.variant)
            .size(self.size)
            .disabled(self.disabled)
            .min_w(px(0.))
            .accessibility_label(self.dropdown_label)
            .parts(joined(arrow_edge, SplitButtonPart::Arrow))
            .child(
                triangle(Placement::Bottom, 0., foreground)
                    .w(px(8.))
                    .h(px(5.)),
            );
        let separator = div()
            .debug_selector(|| "split-button-separator".into())
            .w(size.border_width.max(px(1.)))
            .h(size.control(self.size).height / 2.)
            .bg(foreground.opacity(0.3))
            .refine_style(&parts.resolve(SplitButtonPart::Separator, &[] as &[State]));
        let mut row = div()
            .id(self.id)
            .role(Role::Group)
            .when_some(self.label, |this, label| this.aria_label(label))
            .flex()
            .items_center()
            .when(rtl, |this| this.flex_row_reverse());
        row = row
            .child(main)
            .child(separator)
            .child(self.menu.trigger(arrow));
        row.refine_style(&self.style)
    }
}

pub mod elastic; // the generic one: the owner's baseline, every number a derived field

#[cfg(test)]
mod tests;
