// Ported from androidx/androidx compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingToolbar.kt
// @ 5086ec67fb0ed9263046241f1efff502af9cf5ba (material3 1.5): the toolbar with a FAB beside it
// (`HorizontalFloatingToolbarWithFabLayout`, `VerticalFloatingToolbarWithFabLayout`): collapsing shrinks the toolbar
// to nothing toward the FAB while the FAB grows from 56 to 80 (`FabSizeRange`), on one expanded progress; the sizes
// of tokens/FloatingToolbarTokens.kt and tokens/FloatingToolbarFabTokens.kt. Copyright 2024 The Android Open Source
// Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Dropped: leading and trailing content, the scroll behaviours (`exitAlwaysScrollBehavior`), the FAB before the
// toolbar, the colour sets (the theme's bar material draws it), the elevation animation and staying expanded while a
// screen reader runs (the expand and collapse custom actions). Added: the toolbar's role and arrow keys (WAI-ARIA APG
// Toolbar, through roving.rs).

//! A floating toolbar (Material 3 Expressive): a pill of icon buttons floating over content, with an optional
//! floating action button beside it that the toolbar collapses into. See docs/widgets-floating-toolbar.md.

use gpui::{
    Along as _, AnyElement, App, Axis, FlexDirection, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, accesskit, div,
    prelude::FluentBuilder as _, px,
};
use parallax_motion::{Motion, Transition};

use crate::{
    ActiveTheme as _, Button, Customize, Expansion, LayoutDirection, MotionTokens, Selectable as _,
    StyleSheet, StyledExt as _,
    measure::measure,
    roving::{self, Arrows, Slot},
    theme_tokens::MaterialExt as _,
};

/// The toolbar's size across its axis (`FloatingToolbarTokens.HorizontalContainerHeight`, `VerticalContainerWidth`).
const THICKNESS: Pixels = px(64.);
/// Padding inside the pill (`ContainerLeadingSpace`, `ContainerTrailingSpace`).
const PADDING: Pixels = px(8.);
/// Between the toolbar and the FAB (`FloatingToolbarFabTokens.BetweenSpace`).
const FAB_GAP: Pixels = px(8.);
/// The FAB's side expanded and collapsed (`FabSizeRange`: the baseline FAB to the medium one).
const FAB_SIZE: (f32, f32) = (56., 80.);

/// A floating toolbar's pieces, for [`FloatingToolbar::part`] and [`FloatingToolbar::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FloatingToolbarPart {
    /// The outer row (column): the toolbar and the FAB.
    Root,
    /// The pill holding the buttons: fill, corners, shadow, padding.
    Content,
    /// The box the FAB sits in, sized by the expansion.
    Fab,
}

/// The transitions a floating toolbar runs; defaults from `theme.motion`. Change them with
/// [`FloatingToolbar::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct FloatingToolbarMotion {
    /// Collapsing into the FAB and expanding out of it (`theme.motion.fast_spatial`, Compose's `FastSpatial`).
    pub expand: Transition,
}

impl FloatingToolbarMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            expand: motion.fast_spatial.clone(),
        }
    }

    /// The collapse and expand.
    pub fn expand(mut self, transition: impl Into<Transition>) -> Self {
        self.expand = transition.into();
        self
    }
}

/// Per-toolbar state kept across frames: the expanded progress and the buttons' extent at full size.
struct ToolbarState {
    progress: Motion<f32>,
    target: f32,
    extent: Pixels,
}

/// A floating toolbar: [`Button`]s (icon buttons, each with an accessibility label) in a pill, laid out along
/// [`FloatingToolbar::axis`], and an optional FAB after it ([`FloatingToolbar::fab`]). With a FAB,
/// [`Expansion::Collapsed`] folds the toolbar away and grows the FAB; without one, the toolbar always shows.
///
/// Screen readers hear a toolbar holding the buttons; it is one Tab stop and the arrows along its axis (mirrored right
/// to left), Home and End move between them. The toolbar's node id is the toolbar's id.
#[derive(IntoElement)]
pub struct FloatingToolbar {
    id: SharedString,
    style: StyleRefinement,
    parts: StyleSheet<FloatingToolbarPart>,
    motion: Option<Customize<FloatingToolbarMotion>>,
    axis: Axis,
    expansion: Expansion,
    buttons: Vec<Button>,
    fab: Option<AnyElement>,
    accessibility_label: Option<SharedString>,
}

impl FloatingToolbar {
    /// An empty, horizontal, expanded toolbar.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            axis: Axis::Horizontal,
            expansion: Expansion::Expanded,
            buttons: Vec::new(),
            fab: None,
            accessibility_label: None,
        }
    }

    /// A row (`HorizontalFloatingToolbar`) or a column (`VerticalFloatingToolbar`).
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Expanded, or collapsed into the FAB.
    pub fn expansion(mut self, expansion: Expansion) -> Self {
        self.expansion = expansion;
        self
    }

    /// Adds a button.
    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }

    /// Adds buttons.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = Button>) -> Self {
        self.buttons.extend(buttons);
        self
    }

    /// The floating action button beside the toolbar (a [`Button`] with `ButtonVariant::Fab`); its box sets its size.
    pub fn fab(mut self, fab: impl IntoElement) -> Self {
        self.fab = Some(fab.into_any_element());
        self
    }

    /// The toolbar's name screen readers read.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

