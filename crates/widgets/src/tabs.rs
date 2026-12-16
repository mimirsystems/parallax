// Ported from longbridge/gpui-kit crates/base/src/tabs.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `Tab` as a separate element with its own `TabStyles` and the thread-local registry with its layout-time
// scope (the list takes its tabs as values, as radio.rs; the roving focus moved to roving.rs), the test-support
// observation. Added: tab panels (`role=tabpanel`, `aria-controls`), automatic or manual activation (WAI-ARIA APG
// Tabs; React Aria's `keyboardActivation`), the themed look, the sliding indicator (Flutter's `TabBar` indicator,
// Material 3's 3 px underline) on parallax-motion, the scrollable row with the selected tab scrolled into view
// (Flutter's `TabBar.isScrollable`), touch-target hit areas, the part × state styles and `TabsMotion`.

//! Tabs: a tab list and the selected tab's panel (WAI-ARIA APG Tabs). See docs/widgets-navigation.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, Div, InteractiveElement, Interactivity, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, accesskit, div,
    prelude::FluentBuilder as _,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, ControlSize, Customize, MotionTokens, State, StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    indicator::Indicator,
    ink::pressable,
    part_draw::{ring_overlay, ring_style},
    part_style::{apply_part, ring_and_press},
    roving::{self, Arrows, Slot},
    theme_text::Typeset as _,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// When moving focus to a tab shows its panel (WAI-ARIA APG Tabs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    /// Arrow keys select as they move: for panels that show at once (APG's recommendation, React Aria's default).
    Automatic,
    /// Arrow keys only move focus; Enter or Space selects: for panels that take time to show.
    Manual,
}

/// A tab list's pieces, for [`Tabs::part`] and [`Tabs::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TabsPart {
    /// The tab row (`role=tablist`): scrolls when its tabs overflow.
    List,
    /// Each tab: its hit area, padding, text.
    Tab,
    /// The bar under the selected tab (beside it in a vertical list).
    Indicator,
    /// The selected tab's panel (`role=tabpanel`).
    Panel,
}

/// The transitions tabs run; defaults from `theme.motion`. Change them with [`Tabs::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct TabsMotion {
    /// The indicator sliding to the newly selected tab (`theme.motion.indicator`).
    pub indicator: Transition,
}

impl TabsMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            indicator: motion.indicator.clone(),
        }
    }

    /// The indicator's slide.
    pub fn indicator(mut self, transition: impl Into<Transition>) -> Self {
        self.indicator = transition.into();
        self
    }
}

/// One tab: its label (the accessible name, and the tab's text unless [`TabItem::content`] replaces it), its panel
/// and whether it is disabled.
pub struct TabItem {
    label: SharedString,
    content: Option<AnyElement>,
    panel: Option<AnyElement>,
    disabled: bool,
}

impl TabItem {
    /// An enabled tab with `label` and no panel.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            content: None,
            panel: None,
            disabled: false,
        }
    }

    /// The tab's own content (an icon and a label, a badge) in place of its label text: the label stays its name.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// What the tab shows while selected. Only the selected tab's panel is drawn.
    pub fn panel(mut self, panel: impl IntoElement) -> Self {
        self.panel = Some(panel.into_any_element());
        self
    }

    /// Sets whether the tab ignores input and is skipped by the arrow keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Per-list state kept across frames: the row's scroll and layout, the indicator, the tab last scrolled into view.
struct TabsState {
    row: ScrollHandle,
    indicator: Indicator,
    revealed: Option<usize>,
}

