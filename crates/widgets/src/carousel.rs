// The snap ports flutter/flutter packages/flutter/lib/src/widgets/page_view.dart @ 3.50.1 (`PageScrollPhysics.
// _getTargetPixels`: a release faster than the tolerance velocity moves half a page its way before rounding to a
// page) and packages/flutter/lib/src/widgets/scroll_physics.dart (`toleranceFor`: 1 / (0.050 × device pixel ratio)
// logical pixels per second). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// Behaviour from libadwaita's public `AdwCarousel` and `AdwCarouselIndicatorDots` documentation (read 2026-12-04, see
// third_party/libadwaita/PORTED.md): pages swiped one at a time (`allow-long-swipes` off), dragged with the mouse
// (`allow-mouse-drag`), `spacing`, a spring scroll (`scroll-params`), `page-changed`, and dots whose active one is
// larger and more opaque, the change gradual with the position. libadwaita (LGPL): docs only. Written for
// Parallax on parallax-motion's `Motion` (its least-squares release velocity) and the touch arena as the list row's
// swipe uses it (list.rs).
//
// Dropped: the scroll wheel (`allow-scroll-wheel`), vertical orientation, `reveal-duration`, long swipes. Added: Left
// and Right (mirrored in right to left), Home and End move a page; pages out of view at rest are not built (PageView's
// `cacheExtent` 0), so they have no nodes and no tab stops; a mouse drag starts past a 2 px slop.

//! A carousel: pages side by side, swiped or dragged one at a time and snapping to a page on a spring, with dots
//! showing the position. See docs/widgets-expander-carousel.md.

use gpui::{
    AnyElement, App, Context, ElementId, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, ParentElement,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, TouchDragEvent, TouchDragKind, TouchDragStart, TouchPhase, Window, canvas, div,
    prelude::FluentBuilder as _, px, relative,
};
use parallax_motion::{Motion, Release, Transition};

use crate::{
    ActiveTheme as _, LayoutDirection, MotionTokens, State, StyleSheet, StyledExt as _,
    measure::measure,
    part_draw::ring_style,
    part_style::{apply_part, ring_and_press},
    pointer::{Holder, MOUSE_SLOP},
};

/// A carousel's pieces, for [`Carousel::part`] and [`CarouselDots::part`]; one theme sheet (`theme.styles.carousel`)
/// styles both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CarouselPart {
    /// The clipped box the pages move in.
    Viewport,
    /// Each page's box.
    Page,
    /// The dots' row.
    Dots,
    /// Each dot; the active one is `Selected`.
    Dot,
}

/// The transitions a carousel runs; defaults from `theme.motion`. Change them with [`Carousel::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct CarouselMotion {
    /// The snap to a page after a release, a key or [`CarouselState::scroll_to`] (`theme.motion.swipe`).
    pub snap: Transition,
}

impl CarouselMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            snap: motion.swipe.clone(),
        }
    }

    /// Sets how it snaps to a page.
    pub fn snap(mut self, transition: impl Into<Transition>) -> Self {
        self.snap = transition.into();
        self
    }
}

/// What a [`CarouselState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CarouselEvent {
    /// The page changed (AdwCarousel's `page-changed`): a swipe, a drag, a key or code.
    PageChanged(usize),
}

/// What holds the pages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Drag {
    /// Nothing: the pages rest or snap.
    Idle,
    /// A finger came down and the carousel competes for its horizontal drag (so a tap stays a tap).
    Offered { by: Holder },
    /// The mouse went down at `x`; it drags once it travels [`MOUSE_SLOP`] (so a click on a page stays a click).
    Pressed { by: Holder, x: Pixels },
    /// A pointer or finger drags the pages: `from` is the position (in pages) and `x` the pointer where it began.
    Held { by: Holder, from: f32, x: Pixels },
}

impl Drag {
    fn holder(self) -> Option<Holder> {
        match self {
            Drag::Idle => None,
            Drag::Offered { by } | Drag::Pressed { by, .. } | Drag::Held { by, .. } => Some(by),
        }
    }
}

