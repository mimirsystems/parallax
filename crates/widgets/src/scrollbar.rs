// Ported from longbridge/gpui-kit crates/base/src/scrollbar.rs @ 57db94a: `ScrollbarHandle` and its impls for
// `ScrollHandle`, `UniformListScrollHandle` and `ListState`, `ScrollbarMode`, `ThumbGeometry` (and its two tests),
// `wants_visible`, the thumb drag (grab point kept under the pointer) and the hover expansion. Copyright 2024 - 2026
// Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the hand-written `Element` (the bar is divs and canvases here), `ScrollbarStyles`/`ScrollbarMotion`
// (replaced by the styling contract: `ScrollbarPart`, `ScrollbarMotion` on parallax-motion), the entrance slide,
// `max_fps` drag throttling, placement other than the trailing edges, explicit viewport bounds. Changed: a click on
// the track pages toward it (the platforms' default) instead of jumping the thumb there; the show mode defaults per
// pointer type from one table; a finger claims the thumb.

//! A scrollbar for any GPUI scroll container: a track and a thumb on the trailing edge (the left in right-to-left
//! layouts) and the bottom, dragged by mouse or finger, the track paging on a click, shown always or while scrolling
//! and hovered. See docs/widgets-scrollbar.md.

use std::{rc::Rc, time::Duration};

use gpui::{
    App, Axis, Bounds, DispatchPhase, Entity, HitboxBehavior, Hsla, InteractiveElement as _,
    IntoElement, ListState, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels,
    Point, RenderOnce, ScrollHandle, Size, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Task, TouchDragEvent, TouchDragStart, TouchPhase, UniformListScrollHandle, Window,
    canvas, div, prelude::FluentBuilder as _, px,
};
use parallax_motion::{Motion, Transition};
use web_time::Instant;

use crate::part_draw::triangle;
use crate::pointer::Holder;
use crate::{
    ActiveTheme as _, Customize, LayoutDirection, MotionTokens, Placement, State, StyleSheet,
    StyledExt as _,
};

/// A scroll position a scrollbar reads and sets (gpui-kit's `ScrollbarHandle`).
pub trait ScrollbarHandle: 'static {
    /// Bounds of the viewport the scrollbar overlays.
    fn viewport_bounds(&self) -> Bounds<Pixels>;
    /// The current offset (negative going down and right).
    fn offset(&self) -> Point<Pixels>;
    /// Moves the content.
    fn set_offset(&self, offset: Point<Pixels>);
    /// The full size of the content, including padding.
    fn content_size(&self) -> Size<Pixels>;
    /// Called when the thumb starts being dragged.
    fn start_drag(&self) {}
    /// Called when the thumb is let go.
    fn end_drag(&self) {}
}

impl ScrollbarHandle for ScrollHandle {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        (self.max_offset() + self.bounds().size.into()).into()
    }
}

impl ScrollbarHandle for UniformListScrollHandle {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.borrow().base_handle.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.0.borrow().base_handle.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.0.borrow_mut().base_handle.set_offset(offset)
    }

    fn content_size(&self) -> Size<Pixels> {
        let base_handle = &self.0.borrow().base_handle;
        (base_handle.max_offset() + base_handle.bounds().size.into()).into()
    }
}

impl ScrollbarHandle for ListState {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        ListState::viewport_bounds(self)
    }

    fn offset(&self) -> Point<Pixels> {
        self.scroll_px_offset_for_scrollbar()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.set_offset_from_scrollbar(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        self.viewport_bounds().size + self.max_offset_for_scrollbar().into()
    }

    fn start_drag(&self) {
        self.scrollbar_drag_started();
    }

    fn end_drag(&self) {
        self.scrollbar_drag_ended();
    }
}

/// When a scrollbar shows (gpui-kit's `ScrollbarMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarMode {
    /// While scrolling, fading out after the theme's idle time (an overlay scroller).
    Scrolling,
    /// While the pointer is over the scroll view, and while scrolling.
    Hover,
    /// Always.
    Always,
}