/// A tab list and the selected tab's panel, with the WAI-ARIA tabs keyboard contract:
///
/// - The list is one Tab stop: Tab enters on the selected tab (the first enabled one when none is) and the next Tab
///   leaves it for the panel's content.
/// - Left and Right (Up and Down in a vertical list) move focus to the previous or next enabled tab, wrapping;
///   right to left swaps Left and Right. Home and End reach the first and last enabled tab.
/// - [`Activation::Automatic`] selects as focus moves; [`Activation::Manual`] waits for Enter or Space.
/// - A click or tap selects.
///
/// Selection is the app's: [`Tabs::selected`] says which tab is selected and [`Tabs::on_change`] hears requests.
/// Each tab's node id is `<id>-tab-<index>` and its panel's `<id>-panel-<index>`, both as GPUI ids and accessibility
/// ids. The row scrolls when its tabs overflow and keeps the selected one in view.
#[derive(IntoElement)]
pub struct Tabs {
    id: SharedString,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<TabsPart>,
    motion: Option<Customize<TabsMotion>>,
    items: Vec<TabItem>,
    selected: Option<usize>,
    activation: Activation,
    axis: Axis,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl Tabs {
    /// An empty horizontal tab list with automatic activation and nothing selected.
    pub fn new(id: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            items: Vec::new(),
            selected: None,
            activation: Activation::Automatic,
            axis: Axis::Horizontal,
            accessibility_label: None,
            on_change: None,
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, item: TabItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds tabs.
    pub fn tabs(mut self, items: impl IntoIterator<Item = TabItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Which tab is selected.
    pub fn selected(mut self, selected: impl Into<Option<usize>>) -> Self {
        self.selected = selected.into();
        self
    }

    /// Whether moving focus selects ([`Activation::Automatic`], the default) or Enter and Space do.
    pub fn activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    /// The way the tabs run: a row (Left and Right, the default) or a column (Up and Down), told to screen readers.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// The tab list's name screen readers read.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Handles a request to select a tab (its index).
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    Tabs,
    TabsPart,
    parts,
    "Refines `part` while in `state`: a tab's `Selected`, `Pressed`, `FocusVisible` or `Disabled`.",
    TabsMotion,
    motion,
    "Changes the transitions, starting from the theme's.",
);

impl Styled for Tabs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for Tabs {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Tabs {}

/// A tab's node id and its panel's.
fn tab_id(id: &str, ix: usize) -> SharedString {
    format!("{id}-tab-{ix}").into()
}

fn panel_id(id: &str, ix: usize) -> SharedString {
    format!("{id}-panel-{ix}").into()
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, nav, radius) = (theme.colors, theme.size, theme.size.nav, theme.radius);
        let metrics = size.control(ControlSize::Medium);
        let label_role = theme.text.control(ControlSize::Medium);
        let parts = &theme.styles.tabs.then(&self.parts);
        let reduce_motion = theme.motion.reduce_motion;
        let glass_stretch = theme.material.glass.stretch;
        let motion = TabsMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let scale = cx.text_scale_factor();
        let rtl = crate::LayoutDirection::global(cx).is_rtl();

        let count = self.items.len();
        let handles = roving::focus_handles(
            SharedString::from(format!("{}-tabs", self.id)),
            count,
            window,
            cx,
        );
        let disabled: Vec<bool> = self.items.iter().map(|item| item.disabled).collect();
        let slots: Vec<Slot> = (0..count)
            .map(|ix| Slot {
                disabled: disabled[ix],
                selected: self.selected == Some(ix),
                focused: handles[ix].is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);

        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| TabsState {
                row: ScrollHandle::new(),
                indicator: Indicator::Unplaced,
                revealed: None,
            },
        );
        // A selection past the last item (the list shrank under it) selects nothing.
        let selected = self.selected.filter(|ix| *ix < self.items.len());
        let (row, indicator) = state.update(cx, |state, cx| {
            if state.revealed != selected {
                state.revealed = selected;
                if let Some(selected) = selected {
                    state.row.scroll_to_item(selected);
                }
            }
            let indicator = state.indicator.follow(
                &state.row,
                selected,
                motion.indicator,
                reduce_motion,
                glass_stretch,
                window,
                cx,
            );
            (state.row.clone(), indicator)
        });

        let horizontal = self.axis == Axis::Horizontal;
        let on_change = self.on_change;

        let mut panel = None;
        let tabs: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(ix, item)| {
                let selected = self.selected == Some(ix);
                let id = tab_id(&self.id, ix);
                if selected {
                    panel = item.panel.map(|content| (ix, item.label.clone(), content));
                }
                let states: Vec<State> = [
                    selected.then_some(State::Selected),
                    item.disabled.then_some(State::Disabled),
                ]
                .into_iter()
                .flatten()
                .collect();
                // GPUI's paint-time states on the theme's look: keyboard focus always, a press while enabled.
                let overlay = ring_overlay(
                    gpui::ElementId::Name(format!("{}-ring-{ix}", self.id).into()),
                    &handles[ix],
                    radius.sm,
                    true,
                    window,
                    cx,
                );
                let pointer = ring_and_press(
                    ring_style(cx.theme(), overlay.is_some()),
                    (!item.disabled).then(|| StyleRefinement::default().bg(colors.accent)),
                );
                let handle = handles[ix].clone();
                let tracked = !item.disabled || handle.is_focused(window);
                let text = match (item.disabled, selected) {
                    (true, _) => colors.muted_foreground.opacity(0.5),
                    (false, true) => colors.foreground,
                    (false, false) => colors.muted_foreground,
                };
                div()
                    .id(id.clone())
                    .accessibility_id(id.clone())
                    .role(Role::Tab)
                    .aria_label(item.label.clone())
                    .aria_selected(selected)
                    .aria_position_in_set(ix + 1)
                    .aria_size_of_set(count)
                    .aria_controls(panel_id(&self.id, ix))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .gap(metrics.gap)
                    .min_h(nav.tab_height.max(size.min_touch_target))
                    .min_w(size.min_touch_target)
                    .px(metrics.padding_x)
                    .typeset(label_role, scale)
                    .text_color(text)
                    .border(size.focus_ring_width)
                    .border_color(gpui::transparent_black())
                    .rounded(radius.sm)
                    .when(tracked, |this| {
                        this.track_focus(&handle.tab_index(0).tab_stop(stop == Some(ix)))
                    })
                    .when(!item.disabled, |this| {
                        this.when_some(on_change.clone(), |this, on_change| {
                            this.on_click(move |_, window, cx| {
                                if !selected {
                                    on_change(ix, window, cx);
                                }
                            })
                        })
                    })
                    .map(|this| match item.content {
                        Some(content) => this.child(content),
                        None => this.child(item.label),
                    })
                    .when(overlay.is_some(), |this| this.relative())
                    .children(overlay)
                    .map(|this| apply_part(parts, TabsPart::Tab, this, &states, &pointer, None))
                    .map(|this| {
                        pressable(
                            this,
                            gpui::ElementId::Name(format!("{id}-ink").into()),
                            None,
                            handles[ix].is_focused(window),
                            window,
                            cx,
                        )
                    })
                    .a11y_disabled(item.disabled)
                    .into_any_element()
            })
            .collect();

        let thickness = nav.tab_indicator_thickness;
        let indicator = indicator.map(|bounds| {
            div()
                .debug_selector(|| "tabs-indicator".into())
                .absolute()
                .bg(colors.primary)
                .rounded(thickness)
                .map(|this| match horizontal {
                    true => this
                        .left(bounds.origin.x)
                        .top(bounds.origin.y + bounds.size.height - thickness)
                        .w(bounds.size.width)
                        .h(thickness),
                    false => this
                        .left(bounds.origin.x)
                        .top(bounds.origin.y)
                        .w(thickness)
                        .h(bounds.size.height),
                })
                .refine_style(&parts.resolve(TabsPart::Indicator, &[]))
        });

        let key_handler = {
            let (handles, activation) = (handles.clone(), self.activation);
            let arrows = match horizontal {
                true => Arrows::Horizontal,
                false => Arrows::Vertical,
            };
            let on_change = on_change.clone();
            let row = row.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let Some(target) =
                    roving::move_focus(event, arrows, &handles, &disabled, window, cx)
                else {
                    return;
                };
                row.scroll_to_item(target);
                if let (Activation::Automatic, Some(on_change)) = (activation, &on_change) {
                    on_change(target, window, cx);
                }
            }
        };

        let list = div()
            .id("list")
            .accessibility_id(SharedString::from(format!("{}-list", self.id)))
            .role(Role::TabList)
            .aria_orientation(match horizontal {
                true => accesskit::Orientation::Horizontal,
                false => accesskit::Orientation::Vertical,
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .relative()
            .flex()
            .when(!horizontal, |this| this.flex_col())
            // Right to left: the first tab sits at the right.
            .when(horizontal && rtl, |this| this.flex_row_reverse())
            .map(|this| match horizontal {
                true => this.overflow_x_scroll().border_b(size.border_width),
                false => this.overflow_y_scroll().border_l(size.border_width),
            })
            .border_color(colors.border)
            .track_scroll(&row)
            .on_key_down(key_handler)
            .children(tabs)
            .children(indicator)
            .refine_style(&parts.resolve(TabsPart::List, &[]));

        let panel = panel.map(|(ix, label, content)| {
            let id = panel_id(&self.id, ix);
            div()
                .id(id.clone())
                .accessibility_id(id.clone())
                .role(Role::TabPanel)
                .aria_label(label)
                .flex()
                .flex_col()
                .flex_grow(1.)
                .child(content)
                .refine_style(&parts.resolve(TabsPart::Panel, &[]))
        });

        self.base
            .flex()
            .when(horizontal, |this| this.flex_col())
            .child(list)
            .children(panel)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
pub(crate) mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