/// `PageScrollPhysics._getTargetPixels` in pages: a release faster than `tolerance` (pages per second) moves half a
/// page its way, then rounds to a page; kept within one page of `from` (no long swipes) and among `count` pages.
pub(crate) fn target_page(
    position: f32,
    velocity: f32,
    tolerance: f32,
    from: f32,
    count: usize,
) -> usize {
    let page = match (velocity < -tolerance, velocity > tolerance) {
        (true, _) => position - 0.5,
        (false, true) => position + 0.5,
        (false, false) => position,
    };
    let last = count.saturating_sub(1) as f32;
    let start = from.round();
    page.round().clamp(start - 1., start + 1.).clamp(0., last) as usize
}

/// The position (in pages) a drag `dx` from `x` puts the pages at: against the finger (with it in right to left), on
/// pages `width` wide, kept among `count` pages.
pub(crate) fn dragged(from: f32, dx: Pixels, width: Pixels, rtl: bool, count: usize) -> f32 {
    let pages = match width > Pixels::ZERO {
        true => dx / width,
        false => 0.,
    };
    let moved = if rtl { from + pages } else { from - pages };
    moved.clamp(0., count.saturating_sub(1) as f32)
}

/// How active dot `ix` is at `position`: 1 on its page, fading to 0 a page away (AdwCarouselIndicatorDots' gradual
/// change).
pub(crate) fn dot_weight(ix: usize, position: f32) -> f32 {
    (1. - (position - ix as f32).abs()).max(0.)
}

/// Where a key moves the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyMove {
    /// Pages toward the end (negative: toward the start), mirrored in right to left.
    Step(i8),
    /// To the first page.
    First,
    /// To the last page.
    Last,
}

/// The keys a focused carousel takes. Add a key with a row.
const KEYS: [(&str, KeyMove); 4] = [
    ("right", KeyMove::Step(1)),
    ("left", KeyMove::Step(-1)),
    ("home", KeyMove::First),
    ("end", KeyMove::Last),
];

/// The page `key` moves to from `page` among `count`, or `None` for another key.
fn key_page(key: &str, page: usize, count: usize, rtl: bool) -> Option<usize> {
    let (_, key_move) = KEYS.iter().find(|(name, _)| *name == key)?;
    let last = count.saturating_sub(1);
    Some(match *key_move {
        KeyMove::Step(step) => {
            let step = if rtl { -step } else { step };
            page.saturating_add_signed(step as isize).min(last)
        }
        KeyMove::First => 0,
        KeyMove::Last => last,
    })
}

/// A carousel's page, position and drag, held in an `Entity` the app keeps so a [`Carousel`] and its
/// [`CarouselDots`] share them.
pub struct CarouselState {
    page: usize,
    count: usize,
    position: Motion<f32>,
    drag: Drag,
    width: Option<Pixels>,
    focus: FocusHandle,
}

impl EventEmitter<CarouselEvent> for CarouselState {}

impl CarouselState {
    /// On the first page.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let reduce = cx
            .try_global::<crate::Theme>()
            .map_or(parallax_motion::ReduceMotion::System, |theme| {
                theme.motion.reduce_motion
            });
        Self {
            page: 0,
            count: 0,
            position: Motion::new(0.).with_reduce_motion(reduce),
            drag: Drag::Idle,
            width: None,
            focus: cx.focus_handle(),
        }
    }

    /// The page it rests on, or snaps to.
    pub fn page(&self) -> usize {
        self.page
    }

    /// Whether a pointer or finger drags the pages: the person's page wins until the release.
    pub(crate) fn dragging(&self) -> bool {
        matches!(self.drag, Drag::Held { .. })
    }

    /// The position in pages at the last frame, fractional while it moves (AdwCarousel's `position`).
    pub fn position(&self) -> f32 {
        self.position.value()
    }

    /// Snaps to `page` (clamped to the pages there are) on `transition`. Before the first render the page count is
    /// not known: the page is kept, and the render clamps it.
    pub fn scroll_to(
        &mut self,
        page: usize,
        transition: impl Into<Transition>,
        cx: &mut Context<Self>,
    ) {
        let page = match self.count {
            0 => page,
            count => page.min(count - 1),
        };
        self.position.to(page as f32, transition);
        self.land(page, cx);
    }

    fn land(&mut self, page: usize, cx: &mut Context<Self>) {
        if page != self.page {
            self.page = page;
            cx.emit(CarouselEvent::PageChanged(page));
        }
        cx.notify();
    }

    /// A drag let go at `now`: read the release velocity, snap to the page it asks for.
    fn release(
        &mut self,
        transition: Transition,
        scale: f32,
        now: web_time::Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag.holder() != Some(Holder::current(window)) {
            return;
        }
        let from = match self.drag {
            Drag::Held { from, .. } => from,
            // A click that never dragged.
            Drag::Pressed { .. } => {
                self.drag = Drag::Idle;
                return;
            }
            Drag::Idle | Drag::Offered { .. } => return,
        };
        self.drag = Drag::Idle;
        let held = self.position.value();
        self.position
            .release(Release::To(held, transition.clone()), now);
        let width = f32::from(self.width.unwrap_or(px(1.))).max(1.);
        // `toleranceFor`'s velocity, in pages per second.
        let tolerance = 1. / (0.050 * scale) / width;
        let page = target_page(held, self.position.velocity(), tolerance, from, self.count);
        self.position.to(page as f32, transition);
        self.land(page, cx);
    }
}