impl ScrollbarMode {
    /// Pointer type → mode, when the app picks none: a finger gets the auto-hiding overlay scroller (iOS, Android),
    /// a mouse or pen an always-visible bar it can grab (desktops). To change a row, edit it here.
    pub fn for_pointer(touch: bool) -> Self {
        match touch {
            true => ScrollbarMode::Scrolling,
            false => ScrollbarMode::Always,
        }
    }
}

/// gpui-kit's `wants_visible`: shown always, while dragged, while hovered in hover mode, or within `idle` of the
/// last scroll.
pub(crate) fn wants_visible(
    mode: ScrollbarMode,
    hovered: bool,
    dragging: bool,
    last_scroll: Option<Instant>,
    idle: Duration,
    now: Instant,
) -> bool {
    mode == ScrollbarMode::Always
        || dragging
        || (mode == ScrollbarMode::Hover && hovered)
        || last_scroll.is_some_and(|last| now.saturating_duration_since(last) < idle)
}

/// The same longitudinal geometry drives painting, track clicks and dragging (gpui-kit's `ThumbGeometry`).
/// `length` excludes the inset, while `travel` excludes the full logical thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThumbGeometry {
    pub origin: Pixels,
    pub inset: Pixels,
    pub length: Pixels,
    pub travel: Pixels,
    pub extent: Pixels,
}

impl ThumbGeometry {
    pub fn new(
        origin: Pixels,
        track_size: Pixels,
        viewport_size: Pixels,
        content: Pixels,
        margin_end: Pixels,
        inset: Pixels,
        min_length: Pixels,
    ) -> Self {
        let track = (track_size - margin_end).max(px(0.));
        let logical_length = (viewport_size / content * track).max(min_length).min(track);
        let inset = inset.clamp(px(0.), logical_length / 2.);
        Self {
            origin,
            inset,
            length: logical_length - inset * 2.,
            travel: track - logical_length,
            extent: content - viewport_size,
        }
    }

    /// Where the thumb starts for a scroll `offset`.
    pub fn start(self, offset: Pixels) -> Pixels {
        self.origin + self.inset + (-offset / self.extent).clamp(0., 1.) * self.travel
    }

    /// The scroll offset that puts the thumb, grabbed `grab` from its start, under `position`.
    pub fn offset(self, position: Pixels, grab: Pixels) -> Pixels {
        if self.travel <= px(0.) {
            return px(0.);
        }
        -self.extent * ((position - self.origin - self.inset - grab) / self.travel).clamp(0., 1.)
    }
}

/// A click on the track: one page (the viewport less a line, as browsers) toward the click, clamped.
pub(crate) fn page_toward(
    offset: Pixels,
    thumb_start: Pixels,
    click: Pixels,
    viewport: Pixels,
    extent: Pixels,
) -> Pixels {
    let page = (viewport * 0.9).max(px(1.));
    let to = match click < thumb_start {
        true => offset + page,
        false => offset - page,
    };
    to.clamp(-extent.max(px(0.)), px(0.))
}

/// G28: what a click on a scrollbar arrow scrolls, a line (browsers' and Windows' 40 px wheel notch).
pub(crate) const ARROW_LINE: Pixels = px(40.);

/// A click on an arrow: one line toward the start (`true`, offset up toward zero) or the end, clamped.
pub(crate) fn line_toward(offset: Pixels, toward_start: bool, extent: Pixels) -> Pixels {
    let to = match toward_start {
        true => offset + ARROW_LINE,
        false => offset - ARROW_LINE,
    };
    to.clamp(-extent.max(px(0.)), px(0.))
}

/// Whether a widget that scrolls shows a scrollbar: its `.scrollbar(…)` builder takes one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scrollbars {
    /// Shown by the pointer type's row ([`ScrollbarMode::for_pointer`]).
    #[default]
    Auto,
    /// Shown in this mode.
    Mode(ScrollbarMode),
    /// None.
    Hidden,
}

