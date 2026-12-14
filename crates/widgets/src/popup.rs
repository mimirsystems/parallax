// Ported from longbridge/gpui-kit crates/base/src/popup.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Changed: the window margin (`WINDOW_MARGIN`, 8 px) is the theme's `size.overlay_margin`. The popup is placed on a
// side of its trigger and flips (`Positioner::side`, as gpui-kit crates/component/src/popover.rs
// `dropdown_positioner` does) instead of corner-clamping, keeps clear of the window insets, and caps its content at
// the room left (`positioner::max_size`), so long content scrolls. `follow_active_item` keeps a list's active row in
// view.

//! An anchored popup host: measures its trigger, places the popup with [`crate::Positioner`] and paints it above
//! the window's content (GPUI's `deferred`). Popover, and batch 2's select, combobox, menu and tooltip, build on it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, AnyElement, App, Bounds, Div, ElementId, InteractiveElement, Interactivity,
    IntoElement, ParentElement, Pixels, Point, RenderOnce, ScrollHandle,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, deferred, div, px,
};

use crate::{
    ActiveTheme as _, Align, LayoutDirection, Placement, Positioner, ResolvedPosition,
    StyledExt as _,
    measure::measure,
    positioner::{max_size, window_margin},
};

/// Deferred paint priority for interactive surfaces that must appear above dialogs.
pub const POPUP_PRIORITY: usize = 100;

/// Observes a popup's resolved position and its trigger's bounds.
pub type OnPosition = Box<dyn Fn(ResolvedPosition, Bounds<Pixels>)>;

/// The trigger's bounds as last laid out; none before its first frame.
#[derive(Default)]
struct PopupAnchorState {
    bounds: Option<Bounds<Pixels>>,
}

/// An unstyled trigger and anchored popup host.
///
/// `Popup` owns trigger measurement, anchor-point calculation, first-frame
/// synchronization, deferred rendering, and window-edge snapping. Callers own
/// open state, interaction, popup content, appearance, and motion.
#[derive(IntoElement)]
pub struct Popup {
    id: ElementId,
    base: gpui::Stateful<Div>,
    style: StyleRefinement,
    anchor: Anchor,
    offset: Pixels,
    boundary: Option<Bounds<Pixels>>,
    on_position: Option<OnPosition>,
    trigger: AnyElement,
    content: Option<AnyElement>,
}

impl Popup {
    /// The trigger alone, with no popup until [`Self::content`] gives one.
    pub fn new(id: impl Into<ElementId>, trigger: impl IntoElement) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            anchor: Anchor::TopLeft,
            offset: px(0.),
            boundary: None,
            on_position: None,
            trigger: trigger.into_any_element(),
            content: None,
        }
    }

    /// Which corner of the popup hangs from the trigger, and so the side it opens on: `TopLeft` opens below the
    /// trigger, aligned with its start edge; `BottomCenter` opens above it, centred. It flips to the other side when
    /// it does not fit (see [`Positioner::side`]).
    pub fn anchor(mut self, anchor: impl Into<Anchor>) -> Self {
        self.anchor = anchor.into();
        self
    }

    /// Gap from the trigger along the anchor's outward direction, zero by default.
    pub fn offset(mut self, offset: Pixels) -> Self {
        self.offset = offset;
        self
    }

    /// Keep the popup inside `boundary`, in window coordinates, rather than
    /// the whole window. See [`Positioner::boundary`].
    pub fn boundary(mut self, boundary: Bounds<Pixels>) -> Self {
        self.boundary = Some(boundary);
        self
    }

    /// Observe resolved popup and trigger bounds before content prepaint.
    pub fn on_position(
        mut self,
        callback: impl Fn(ResolvedPosition, Bounds<Pixels>) + 'static,
    ) -> Self {
        self.on_position = Some(Box::new(callback));
        self
    }

    /// The popup's content, capped at the room beside the trigger (the larger of the preferred side and the other
    /// one): a surface that may be taller than that should `overflow_y_scroll()` so it shrinks and scrolls.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// The point on the trigger that `anchor` places the popup at (gpui-kit's corner maths).
    pub fn resolved_corner(anchor: Anchor, trigger_bounds: Bounds<Pixels>) -> Point<Pixels> {
        match anchor {
            Anchor::TopLeft => trigger_bounds.origin,
            Anchor::TopCenter => trigger_bounds.top_center(),
            Anchor::TopRight => trigger_bounds.top_right(),
            Anchor::BottomLeft => trigger_bounds.bottom_left(),
            Anchor::BottomCenter => trigger_bounds.bottom_center(),
            Anchor::BottomRight => trigger_bounds.bottom_right(),
            Anchor::LeftCenter => trigger_bounds.left_center(),
            Anchor::RightCenter => trigger_bounds.right_center(),
        }
    }
}