/// A carousel over a [`CarouselState`], controlled by the user (swipes, mouse drags, keys) and by the app
/// ([`CarouselState::scroll_to`]). Screen readers hear a group named by [`Carousel::accessibility_label`] holding the
/// shown page, a group "Page N of M"; the other pages leave the tree while it rests.
#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    state: Entity<CarouselState>,
    style: StyleRefinement,
    parts: StyleSheet<CarouselPart>,
    pages: Vec<AnyElement>,
    spacing: Pixels,
    label: Option<SharedString>,
    motion: Option<crate::Customize<CarouselMotion>>,
}

impl Carousel {
    /// A carousel with no pages yet; add them as children.
    pub fn new(id: impl Into<ElementId>, state: &Entity<CarouselState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            pages: Vec::new(),
            spacing: Pixels::ZERO,
            label: None,
            motion: None,
        }
    }

    /// The gap between pages (AdwCarousel's `spacing`, 0 by default).
    pub fn spacing(mut self, spacing: Pixels) -> Self {
        self.spacing = spacing;
        self
    }

    /// What screen readers call it.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

crate::state_style::stylable!(
    Carousel,
    CarouselPart,
    parts,
    "Refines `part` in `state`: the viewport is `Pressed` while dragged and `FocusVisible` with keyboard focus.",
    CarouselMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl ParentElement for Carousel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.pages.extend(elements);
    }
}