impl Scrollbars {
    /// The scrollbar for `handle` this setting asks for, filling its parent.
    pub fn bar(
        self,
        id: impl Into<gpui::ElementId>,
        handle: &(impl ScrollbarHandle + Clone),
        axis: ScrollbarAxis,
    ) -> Option<Scrollbar> {
        let bar = Scrollbar::new(id, handle).axis(axis);
        match self {
            Scrollbars::Auto => Some(bar),
            Scrollbars::Mode(mode) => Some(bar.mode(mode)),
            Scrollbars::Hidden => None,
        }
    }
}

/// A scrollbar's pieces, for [`Scrollbar::part`] and [`Scrollbar::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScrollbarPart {
    /// The track (its background shows only in `Always` mode by default).
    Track,
    /// The thumb.
    Thumb,
    /// G28: the arrow at the start of the track, shown on hover.
    ArrowStart,
    /// G28: the arrow at the end of the track, shown on hover.
    ArrowEnd,
}

/// The transitions a scrollbar runs; defaults from `theme.motion`.
#[derive(Clone)]
#[non_exhaustive]
pub struct ScrollbarMotion {
    /// Fading in (`theme.motion.open`).
    pub show: Transition,
    /// Fading out after the idle time (`theme.motion.close`).
    pub hide: Transition,
    /// The thumb widening under the pointer (`theme.motion.hover`).
    pub expand: Transition,
}

impl ScrollbarMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            show: motion.open.clone(),
            hide: motion.close.clone(),
            expand: motion.hover.clone(),
        }
    }

    /// Sets how the bar fades in.
    pub fn show(mut self, transition: impl Into<Transition>) -> Self {
        self.show = transition.into();
        self
    }

    /// Sets how the bar fades out after the idle time.
    pub fn hide(mut self, transition: impl Into<Transition>) -> Self {
        self.hide = transition.into();
        self
    }

    /// Sets how the thumb widens under the pointer.
    pub fn expand(mut self, transition: impl Into<Transition>) -> Self {
        self.expand = transition.into();
        self
    }
}

/// Which bars a scrollbar draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarAxis {
    /// A vertical bar only.
    Vertical,
    /// A horizontal bar only.
    Horizontal,
    /// Both bars.
    Both,
}

impl ScrollbarAxis {
    fn axes(self) -> &'static [Axis] {
        match self {
            ScrollbarAxis::Vertical => &[Axis::Vertical],
            ScrollbarAxis::Horizontal => &[Axis::Horizontal],
            ScrollbarAxis::Both => &[Axis::Vertical, Axis::Horizontal],
        }
    }
}

/// A thumb drag: whose it is, the axis, where on the thumb it was grabbed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    by: Holder,
    axis: Axis,
    grab: Pixels,
}

/// Per-scrollbar state kept across frames.
struct ScrollbarState {
    last_offset: Point<Pixels>,
    last_scroll: Option<Instant>,
    hovered: bool,
    thumb_hovered: Option<Axis>,
    drag: Option<Drag>,
    opacity: Motion<f32>,
    shown: bool,
    width: Motion<f32>,
    expanded: bool,
    /// This frame's thumb geometry per axis (vertical, horizontal), for a drag the window follows.
    geometry: [Option<ThumbGeometry>; 2],
    _idle: Option<Task<()>>,
}

fn axis_slot(axis: Axis) -> usize {
    match axis {
        Axis::Vertical => 0,
        Axis::Horizontal => 1,
    }
}

/// A scrollbar over a scroll container: put it as an absolutely positioned child next to (or inside) the scrolled
/// element, sized to the same box (`Scrollbar::new(&handle)` fills its parent). [`ScrollView`](crate::ScrollView)
/// and [`VirtualList`](crate::VirtualList) take one with `.scrollbar(…)`.
///
/// Screen readers never see it: the scroll container's own node reports the position and takes the scroll actions
/// (as UIKit, Android and the web leave scroll indicators out of the tree).
#[derive(IntoElement)]
pub struct Scrollbar {
    id: gpui::ElementId,
    handle: Rc<dyn ScrollbarHandle>,
    axis: ScrollbarAxis,
    mode: Option<ScrollbarMode>,
    style: StyleRefinement,
    parts: StyleSheet<ScrollbarPart>,
    motion: Option<Customize<ScrollbarMotion>>,
}