/// The physical anchor for `anchor` in `direction`.
///
/// Anchors are written for left-to-right layout; in RTL the horizontal side
/// is mirrored, so a `TopLeft` popover that hangs from the trigger's start
/// edge hangs from its right edge instead.
pub fn logical_anchor(anchor: Anchor, direction: LayoutDirection) -> Anchor {
    if !direction.is_rtl() {
        return anchor;
    }
    match anchor {
        Anchor::TopLeft => Anchor::TopRight,
        Anchor::TopRight => Anchor::TopLeft,
        Anchor::BottomLeft => Anchor::BottomRight,
        Anchor::BottomRight => Anchor::BottomLeft,
        Anchor::LeftCenter => Anchor::RightCenter,
        Anchor::RightCenter => Anchor::LeftCenter,
        Anchor::TopCenter | Anchor::BottomCenter => anchor,
    }
}

/// The side of the trigger a popup hanging by `anchor` opens on, and its alignment along that side.
///
/// The side is physical, so it comes from the anchor mirrored for `direction`; the alignment stays logical, since
/// [`Positioner`] mirrors `Start` and `End` itself.
fn anchor_side(anchor: Anchor, direction: LayoutDirection) -> (Placement, Align) {
    let placement = match logical_anchor(anchor, direction) {
        Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => Placement::Bottom,
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => Placement::Top,
        Anchor::LeftCenter => Placement::Right,
        Anchor::RightCenter => Placement::Left,
    };
    let align = match anchor {
        Anchor::TopLeft | Anchor::BottomLeft => Align::Start,
        Anchor::TopRight | Anchor::BottomRight => Align::End,
        Anchor::TopCenter | Anchor::BottomCenter | Anchor::LeftCenter | Anchor::RightCenter => {
            Align::Center
        }
    };
    (placement, align)
}

/// Keeps a popup list's active row in view: call it whenever the active row may change, with the row before and
/// after. Rows are the direct children of the element that `.track_scroll(handle)`s; GPUI scrolls the least that
/// shows the row, at the next prepaint. An unchanged row leaves the scroll alone, so a wheel or finger scroll is not
/// undone.
pub fn follow_active_item(handle: &ScrollHandle, previous: Option<usize>, next: Option<usize>) {
    if let Some(active) = next.filter(|_| next != previous) {
        handle.scroll_to_item(active);
    }
}