impl Styled for Carousel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.carousel.then(&self.parts);
        let theme = cx.theme();
        let ring = ring_style(theme, false);
        let motion = CarouselMotion::from_theme(&theme.motion);
        let snap = match self.motion {
            Some(build) => build(motion),
            None => motion,
        }
        .snap;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let scale = window.scale_factor();
        let count = self.pages.len();
        let state = self.state.clone();
        let (position, page, drag, width, focus) = state.update(cx, |s, cx| {
            s.count = count;
            if s.page >= count && count > 0 {
                s.position.set((count - 1) as f32);
                s.land(count - 1, cx);
            }
            let position = s.position.sample(window, cx);
            (position, s.page, s.drag, s.width, s.focus.clone())
        });
        let moving = matches!(drag, Drag::Held { .. }) || (position - page as f32).abs() > 1e-3;
        let states: Vec<State> = match drag {
            Drag::Held { .. } => vec![State::Pressed],
            Drag::Idle | Drag::Offered { .. } | Drag::Pressed { .. } => vec![],
        };
        let stride = width.map(|width| width + self.spacing);
        // A page out of view at rest is not built (Flutter's PageView: `cacheExtent` 0 unless `allowImplicitScrolling`),
        // so its content has no tab stops and no nodes, and focus can never scroll to it; its box keeps the layout.
        let pages = self.pages.into_iter().enumerate().map(|(ix, content)| {
            let shown = moving || ix == page;
            div()
                .id(ix)
                .role(Role::Group)
                .aria_label(SharedString::from(format!("Page {} of {count}", ix + 1)))
                .when(!shown, |this| this.aria_hidden(true))
                .debug_selector(move || format!("carousel-page-{ix}"))
                .flex_none()
                .h_full()
                .map(|this| match width {
                    Some(width) => this.w(width),
                    None => this.w(relative(1.)),
                })
                .when(shown, |this| this.child(content))
                .refine_style(&parts.resolve(CarouselPart::Page, &states))
        });
        let offset = stride.map_or(Pixels::ZERO, |stride| stride * position);
        // In flow, moved by a relative offset: a parent of definite height fills it (`h_full`); one without sizes the
        // viewport to its pages' height instead of 0 (a percentage of an indefinite height is auto). The viewport's
        // `overflow_hidden` keeps the strip's overflowing pages out of its width.
        let strip = div()
            .relative()
            .h_full()
            .flex()
            .gap(self.spacing)
            .map(|this| match rtl {
                true => this.flex_row_reverse().right(-offset),
                false => this.left(-offset),
            })
            .children(pages);
        let record = state.clone();
        let (down, up, up_out, keys, drags) = (
            state.clone(),
            state.clone(),
            state.clone(),
            state.clone(),
            state.clone(),
        );
        let (snap_up, snap_out, snap_keys, snap_touch) =
            (snap.clone(), snap.clone(), snap.clone(), snap.clone());
        let viewport = div()
            .id(self.id.clone())
            .debug_selector(|| "carousel".into())
            .role(Role::Group)
            .when_some(self.label, |this, label| this.aria_label(label))
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .relative()
            .overflow_hidden()
            .w_full()
            .h_full()
            .child(strip)
            .child(measure(move |bounds, _, cx| {
                record.update(cx, |s, _| {
                    let changed = s.width != Some(bounds.size.width);
                    s.width = Some(bounds.size.width);
                    changed
                })
            }))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let rtl = LayoutDirection::global(cx).is_rtl();
                keys.update(cx, |s, cx| {
                    if let Some(next) = key_page(event.keystroke.key.as_str(), s.page, s.count, rtl)
                    {
                        s.scroll_to(next, snap_keys.clone(), cx);
                        cx.stop_propagation();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                down.update(cx, |s, _| {
                    if s.drag.holder().is_none_or(|holder| !holder.blocks(window)) {
                        s.drag = Drag::Pressed {
                            by: Holder::current(window),
                            x: event.position.x,
                        }
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                let now = cx.background_executor().now();
                up.update(cx, |s, cx| {
                    s.release(snap_up.clone(), scale, now, window, cx)
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                let now = cx.background_executor().now();
                up_out.update(cx, |s, cx| {
                    s.release(snap_out.clone(), scale, now, window, cx)
                });
            })
            .child(drag_layer(drags, snap_touch, scale));
        apply_part(
            &parts,
            CarouselPart::Viewport,
            viewport,
            &states,
            &ring_and_press(ring, None),
            None,
        )
        .refine_style(&self.style)
    }
}

/// The drags: a held mouse followed anywhere in the window (it may leave the carousel), and the finger's horizontal
/// drag, competed for in the touch arena (list.rs's swipe pattern) so a tap on a page stays a tap and a vertical pan
/// scrolls what holds the carousel.
fn drag_layer(state: Entity<CarouselState>, snap: Transition, scale: f32) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let moved = state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let now = cx.background_executor().now();
                let rtl = LayoutDirection::global(cx).is_rtl();
                moved.update(cx, |s, cx| {
                    if s.drag.holder() != Some(Holder::current(window)) {
                        return;
                    }
                    // Past the slop a press becomes a drag, measured from where the mouse went down.
                    s.drag = match s.drag {
                        Drag::Pressed { by, x } if (event.position.x - x).abs() >= MOUSE_SLOP => {
                            Drag::Held {
                                by,
                                from: s.position.value(),
                                x,
                            }
                        }
                        drag => drag,
                    };
                    match s.drag {
                        Drag::Held { from, x, .. } => {
                            let width = s.width.unwrap_or(px(1.));
                            let at = dragged(from, event.position.x - x, width, rtl, s.count);
                            s.position.track(at, now);
                            cx.notify();
                        }
                        Drag::Idle | Drag::Offered { .. } | Drag::Pressed { .. } => {}
                    }
                });
            });
            let (state, snap) = (state.clone(), snap.clone());
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                let hit = hitbox.is_hovered(window);
                let now = cx.background_executor().now();
                let rtl = LayoutDirection::global(cx).is_rtl();
                let current = Holder::current(window);
                state.update(cx, |s, cx| match (event.phase, event.start, s.drag) {
                    (TouchPhase::Started, TouchDragStart::Down, drag) => {
                        let open = (drag.holder()).is_none_or(|holder| !holder.blocks(window));
                        if hit && open && !window.default_prevented() {
                            window.compete_for_touch_drag(TouchDragKind::Horizontal);
                            s.drag = Drag::Offered { by: current };
                        }
                    }
                    (
                        TouchPhase::Started,
                        TouchDragStart::PastSlop(TouchDragKind::Horizontal),
                        Drag::Offered { by },
                    ) if by == current => {
                        cx.stop_propagation();
                        let from = s.position.value();
                        s.position.track(from, now);
                        // The slop already travelled: measure from where the drag won.
                        s.drag = Drag::Held {
                            by,
                            from,
                            x: event.position.x,
                        };
                    }
                    (TouchPhase::Moved, _, Drag::Held { by, from, x }) if by == current => {
                        cx.stop_propagation();
                        let width = s.width.unwrap_or(px(1.));
                        let at = dragged(from, event.position.x - x, width, rtl, s.count);
                        s.position.track(at, now);
                        cx.notify();
                    }
                    (TouchPhase::Ended | TouchPhase::Cancelled, _, Drag::Held { by, .. })
                        if by == current =>
                    {
                        cx.stop_propagation();
                        s.release(snap.clone(), scale, now, window, cx);
                    }
                    _ => {}
                });
            });
        },
    )
    .absolute()
    .size_full()
    .top_0()
    .left_0()
}