impl Scrollbar {
    /// A vertical scrollbar for `handle`.
    pub fn new(id: impl Into<gpui::ElementId>, handle: &(impl ScrollbarHandle + Clone)) -> Self {
        Self {
            id: id.into(),
            handle: Rc::new(handle.clone()),
            axis: ScrollbarAxis::Vertical,
            mode: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
        }
    }

    /// Sets which bars it draws. The default is vertical.
    pub fn axis(mut self, axis: ScrollbarAxis) -> Self {
        self.axis = axis;
        self
    }

    /// When it shows; default by pointer type ([`ScrollbarMode::for_pointer`]).
    pub fn mode(mut self, mode: ScrollbarMode) -> Self {
        self.mode = Some(mode);
        self
    }
}

crate::state_style::stylable!(
    Scrollbar,
    ScrollbarPart,
    parts,
    "Refines `part` in `state`: `Hovered` (the pointer on the thumb), `Pressed` (dragging).",
    ScrollbarMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl Styled for Scrollbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The geometry of one bar this frame: its track along the viewport's edge, and its thumb.
fn bar_geometry(
    axis: Axis,
    viewport: Bounds<Pixels>,
    content: Size<Pixels>,
    thickness: Pixels,
    both: bool,
    min_thumb: Pixels,
    arrow: Pixels,
) -> Option<ThumbGeometry> {
    let (view, total, origin, length) = match axis {
        Axis::Vertical => (
            viewport.size.height,
            content.height,
            viewport.top(),
            viewport.size.height,
        ),
        Axis::Horizontal => (
            viewport.size.width,
            content.width,
            viewport.left(),
            viewport.size.width,
        ),
    };
    // G28: the arrows take the track's ends, so the thumb travels between them.
    let (origin, length) = (origin + arrow, length - arrow * 2.);
    // Nothing to scroll: no bar (gpui-kit's `no_overflow_has_no_interactive_track`).
    (total > view + px(0.5)).then(|| {
        let margin_end = if both { thickness } else { px(0.) };
        ThumbGeometry::new(origin, length, view, total, margin_end, px(0.), min_thumb)
    })
}

impl RenderOnce for Scrollbar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.scrollbar.then(&self.parts);
        let theme = cx.theme();
        let (colors, lists) = (theme.colors, theme.lists);
        let reduce_motion = theme.motion.reduce_motion;
        let motion = ScrollbarMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let mode = self
            .mode
            .unwrap_or_else(|| ScrollbarMode::for_pointer(window.last_input_was_touch()));
        let rtl = LayoutDirection::global(cx).is_rtl();
        let handle = self.handle.clone();
        let now = cx.background_executor().now();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ScrollbarState {
            last_offset: handle.offset(),
            last_scroll: None,
            hovered: false,
            thumb_hovered: None,
            drag: None,
            // An always-visible bar is there from the first frame; the others appear on a scroll.
            opacity: Motion::new(f32::from(u8::from(mode == ScrollbarMode::Always)))
                .with_reduce_motion(reduce_motion),
            shown: mode == ScrollbarMode::Always,
            width: Motion::new(f32::from(lists.scrollbar_thumb)).with_reduce_motion(reduce_motion),
            expanded: false,
            geometry: [None, None],
            _idle: None,
        });

        // A scroll since the last frame keeps the bar up for the idle time; a timer redraws when it runs out.
        let offset = handle.offset();
        let (opacity, width, drag, thumb_hovered) = state.update(cx, |state, cx| {
            if offset != state.last_offset {
                state.last_offset = offset;
                state.last_scroll = Some(now);
                let idle = lists.scrollbar_idle;
                state._idle = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(idle).await;
                    this.update(cx, |_, cx| cx.notify()).ok();
                }));
            }
            let visible = wants_visible(
                mode,
                state.hovered,
                state.drag.is_some(),
                state.last_scroll,
                lists.scrollbar_idle,
                now,
            );
            if visible != state.shown {
                state.shown = visible;
                let (target, transition) = match visible {
                    true => (1., motion.show.clone()),
                    false => (0., motion.hide.clone()),
                };
                state.opacity.to(target, transition);
            }
            let expanded = state.thumb_hovered.is_some() || state.drag.is_some();
            if expanded != state.expanded {
                state.expanded = expanded;
                let target = match expanded {
                    true => lists.scrollbar_thumb_active,
                    false => lists.scrollbar_thumb,
                };
                state.width.to(f32::from(target), motion.expand.clone());
            }
            (
                state.opacity.sample(window, cx),
                px(state.width.sample(window, cx)),
                state.drag,
                state.thumb_hovered,
            )
        });

        let viewport = handle.viewport_bounds();
        let content = handle.content_size();
        let thickness = lists.scrollbar_thumb_active + lists.scrollbar_inset * 2.;
        let both = self.axis == ScrollbarAxis::Both;
        let arrow = cx.theme().parts.scrollbar_arrows.size;
        // G28: the arrows show while the pointer is over the view or drags the thumb.
        let arrows = (arrow > px(0.) && (state.read(cx).hovered || drag.is_some()))
            .then_some((arrow, colors.muted_foreground));
        let geometries = [Axis::Vertical, Axis::Horizontal].map(|axis| {
            let shown = self.axis.axes().contains(&axis);
            shown
                .then(|| {
                    bar_geometry(
                        axis,
                        viewport,
                        content,
                        thickness,
                        both,
                        lists.scrollbar_min_thumb,
                        arrow,
                    )
                })
                .flatten()
        });
        state.update(cx, |state, _| state.geometry = geometries);
        let bars = self.axis.axes().iter().filter_map(|&axis| {
            let geometry = geometries[axis_slot(axis)]?;
            let along = match axis {
                Axis::Vertical => offset.y,
                Axis::Horizontal => offset.x,
            };
            let start = geometry.start(along);
            let edge = match axis {
                Axis::Vertical => viewport.top(),
                Axis::Horizontal => viewport.left(),
            };
            let states: Vec<State> = [
                (thumb_hovered == Some(axis)).then_some(State::Hovered),
                drag.is_some_and(|drag| drag.axis == axis)
                    .then_some(State::Pressed),
            ]
            .into_iter()
            .flatten()
            .collect();
            Some(bar(
                axis,
                geometry,
                start - edge,
                arrows,
                width,
                thickness,
                lists.scrollbar_inset,
                rtl,
                mode,
                colors.muted_foreground,
                colors.muted,
                &self.parts,
                &states,
                state.clone(),
                handle.clone(),
                viewport,
            ))
        });
        let interactive = opacity > 0.01;
        div()
            .id(self.id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .opacity(opacity)
            .aria_hidden(true)
            .when(interactive, |this| this.children(bars))
            .child(listeners(state, handle))
            .refine_style(&self.style)
    }
}