impl Styled for Popup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for Popup {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Popup {}

impl RenderOnce for Popup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id, "anchor"), cx, |_, _| PopupAnchorState::default());
        let (placement, align) = anchor_side(self.anchor, LayoutDirection::global(cx));
        let overlay_margin = cx.theme().size.overlay_margin;
        let trigger_bounds = Rc::new(Cell::new(state.read(cx).bounds.unwrap_or_default()));
        let offset = self.offset;

        // A closed popup places nothing: it notes its trigger's bounds, for when
        // it opens, without asking for another frame. An open one is capped by
        // them, so new bounds (the first, or the trigger moved) ask for one.
        let has_content = self.content.is_some();
        let root = self
            .base
            .child(self.trigger)
            .child(measure({
                let state = state.clone();
                let trigger_bounds = trigger_bounds.clone();
                move |bounds, _, cx| {
                    trigger_bounds.set(bounds);
                    let changed =
                        state.update(cx, |state, _| state.bounds.replace(bounds) != Some(bounds));
                    changed && has_content
                }
            }))
            .refine_style(&self.style);

        let Some(content) = self.content else {
            return root;
        };
        let Some(anchor) = state.read(cx).bounds else {
            return root;
        };

        // Capped before it is measured, from the trigger's last bounds, so the content can shrink and scroll in this
        // frame: on the side the positioner then picks, it fits.
        let max = max_size(
            anchor,
            placement,
            offset,
            window.viewport_size(),
            window_margin(window, overlay_margin, self.boundary),
        );
        let positioner = Positioner::side(trigger_bounds.get())
            .placement(placement)
            .align(align)
            .offset(offset)
            .tracked_trigger_bounds(trigger_bounds.clone());
        let positioner = match self.boundary {
            Some(boundary) => positioner.boundary(boundary),
            None => positioner,
        };
        let positioner = if let Some(callback) = self.on_position {
            positioner.on_position(move |position| callback(position, trigger_bounds.get()))
        } else {
            positioner
        };
        root.child(
            deferred(
                positioner
                    .margin(overlay_margin)
                    // The host blocks the mouse, so no caller has to remember:
                    // what a popup covers belongs to the popup.
                    .occlude()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .max_w(max.width)
                            .max_h(max.height)
                            .child(content),
                    ),
            )
            .with_priority(POPUP_PRIORITY),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::init_with_theme;
    use gpui::{Context, Render, px};

    #[test]
    fn resolved_corner_preserves_existing_anchor_math() {
        let bounds = Bounds {
            origin: Point::new(px(100.), px(100.)),
            size: gpui::Size::new(px(200.), px(50.)),
        };
        // The point on the trigger that the anchor names: each edge and centre of the trigger itself.
        let rows = [
            (Anchor::TopCenter, Point::new(px(200.), px(100.))),
            (Anchor::BottomLeft, Point::new(px(100.), px(150.))),
            (Anchor::BottomCenter, Point::new(px(200.), px(150.))),
            (Anchor::BottomRight, Point::new(px(300.), px(150.))),
            (Anchor::LeftCenter, Point::new(px(100.), px(125.))),
            (Anchor::RightCenter, Point::new(px(300.), px(125.))),
        ];
        for (anchor, expected) in rows {
            assert_eq!(
                Popup::resolved_corner(anchor, bounds),
                expected,
                "{anchor:?}"
            );
        }
    }

    #[test]
    fn rtl_mirrors_the_horizontal_side_of_the_anchor() {
        let rtl = LayoutDirection::Rtl;
        assert_eq!(logical_anchor(Anchor::TopLeft, rtl), Anchor::TopRight);
        assert_eq!(logical_anchor(Anchor::BottomRight, rtl), Anchor::BottomLeft);
        assert_eq!(logical_anchor(Anchor::LeftCenter, rtl), Anchor::RightCenter);
        assert_eq!(logical_anchor(Anchor::TopCenter, rtl), Anchor::TopCenter);
        assert_eq!(
            logical_anchor(Anchor::TopLeft, LayoutDirection::Ltr),
            Anchor::TopLeft
        );
    }

    struct Harness;

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // In a block, so the trigger is its own size and not the whole window.
            div().child(
                Popup::new(
                    "popup",
                    div()
                        .debug_selector(|| "popup-trigger".into())
                        .size(px(100.)),
                )
                .content(
                    div()
                        .debug_selector(|| "popup-content".into())
                        .size(px(20.)),
                ),
            )
        }
    }

    /// A caller that styles its own surface — a hover card, a dropdown — does
    /// not have to remember to block the mouse. The host does it, so the panel
    /// a popup covers stops reacting to a pointer that is over the popup.
    struct OcclusionHarness {
        background_hovered: Rc<Cell<bool>>,
        content_hovered: Rc<Cell<bool>>,
    }

    impl Render for OcclusionHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let background = self.background_hovered.clone();
            let content = self.content_hovered.clone();
            div()
                .relative()
                .size(px(200.))
                .child(
                    div()
                        .id("background")
                        .absolute()
                        .size_full()
                        .on_mouse_move(move |_, _, _| background.set(true)),
                )
                .child(
                    Popup::new("popup", div().size(px(100.))).content(
                        div()
                            .id("content")
                            .size(px(40.))
                            .on_mouse_move(move |_, _, _| content.set(true)),
                    ),
                )
        }
    }

    #[gpui::test]
    fn the_popup_surface_blocks_the_panel_it_covers(cx: &mut gpui::TestAppContext) {
        cx.update(init_with_theme);
        let background_hovered = Rc::new(Cell::new(false));
        let content_hovered = Rc::new(Cell::new(false));
        let (_, window) = cx.add_window_view({
            let background_hovered = background_hovered.clone();
            let content_hovered = content_hovered.clone();
            move |_, _| OcclusionHarness {
                background_hovered,
                content_hovered,
            }
        });
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, cx| window.draw(cx).clear(cx));

        window.simulate_mouse_move(
            gpui::point(px(20.), px(110.)),
            None,
            gpui::Modifiers::default(),
        );
        assert!(!background_hovered.get());
        // The surface blocks what is behind it, not its own content: the
        // hitbox goes in ahead of the children, never over them.
        assert!(content_hovered.get());

        // The same pointer outside the surface still reaches the panel, so the
        // assertion above is about occlusion and not a dead listener.
        window.simulate_mouse_move(
            gpui::point(px(150.), px(180.)),
            None,
            gpui::Modifiers::default(),
        );
        assert!(background_hovered.get());
    }

    /// A popup that may open later.
    struct ClosedHarness {
        open: bool,
    }

    impl Render for ClosedHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let popup = Popup::new(
                "popup",
                div()
                    .debug_selector(|| "popup-trigger".into())
                    .size(px(100.)),
            );
            div().child(if self.open {
                popup.content(
                    div()
                        .debug_selector(|| "popup-content".into())
                        .size(px(20.)),
                )
            } else {
                popup
            })
        }
    }

    /// A closed popup notes its trigger's bounds without asking for another
    /// frame: a list of rows holding closed popups is not drawn again for
    /// each row that shows. Opened, it places its content at once.
    #[gpui::test]
    fn a_closed_popup_asks_for_no_frame_and_opens_at_once(cx: &mut gpui::TestAppContext) {
        cx.update(init_with_theme);
        let (view, window) = cx.add_window_view(|_, _| ClosedHarness { open: false });
        window.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(window.simulate_next_frame(cx), 0, "no frame was asked for");
        });

        view.update(window, |harness, cx| {
            harness.open = true;
            cx.notify();
        });
        window.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            window
                .debug_bounds("popup-content")
                .expect("content drawn")
                .size,
            gpui::Size::new(px(20.), px(20.))
        );
    }

    /// A 100 × 40 trigger `top` px down a 1920 × 1080 window, its popup a scrolling surface over content
    /// `content_height` tall.
    struct PlacedHarness {
        top: f32,
        content_height: f32,
    }

    impl Render for PlacedHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().pt(px(self.top)).child(
                Popup::new(
                    "popup",
                    div()
                        .debug_selector(|| "popup-trigger".into())
                        .w(px(100.))
                        .h(px(40.)),
                )
                .content(
                    div()
                        .id("surface")
                        .debug_selector(|| "popup-content".into())
                        .overflow_y_scroll()
                        .child(div().w(px(80.)).h(px(self.content_height))),
                ),
            )
        }
    }

    /// Placement and size of a popup by where its trigger sits: it opens below, flips above when only that side has
    /// room (it was pushed up over its own trigger before), and a surface taller than the room is capped there and
    /// scrolls instead of running off the window. The theme's overlay margin is 8 px.
    #[gpui::test]
    fn the_popup_flips_and_caps_its_content_at_the_room_left(cx: &mut gpui::TestAppContext) {
        cx.update(init_with_theme);
        // (name, trigger top, content height, expected content top, expected content height)
        let rows = [
            ("room below: opens below", 100., 200., 140., 200.),
            ("no room below: flips above", 1000., 200., 800., 200.),
            (
                "too tall for either side: capped below",
                500.,
                2000.,
                540.,
                532.,
            ),
            (
                "too tall, more room above: capped above",
                700.,
                2000.,
                8.,
                692.,
            ),
        ];
        for (name, top, content_height, content_top, height) in rows {
            let (_, window) = cx.add_window_view(move |_, _| PlacedHarness {
                top,
                content_height,
            });
            window.update(|window, cx| window.draw(cx).clear(cx));
            window.update(|window, cx| window.draw(cx).clear(cx));
            let content = window.debug_bounds("popup-content").expect("content drawn");
            assert_eq!(content.top(), px(content_top), "{name}");
            assert_eq!(content.size.height, px(height), "{name}");
        }
    }

    /// The on-screen keyboard covers the bottom 400 px: a dropdown under a field it would cover flips above it, and
    /// opens below again once the keyboard goes.
    #[gpui::test]
    fn the_popup_opens_above_the_on_screen_keyboard(cx: &mut gpui::TestAppContext) {
        cx.update(init_with_theme);
        let (_, window) = cx.add_window_view(|_, _| PlacedHarness {
            top: 600.,
            content_height: 200.,
        });
        let keyboard = |bottom: f32| gpui::WindowInsets {
            ime: gpui::Edges {
                bottom: px(bottom),
                ..Default::default()
            },
            ..Default::default()
        };
        // (keyboard height, expected content top)
        for (height, top) in [(0., 640.), (400., 400.), (0., 640.)] {
            window.simulate_insets_change(keyboard(height));
            window.update(|window, cx| window.draw(cx).clear(cx));
            window.update(|window, cx| window.draw(cx).clear(cx));
            let content = window.debug_bounds("popup-content").expect("content drawn");
            assert_eq!(content.top(), px(top), "keyboard {height}");
        }
    }

    #[test]
    fn the_anchor_names_the_side_and_the_alignment() {
        use LayoutDirection::{Ltr, Rtl};
        // (anchor, direction, side, alignment): RTL mirrors the side, the positioner mirrors the alignment.
        let rows = [
            (Anchor::TopLeft, Ltr, Placement::Bottom, Align::Start),
            (Anchor::TopCenter, Ltr, Placement::Bottom, Align::Center),
            (Anchor::TopRight, Ltr, Placement::Bottom, Align::End),
            (Anchor::BottomLeft, Ltr, Placement::Top, Align::Start),
            (Anchor::BottomCenter, Ltr, Placement::Top, Align::Center),
            (Anchor::BottomRight, Ltr, Placement::Top, Align::End),
            (Anchor::LeftCenter, Ltr, Placement::Right, Align::Center),
            (Anchor::RightCenter, Ltr, Placement::Left, Align::Center),
            (Anchor::TopLeft, Rtl, Placement::Bottom, Align::Start),
            (Anchor::LeftCenter, Rtl, Placement::Left, Align::Center),
            (Anchor::RightCenter, Rtl, Placement::Right, Align::Center),
        ];
        for (anchor, direction, side, align) in rows {
            assert_eq!(
                anchor_side(anchor, direction),
                (side, align),
                "{anchor:?} {direction:?}"
            );
        }
    }

    #[gpui::test]
    fn trigger_capture_enables_deferred_content_on_the_next_frame(cx: &mut gpui::TestAppContext) {
        cx.update(init_with_theme);
        let (_, window) = cx.add_window_view(|_, _| Harness);
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, cx| window.draw(cx).clear(cx));

        assert_eq!(
            window
                .debug_bounds("popup-trigger")
                .expect("trigger drawn")
                .size,
            gpui::Size::new(px(100.), px(100.))
        );
        assert_eq!(
            window
                .debug_bounds("popup-content")
                .expect("content drawn")
                .size,
            gpui::Size::new(px(20.), px(20.))
        );
    }
}