/// Dots under a carousel, one per page: the active one larger and more opaque, the change gradual with the position
/// (AdwCarouselIndicatorDots). Decorative: screen readers hear the carousel's pages instead.
#[derive(IntoElement)]
pub struct CarouselDots {
    state: Entity<CarouselState>,
    style: StyleRefinement,
    parts: StyleSheet<CarouselPart>,
}

impl CarouselDots {
    /// Dots for the carousel showing `state`.
    pub fn new(state: &Entity<CarouselState>) -> Self {
        Self {
            state: state.clone(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
        }
    }
}

crate::state_style::stylable!(
    CarouselDots,
    CarouselPart,
    parts,
    "Refines `part` in `state`: the dot of the page the carousel rests on is `Selected`.",
);

impl Styled for CarouselDots {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CarouselDots {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.carousel.then(&self.parts);
        let colors = cx.theme().colors;
        let s = self.state.read(cx);
        let (count, page, position) = (s.count, s.page, s.position.value());
        let rtl = LayoutDirection::global(cx).is_rtl();
        // (rest size, active size, rest opacity, active opacity): the gradual change's two ends.
        let (small, large, dim, bright) = (6., 8., 0.3, 0.9);
        div()
            .id("carousel-dots")
            .debug_selector(|| "carousel-dots".into())
            .aria_hidden(true)
            .flex()
            .when(rtl, |this| this.flex_row_reverse())
            .items_center()
            .justify_center()
            .gap(px(8.))
            .h(px(large))
            .refine_style(&parts.resolve(CarouselPart::Dots, &[]))
            .children((0..count).map(|ix| {
                let weight = dot_weight(ix, position);
                let states: Vec<State> = (ix == page)
                    .then_some(State::Selected)
                    .into_iter()
                    .collect();
                div()
                    .debug_selector(move || format!("carousel-dot-{ix}"))
                    .flex_none()
                    .size(px(small + (large - small) * weight))
                    .rounded_full()
                    .bg(colors.foreground.opacity(dim + (bright - dim) * weight))
                    .refine_style(&parts.resolve(CarouselPart::Dot, &states))
            }))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