/// One bar: its track and thumb, positioned in the overlay (which covers the viewport).
#[allow(clippy::too_many_arguments)]
fn bar(
    axis: Axis,
    geometry: ThumbGeometry,
    thumb_start: Pixels,
    arrows: Option<(Pixels, Hsla)>,
    width: Pixels,
    thickness: Pixels,
    inset: Pixels,
    rtl: bool,
    mode: ScrollbarMode,
    thumb_color: Hsla,
    track_color: Hsla,
    parts: &StyleSheet<ScrollbarPart>,
    states: &[State],
    state: Entity<ScrollbarState>,
    handle: Rc<dyn ScrollbarHandle>,
    viewport: Bounds<Pixels>,
) -> gpui::Stateful<gpui::Div> {
    let thumb_length = geometry.length;
    let thumb = div()
        .debug_selector(|| "scrollbar-thumb".into())
        .absolute()
        .rounded(width / 2.)
        .bg(thumb_color)
        .map(|this| match axis {
            Axis::Vertical => this.top(thumb_start).h(thumb_length).w(width),
            Axis::Horizontal => this.left(thumb_start).w(thumb_length).h(width),
        })
        .map(|this| match (axis, rtl) {
            (Axis::Vertical, false) => this.right(inset),
            (Axis::Vertical, true) => this.left(inset),
            (Axis::Horizontal, _) => this.bottom(inset),
        })
        .refine_style(&parts.resolve(ScrollbarPart::Thumb, states));
    div()
        .id(match axis {
            Axis::Vertical => "scrollbar-vertical",
            Axis::Horizontal => "scrollbar-horizontal",
        })
        .absolute()
        .when(mode == ScrollbarMode::Always, |this| this.bg(track_color))
        .map(|this| match axis {
            Axis::Vertical => this.top_0().bottom_0().w(thickness),
            Axis::Horizontal => this.left_0().right_0().h(thickness),
        })
        .map(|this| match (axis, rtl) {
            (Axis::Vertical, false) => this.right_0(),
            (Axis::Vertical, true) => this.left_0(),
            (Axis::Horizontal, _) => this.bottom_0(),
        })
        .on_hover({
            let state = state.clone();
            move |hovered, _, cx| {
                state.update(cx, |state, cx| {
                    state.thumb_hovered = hovered.then_some(axis);
                    cx.notify();
                })
            }
        })
        // A press on the thumb grabs it; elsewhere on the track it pages toward the press.
        .on_mouse_down(MouseButton::Left, {
            let (state, handle) = (state.clone(), handle.clone());
            move |event, window, cx| {
                cx.stop_propagation();
                if (state.read(cx).drag).is_some_and(|drag| drag.by.blocks(window)) {
                    return;
                }
                let by = Holder::current(window);
                let pointer = along(axis, event.position);
                let offset = handle.offset();
                let current = along(axis, offset);
                let start = geometry.start(current);
                let on_thumb = on_thumb(geometry, pointer, current);
                match on_thumb {
                    true => {
                        handle.start_drag();
                        state.update(cx, |state, cx| {
                            state.drag = Some(Drag {
                                by,
                                axis,
                                grab: pointer - start,
                            });
                            cx.notify();
                        });
                    }
                    false => {
                        let view = match axis {
                            Axis::Vertical => viewport.size.height,
                            Axis::Horizontal => viewport.size.width,
                        };
                        let to = page_toward(current, start, pointer, view, geometry.extent);
                        handle.set_offset(with_along(axis, offset, to));
                        state.update(cx, |_, cx| cx.notify());
                    }
                }
            }
        })
        .child(thumb)
        .children(
            arrows
                .map(|(size, color)| {
                    let arrow = |part, toward_start: bool| {
                        let toward = match (axis, toward_start) {
                            (Axis::Vertical, true) => Placement::Top,
                            (Axis::Vertical, false) => Placement::Bottom,
                            (Axis::Horizontal, true) => Placement::Left,
                            (Axis::Horizontal, false) => Placement::Right,
                        };
                        let (state, handle) = (state.clone(), handle.clone());
                        div()
                            .debug_selector(move || format!("scrollbar-arrow-{toward_start}"))
                            .absolute()
                            .flex()
                            .items_center()
                            .justify_center()
                            .map(|this| match (axis, toward_start) {
                                (Axis::Vertical, true) => this.top_0().h(size).w_full(),
                                (Axis::Vertical, false) => this.bottom_0().h(size).w_full(),
                                (Axis::Horizontal, true) => this.left_0().w(size).h_full(),
                                (Axis::Horizontal, false) => this.right_0().w(size).h_full(),
                            })
                            .child(triangle(toward, 0., color).size(size * 0.4))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.stop_propagation();
                                let offset = handle.offset();
                                let to =
                                    line_toward(along(axis, offset), toward_start, geometry.extent);
                                handle.set_offset(with_along(axis, offset, to));
                                state.update(cx, |_, cx| cx.notify());
                            })
                            .refine_style(&parts.resolve(part, states))
                    };
                    [
                        arrow(ScrollbarPart::ArrowStart, true),
                        arrow(ScrollbarPart::ArrowEnd, false),
                    ]
                })
                .into_iter()
                .flatten(),
        )
        // A finger on the thumb claims the touch and drags it. One on the track stays a tap, which pages as a click
        // does (above), or a pan of the content under it.
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let (state, handle) = (state.clone(), handle.clone());
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        let by = Holder::current(window);
                        let drag = state.read(cx).drag;
                        let dragging = drag.is_some_and(|drag| drag.axis == axis && drag.by == by);
                        let open = drag.is_none_or(|drag| !drag.by.blocks(window));
                        match (event.phase, event.start, dragging) {
                            (TouchPhase::Started, TouchDragStart::Down, _)
                                if open
                                    && hitbox.is_hovered(window)
                                    && !window.default_prevented() =>
                            {
                                let pointer = along(axis, event.start_position);
                                let current = along(axis, handle.offset());
                                if !on_thumb(geometry, pointer, current) {
                                    return;
                                }
                                window.prevent_default();
                                cx.stop_propagation();
                                let start = geometry.start(current);
                                handle.start_drag();
                                state.update(cx, |state, cx| {
                                    state.drag = Some(Drag {
                                        by,
                                        axis,
                                        grab: (pointer - start).max(px(0.)),
                                    });
                                    cx.notify();
                                });
                            }
                            (TouchPhase::Moved, _, true) => {
                                cx.stop_propagation();
                                drag_to(&state, &handle, geometry, event.position, cx);
                            }
                            (TouchPhase::Ended | TouchPhase::Cancelled, _, true) => {
                                cx.stop_propagation();
                                end_drag(&state, &handle, cx);
                            }
                            _ => {}
                        }
                    });
                },
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0(),
        )
        .refine_style(&parts.resolve(ScrollbarPart::Track, states))
}