crate::state_style::stylable!(
    FloatingToolbar,
    FloatingToolbarPart,
    parts,
    "Refines `part`; the toolbar sets no states.",
    FloatingToolbarMotion,
    motion,
    "Changes the transitions, starting from the theme's.",
);

impl Styled for FloatingToolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for FloatingToolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let parts = theme.styles.floating_toolbar.then(&self.parts);
        let (bar, shadow, full) = (
            theme.material.bar,
            theme.shadow.md.clone(),
            theme.radius.full,
        );
        let motion = FloatingToolbarMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let reduce_motion = theme.motion.reduce_motion;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let axis = self.axis;
        // Everything that runs along the axis, decided once: the flex direction of the pill and of the row with the
        // FAB (right to left mirrors a row only), the arrow keys and the orientation screen readers hear.
        let (direction, arrows, orientation) = match axis {
            Axis::Horizontal => (
                match rtl {
                    false => FlexDirection::Row,
                    true => FlexDirection::RowReverse,
                },
                Arrows::Horizontal,
                accesskit::Orientation::Horizontal,
            ),
            Axis::Vertical => (
                FlexDirection::Column,
                Arrows::Vertical,
                accesskit::Orientation::Vertical,
            ),
        };
        // Without a FAB there is nothing to collapse into: the toolbar stays.
        let expansion = match self.fab {
            Some(_) => self.expansion,
            None => Expansion::Expanded,
        };
        let target = expansion.progress();

        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| ToolbarState {
                progress: Motion::new(target).with_reduce_motion(reduce_motion),
                target,
                extent: Pixels::ZERO,
            },
        );
        let (progress, extent) = state.update(cx, |state, cx| {
            if state.target != target {
                state.target = target;
                state.progress.to(target, motion.expand.clone());
            }
            (state.progress.sample(window, cx), state.extent)
        });

        let count = self.buttons.len();
        let handles = roving::focus_handles(
            SharedString::from(format!("{}-buttons", self.id)),
            count,
            window,
            cx,
        );
        let disabled: Vec<bool> = self.buttons.iter().map(|b| b.is_disabled()).collect();
        let slots: Vec<Slot> = (0..count)
            .map(|ix| Slot {
                disabled: disabled[ix],
                selected: self.buttons[ix].is_selected(),
                focused: handles[ix].is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);
        let shown = expansion == Expansion::Expanded;
        let buttons = self.buttons.into_iter().enumerate().map(|(ix, button)| {
            button
                .track_focus(&handles[ix])
                .tab_stop(shown && stop == Some(ix))
        });

        // The buttons at their full extent, measured for the collapse; the pill around them clips them as it shrinks.
        let record = {
            let state = state.clone();
            move |bounds: gpui::Bounds<Pixels>, _: &mut Window, cx: &mut App| {
                let extent = bounds.size.along(axis);
                state.update(cx, |state, _| {
                    let changed = state.extent != extent;
                    state.extent = extent;
                    changed
                })
            }
        };
        let inner = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            // No gap: Compose's content row is `Arrangement.Center`, buttons touching (`ContainerBetweenSpace` is
            // unused; measured 160 = 8 + 3 x 48 + 8 on the API 35 emulator).
            .p(PADDING)
            .map(|mut this| {
                this.style().flex_direction = Some(direction);
                this
            })
            .children(buttons)
            .child(measure(record));
        let key_handler = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            roving::move_focus(event, arrows, &handles, &disabled, window, cx);
        };
        let clipped = progress < 1. && extent > Pixels::ZERO;
        let content = div()
            .id(SharedString::from(format!("{}-content", self.id)))
            .accessibility_id(self.id.clone())
            .role(Role::Toolbar)
            .aria_orientation(orientation)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .aria_hidden(!shown && progress <= 0.)
            .debug_selector(|| "floating-toolbar-content".into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(full)
            .material(bar)
            .shadow(shadow)
            .map(|this| match (axis, clipped) {
                (Axis::Horizontal, true) => this.h(THICKNESS).w(extent * progress),
                (Axis::Horizontal, false) => this.min_h(THICKNESS),
                (Axis::Vertical, true) => this.w(THICKNESS).h(extent * progress),
                (Axis::Vertical, false) => this.min_w(THICKNESS),
            })
            .when(progress <= 0., |this| this.invisible())
            .on_key_down(key_handler)
            .child(inner)
            .refine_style(&parts.resolve(FloatingToolbarPart::Content, &[]));

        let fab = self.fab.map(|fab| {
            let (small, large) = FAB_SIZE;
            let side = px(large + (small - large) * progress);
            div()
                .debug_selector(|| "floating-toolbar-fab".into())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(side)
                .child(fab)
                .refine_style(&parts.resolve(FloatingToolbarPart::Fab, &[]))
        });
        div()
            .flex()
            .items_center()
            // The gap folds with the toolbar, so a collapsed one rests exactly at the FAB.
            .gap(FAB_GAP * progress)
            .map(|mut this| {
                this.style().flex_direction = Some(direction);
                this
            })
            .child(content)
            .children(fab)
            .refine_style(&parts.resolve(FloatingToolbarPart::Root, &[]))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