/// Whether `pointer` is on `geometry`'s thumb, its inset hit padding included.
fn on_thumb(geometry: ThumbGeometry, pointer: Pixels, offset: Pixels) -> bool {
    let start = geometry.start(offset);
    pointer >= start - geometry.inset && pointer <= start + geometry.length + geometry.inset
}

/// The pointer's position (or a scroll offset) along `axis`.
fn along(axis: Axis, position: Point<Pixels>) -> Pixels {
    match axis {
        Axis::Vertical => position.y,
        Axis::Horizontal => position.x,
    }
}

fn with_along(axis: Axis, mut offset: Point<Pixels>, value: Pixels) -> Point<Pixels> {
    match axis {
        Axis::Vertical => offset.y = value,
        Axis::Horizontal => offset.x = value,
    }
    offset
}

fn drag_to(
    state: &Entity<ScrollbarState>,
    handle: &Rc<dyn ScrollbarHandle>,
    geometry: ThumbGeometry,
    position: Point<Pixels>,
    cx: &mut App,
) {
    let Some(drag) = state.read(cx).drag else {
        return;
    };
    let to = geometry.offset(along(drag.axis, position), drag.grab);
    handle.set_offset(with_along(drag.axis, handle.offset(), to));
    state.update(cx, |_, cx| cx.notify());
}

fn end_drag(state: &Entity<ScrollbarState>, handle: &Rc<dyn ScrollbarHandle>, cx: &mut App) {
    handle.end_drag();
    state.update(cx, |state, cx| {
        state.drag = None;
        cx.notify();
    });
}

/// The window-level listeners: the pointer over the scroll view (hover mode), and a mouse dragging a thumb
/// anywhere in the window.
fn listeners(state: Entity<ScrollbarState>, handle: Rc<dyn ScrollbarHandle>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (hover, moving, ending) = (state.clone(), state.clone(), state.clone());
            let (moving_handle, ending_handle) = (handle.clone(), handle.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let inside = bounds.contains(&event.position);
                if hover.read(cx).hovered != inside {
                    hover.update(cx, |state, cx| {
                        state.hovered = inside;
                        cx.notify();
                    });
                }
                let dragging = moving
                    .read(cx)
                    .drag
                    .filter(|drag| drag.by == Holder::current(window))
                    .and_then(|drag| moving.read(cx).geometry[axis_slot(drag.axis)]);
                if let Some(geometry) = dragging
                    && event.pressed_button == Some(MouseButton::Left)
                {
                    drag_to(&moving, &moving_handle, geometry, event.position, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                let own = |drag: Drag| drag.by == Holder::current(window);
                if phase == DispatchPhase::Bubble && ending.read(cx).drag.is_some_and(own) {
                    end_drag(&ending, &ending_handle, cx);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests;
