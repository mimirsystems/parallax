//! CSS `transition` for any GPUI element (docs/plugin-style.md): the author writes end states (`.bg(..)`,
//! `.opacity(..)`, `.rounded(..)`, sizes, `.text_color(..)`, `.border_color(..)`, shadows, GPUI's CSS transform:
//! `.translate_x(..)`, `.scale_xy(..)`, `.rotate(..)`, `.skew_x(..)`) and changes to the chosen properties animate,
//! as Tailwind's `transition-all duration-300 ease-out` does on the web.
//!
//! ```ignore
//! div().id("card").bg(colour).opacity(o).rounded(r)
//!     .transition(Props::COLORS | Props::OPACITY, Spring::SNAPPY)
//! ```
//!
//! How: the wrapper reads the end state the author set on the element's `StyleRefinement` while laying out, keeps one
//! parallax-motion `Motion` per property in the element's keyed state, retargets it when the end state changes
//! (`Motion::to` keeps velocity and ignores an unchanged target) and writes the animated value back before the element
//! lays out. Frames are requested only while a value moves. Reduce motion jumps (`MotionKind::Implicit`), as the
//! theme's `motion.reduce_motion` says (`System` with no theme set).
//!
//! The shadow list lerp is ported from flutter/flutter packages/flutter/lib/src/painting/box_shadow.dart
//! (`BoxShadow.lerp`, `BoxShadow.lerpList`, `BoxShadow.scale`) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7).
//! Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Dropped: `blurStyle` (GPUI has
//! `inset` only, taken from the end shadow as Flutter takes `b.blurStyle`), `toPaint`, the null-list cases (an empty
//! list is "none").

use std::ops::BitOr;
use std::time::Duration;

use parallax::gpui::{
    AbsoluteLength, AnyElement, App, Bounds, BoxShadow, DefiniteLength, Element, ElementId, Fill,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, Length, Pixels, Point,
    Stateful, StyleRefinement, Styled, Window,
};
use parallax::motion::curves::Interval;
use parallax::motion::motion::MotionValue;
use parallax::motion::{Lerp, Motion, MotionKind, Oklab, ReduceMotion, Transition};
use parallax::widgets::{ActiveTheme, Theme};

/// Which properties a transition animates: CSS `transition-property`, as Tailwind's groups. Combine with `|`:
/// `Props::COLORS | Props::OPACITY` is `transition: color, background-color, border-color, opacity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Props(u32);

impl Props {
    /// `background-color` (solid fills; gradients change at once).
    pub const BACKGROUND: Props = Props(1);
    /// `color` (`.text_color(..)`).
    pub const TEXT_COLOR: Props = Props(1 << 1);
    /// `border-color`.
    pub const BORDER_COLOR: Props = Props(1 << 2);
    /// `opacity`.
    pub const OPACITY: Props = Props(1 << 3);
    /// `box-shadow` (Tailwind `transition-shadow`).
    pub const SHADOW: Props = Props(1 << 4);
    /// `border-radius`.
    pub const RADIUS: Props = Props(1 << 5);
    /// `width`, `height`, `min-width`, `min-height` (pixel and rem lengths; `auto` and fractions change at once).
    pub const SIZE: Props = Props(1 << 6);
    /// `padding`, `margin`, `gap`.
    pub const SPACING: Props = Props(1 << 7);
    /// `top`, `right`, `bottom`, `left`.
    pub const INSET: Props = Props(1 << 8);
    /// `border-width`.
    pub const BORDER_WIDTH: Props = Props(1 << 9);
    /// `translate` (`.translate_x(..)`, `.translate_y(..)`; pixel and rem lengths, fractions change at once). Paint
    /// and hit testing move; layout doesn't.
    pub const TRANSLATE: Props = Props(1 << 10);
    /// `scale` (`.scale_x(..)`, `.scale_y(..)`, about the element's `transform-origin`).
    pub const SCALE: Props = Props(1 << 11);
    /// `rotate` (`.rotate(..)`).
    pub const ROTATE: Props = Props(1 << 12);
    /// `skew` (`.skew_x(..)`, `.skew_y(..)`).
    pub const SKEW: Props = Props(1 << 13);

    /// Tailwind `transition-colors`.
    pub const COLORS: Props = Props(Self::BACKGROUND.0 | Self::TEXT_COLOR.0 | Self::BORDER_COLOR.0);
    /// Tailwind `transition-transform`: every part of GPUI's CSS transform but its origin.
    pub const TRANSFORM: Props =
        Props(Self::TRANSLATE.0 | Self::SCALE.0 | Self::ROTATE.0 | Self::SKEW.0);
    /// Tailwind `transition` (no suffix): colours, opacity, shadow and transform.
    pub const DEFAULT: Props =
        Props(Self::COLORS.0 | Self::OPACITY.0 | Self::SHADOW.0 | Self::TRANSFORM.0);
    /// Tailwind `transition-all`: every property above.
    pub const ALL: Props = Props(u32::MAX);
    /// Tailwind `transition-none`.
    pub const NONE: Props = Props(0);

    /// Whether any property of `other` is in this set.
    pub fn intersects(self, other: Props) -> bool {
        self.0 & other.0 != 0
    }
}

impl BitOr for Props {
    type Output = Props;
    fn bitor(self, other: Props) -> Props {
        Props(self.0 | other.0)
    }
}

/// The style an element starts from on its first frame: CSS `@starting-style`, Framer Motion's `initial`. Without
/// one, the first frame shows the end state at once (CSS too). A property it leaves unset starts at the end state.
#[derive(Clone, Debug)]
pub struct StartingStyle {
    style: StyleRefinement,
}

impl Styled for StartingStyle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Adds CSS transitions to an element with an id (its animated values live in the element's keyed state).
pub trait TransitionExt: Sized {
    /// CSS `transition: <props> <transition>`: changes to `props` animate by `transition` (a `Timing` or a
    /// `Spring`). `div().id("card").bg(c).transition(Props::COLORS, Timing::new(ms(150), Curves::FAST_OUT_SLOW_IN))`
    /// is Tailwind `transition-colors`. Call it after the element's other builder methods.
    fn transition(self, props: Props, transition: impl Into<Transition>) -> Transitioned<Self>;

    /// CSS `transition: all <transition>` (Tailwind `transition-all`).
    fn transition_all(self, transition: impl Into<Transition>) -> Transitioned<Self> {
        self.transition(Props::ALL, transition)
    }
}

impl<E: Element + Styled> TransitionExt for Stateful<E> {
    fn transition(self, props: Props, transition: impl Into<Transition>) -> Transitioned<Self> {
        Transitioned {
            id: Element::id(&self),
            element: Some(self),
            props,
            transition: transition.into(),
            delay: Duration::ZERO,
            starting: None,
        }
    }
}

/// An element whose style changes animate: made by [`TransitionExt::transition`].
pub struct Transitioned<E> {
    id: Option<ElementId>,
    element: Option<E>,
    props: Props,
    transition: Transition,
    delay: Duration,
    starting: Option<StartingStyle>,
}

impl<E> Transitioned<E> {
    /// CSS `transition-delay`: a timed transition waits `delay` after each change before it moves. A spring starts
    /// at once: it carries the velocity it has, which a hold would throw away.
    pub fn transition_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// CSS `@starting-style` / Framer Motion `initial`: the first frame starts here and animates to the end state.
    /// `.starting_style(|s| s.opacity(0.).translate_y(px(8.)))` fades and slides in.
    pub fn starting_style(mut self, f: impl FnOnce(StartingStyle) -> StartingStyle) -> Self {
        self.starting = Some(f(StartingStyle {
            style: StyleRefinement::default(),
        }));
        self
    }

    /// The transition with its delay folded in: a timed run lengthened by the delay that holds still through it
    /// (Flutter's `Interval`).
    fn delayed_transition(&self) -> Transition {
        match &self.transition {
            Transition::Timing(timing) if !self.delay.is_zero() => {
                let total = timing.duration.saturating_add(self.delay);
                let mut delayed = timing.clone();
                delayed.duration = total;
                delayed.curve = std::rc::Rc::new(Interval {
                    begin: self.delay.as_secs_f32() / total.as_secs_f32(),
                    end: 1.0,
                    curve: timing.curve.clone(),
                });
                Transition::Timing(delayed)
            }
            Transition::Timing(_) | Transition::Spring(_) => self.transition.clone(),
        }
    }
}

/// One animated property: its target and the motion heading there.
struct Slot<T: MotionValue> {
    motion: Motion<T>,
    target: T,
}

/// Which frame of the element's life this is: where a property's first value comes from.
#[derive(Clone, Copy)]
enum Frame<'a> {
    /// The element's first frame: values start at the starting style, else at the end state.
    First(Option<&'a StartingStyle>),
    /// Any later frame: a property that appears now starts at its unset value.
    Later,
}

impl<'a> Frame<'a> {
    fn starting(self) -> Option<&'a StartingStyle> {
        match self {
            Frame::First(starting) => starting,
            Frame::Later => None,
        }
    }
}

/// One frame's inputs to every slot.
struct Run<'a> {
    props: Props,
    transition: Transition,
    cx: &'a App,
    rem: Pixels,
    frame: Frame<'a>,
    reduce_motion: ReduceMotion,
    moving: bool,
}

impl Run<'_> {
    /// Steps `slot` toward `target` (`None`: the property is unset, so it heads to `unset` of its last target, or
    /// stops animating if that is `None`). Returns the value to write over the author's, if it differs.
    fn step<T: MotionValue>(
        &mut self,
        slot: &mut Option<Slot<T>>,
        target: Option<T>,
        start: Option<T>,
        unset: fn(&T) -> Option<T>,
    ) -> Option<T> {
        let goal = match (&target, slot.as_ref()) {
            (Some(target), _) => target.clone(),
            (None, Some(held)) => match unset(&held.target) {
                Some(goal) => goal,
                None => {
                    *slot = None;
                    return None;
                }
            },
            // Unset at the end but given a starting style (first frame only): animate to its unset value.
            (None, None) => start.as_ref().and_then(unset)?,
        };
        // A property's first value: the starting style on the element's first frame, else (it appeared later) its
        // unset value, as CSS animates from `transparent` or `opacity: 1`; else the goal itself.
        let begin = match self.frame {
            Frame::First(_) => start.unwrap_or_else(|| goal.clone()),
            Frame::Later => unset(&goal).unwrap_or_else(|| goal.clone()),
        };
        let slot_ref = slot.get_or_insert_with(|| Slot {
            motion: Motion::new(begin.clone())
                .with_kind(MotionKind::Implicit)
                .with_reduce_motion(self.reduce_motion),
            target: begin,
        });
        if slot_ref.target != goal {
            slot_ref.motion.to(goal.clone(), self.transition.clone());
            slot_ref.target = goal;
        }
        let moving = self.tick(&mut slot_ref.motion);
        let value = slot_ref.motion.value();
        match target {
            None if !moving => {
                *slot = None;
                None
            }
            None => Some(value),
            Some(target) => (value != target).then_some(value),
        }
    }

    /// Advances `motion` to this frame.
    fn tick<T: MotionValue>(&mut self, motion: &mut Motion<T>) -> bool {
        let moving = motion.tick(
            self.cx.background_executor().now(),
            parallax::motion::AppReduceMotion::resolve(self.cx),
        );
        self.moving |= moving;
        moving
    }

    /// Steps every row of `table` and writes the animated values into `style`.
    fn table<T: MotionValue>(
        &mut self,
        table: &[Channel<T>],
        slots: &mut [Option<Slot<T>>],
        style: &mut StyleRefinement,
    ) {
        for (channel, slot) in table.iter().zip(slots) {
            if !self.props.intersects(channel.props) {
                *slot = None;
                continue;
            }
            // A non-solid background (a gradient, a pattern) changes at once: drop a solid slot instead of treating
            // the `None` the reader gives as a removal and fading the old colour to transparent.
            let non_solid_background = channel.props == Props::BACKGROUND
                && style.background.as_ref().is_some_and(|fill| {
                    fill.color().is_none_or(|color| color.as_solid().is_none())
                });
            if non_solid_background {
                *slot = None;
                continue;
            }
            let target = (channel.read)(style, self.rem);
            let start = self
                .frame
                .starting()
                .and_then(|s| (channel.read)(&s.style, self.rem));
            if let Some(value) = self.step(slot, target, start, channel.unset) {
                (channel.write)(style, value);
            }
        }
    }
}

/// One property of a `StyleRefinement`: which `Props` it belongs to, how to read it (`None`: unset or not
/// animatable, as `auto`), write it, and what it is when unset (`None`: it doesn't animate in or out).
struct Channel<T> {
    props: Props,
    read: fn(&StyleRefinement, Pixels) -> Option<T>,
    write: fn(&mut StyleRefinement, T),
    unset: fn(&T) -> Option<T>,
}

fn transparent(_: &Oklab) -> Option<Oklab> {
    Some(Oklab::TRANSPARENT)
}

/// Colours animate in premultiplied OKLab: even perceived steps, no hue sweep (an `Hsla` spring runs round the
/// wheel), and a fade to transparent keeps its colour instead of greying. Text colour inherits when unset, which
/// isn't known here, so it doesn't animate in. To extend: one row.
const COLORS: [Channel<Oklab>; 3] = [
    Channel {
        props: Props::BACKGROUND,
        read: |s, _| s.background.as_ref()?.color()?.as_solid().map(Oklab::from),
        write: |s, v| s.background = Some(Fill::from(Hsla::from(v))),
        unset: transparent,
    },
    Channel {
        props: Props::TEXT_COLOR,
        read: |s, _| s.text.color.map(Oklab::from),
        write: |s, v| s.text.color = Some(Hsla::from(v)),
        unset: |_| None,
    },
    Channel {
        props: Props::BORDER_COLOR,
        read: |s, _| s.border_color.map(Oklab::from),
        write: |s, v| s.border_color = Some(Hsla::from(v)),
        unset: transparent,
    },
];

/// A number row: `props`, the field path, its unset value.
macro_rules! scalar {
    ($props:ident, $($field:ident).+, $unset:expr) => {
        Channel {
            props: Props::$props,
            read: |s, _| s.$($field).+,
            write: |s, v| s.$($field).+ = Some(v),
            unset: |_| Some($unset),
        }
    };
}

/// Opacity and the transform's numbers (rotation and skew in radians), each with its CSS initial value. To extend:
/// one row.
const SCALARS: [Channel<f32>; 6] = [
    scalar!(OPACITY, opacity, 1.0),
    scalar!(ROTATE, transform.rotate, 0.0),
    scalar!(SKEW, transform.skew.x, 0.0),
    scalar!(SKEW, transform.skew.y, 0.0),
    scalar!(SCALE, transform.scale.x, 1.0),
    scalar!(SCALE, transform.scale.y, 1.0),
];

fn length(length: Option<Length>, rem: Pixels) -> Option<Pixels> {
    match length? {
        Length::Definite(definite) => definite_length(Some(definite), rem),
        Length::Auto => None,
    }
}

fn definite_length(length: Option<DefiniteLength>, rem: Pixels) -> Option<Pixels> {
    match length? {
        DefiniteLength::Absolute(absolute) => Some(absolute.to_pixels(rem)),
        DefiniteLength::Fraction(_) => None,
    }
}

fn absolute_length(length: Option<AbsoluteLength>, rem: Pixels) -> Option<Pixels> {
    Some(length?.to_pixels(rem))
}

/// A pixel row: `props`, the field path, how its length type reads as pixels, its unset value.
macro_rules! pixels {
    ($props:ident, $($field:ident).+, $read:ident, $unset:expr) => {
        Channel {
            props: Props::$props,
            read: |s, rem| $read(s.$($field).+, rem),
            write: |s, v| s.$($field).+ = Some(v.into()),
            unset: $unset,
        }
    };
}

const AUTO: fn(&Pixels) -> Option<Pixels> = |_| None;
const ZERO: fn(&Pixels) -> Option<Pixels> = |_| Some(Pixels::ZERO);

/// Lengths that animate in pixels (rems resolve at the window's rem size). Sizes and insets are `auto` when unset,
/// which doesn't animate (CSS neither); spacing, radii, borders and translates are 0. To extend: one row.
const PIXELS: [Channel<Pixels>; 28] = [
    pixels!(SIZE, size.width, length, AUTO),
    pixels!(SIZE, size.height, length, AUTO),
    pixels!(SIZE, min_size.width, length, AUTO),
    pixels!(SIZE, min_size.height, length, AUTO),
    pixels!(SPACING, padding.top, definite_length, ZERO),
    pixels!(SPACING, padding.right, definite_length, ZERO),
    pixels!(SPACING, padding.bottom, definite_length, ZERO),
    pixels!(SPACING, padding.left, definite_length, ZERO),
    pixels!(SPACING, margin.top, length, ZERO),
    pixels!(SPACING, margin.right, length, ZERO),
    pixels!(SPACING, margin.bottom, length, ZERO),
    pixels!(SPACING, margin.left, length, ZERO),
    pixels!(SPACING, gap.width, definite_length, ZERO),
    pixels!(SPACING, gap.height, definite_length, ZERO),
    pixels!(INSET, inset.top, length, AUTO),
    pixels!(INSET, inset.right, length, AUTO),
    pixels!(INSET, inset.bottom, length, AUTO),
    pixels!(INSET, inset.left, length, AUTO),
    pixels!(BORDER_WIDTH, border_widths.top, absolute_length, ZERO),
    pixels!(BORDER_WIDTH, border_widths.right, absolute_length, ZERO),
    pixels!(BORDER_WIDTH, border_widths.bottom, absolute_length, ZERO),
    pixels!(BORDER_WIDTH, border_widths.left, absolute_length, ZERO),
    pixels!(RADIUS, corner_radii.top_left, absolute_length, ZERO),
    pixels!(RADIUS, corner_radii.top_right, absolute_length, ZERO),
    pixels!(RADIUS, corner_radii.bottom_right, absolute_length, ZERO),
    pixels!(RADIUS, corner_radii.bottom_left, absolute_length, ZERO),
    pixels!(TRANSLATE, transform.translate.x, definite_length, ZERO),
    pixels!(TRANSLATE, transform.translate.y, definite_length, ZERO),
];

/// Flutter's `BoxShadow.scale`: every length times `factor`, the colour kept.
fn scale_shadow(shadow: &BoxShadow, factor: f32) -> BoxShadow {
    BoxShadow {
        offset: shadow.offset * factor,
        // Clamped as in `lerp_shadows`: a spring overshoot must not hand GPUI a negative blur.
        blur_radius: (shadow.blur_radius * factor).max(Pixels::ZERO),
        spread_radius: shadow.spread_radius * factor,
        ..shadow.clone()
    }
}

/// Flutter's `BoxShadow.lerpList`: shadows pair up by index; extra ones scale out of or into nothing. A blur below
/// zero (a spring overshooting) is clamped, as GPUI can't paint one.
fn lerp_shadows(a: &[BoxShadow], b: &[BoxShadow], t: f32) -> Vec<BoxShadow> {
    let common = a.len().min(b.len());
    let pairs = a.iter().zip(b).map(|(a, b)| BoxShadow {
        color: Oklab::lerp(a.color.into(), b.color.into(), t).into(),
        offset: Point::lerp(a.offset, b.offset, t),
        blur_radius: Pixels::lerp(a.blur_radius, b.blur_radius, t).max(Pixels::ZERO),
        spread_radius: Pixels::lerp(a.spread_radius, b.spread_radius, t),
        inset: b.inset,
    });
    let leaving = a[common..].iter().map(|s| scale_shadow(s, 1.0 - t));
    let arriving = b[common..].iter().map(|s| scale_shadow(s, t));
    pairs.chain(leaving).chain(arriving).collect()
}

/// A shadow list in flight: progress 0 → 1 from the list shown when the target changed to the new one (a list has
/// no fixed component count, so one progress drives the lerp, as Flutter's `DecorationTween` does).
struct Shadows {
    from: Vec<BoxShadow>,
    to: Vec<BoxShadow>,
    progress: Motion<f32>,
}

impl Shadows {
    fn shown(&self) -> Vec<BoxShadow> {
        lerp_shadows(&self.from, &self.to, self.progress.value())
    }
}

/// Everything an element keeps between frames.
struct State {
    colors: [Option<Slot<Oklab>>; COLORS.len()],
    scalars: [Option<Slot<f32>>; SCALARS.len()],
    pixels: [Option<Slot<Pixels>>; PIXELS.len()],
    shadows: Option<Shadows>,
}

impl State {
    fn new() -> Self {
        State {
            colors: std::array::from_fn(|_| None),
            scalars: std::array::from_fn(|_| None),
            pixels: std::array::from_fn(|_| None),
            shadows: None,
        }
    }

    fn shadows(&mut self, run: &mut Run, style: &mut StyleRefinement) {
        if !run.props.intersects(Props::SHADOW) {
            self.shadows = None;
            return;
        }
        let target = style.box_shadow.clone().unwrap_or_default();
        let begin = run
            .frame
            .starting()
            .and_then(|s| s.style.box_shadow.clone())
            .unwrap_or_else(|| target.clone());
        let shadows = self.shadows.get_or_insert_with(|| Shadows {
            from: begin.clone(),
            to: begin,
            progress: Motion::new(1.0)
                .with_kind(MotionKind::Implicit)
                .with_reduce_motion(run.reduce_motion),
        });
        if shadows.to != target {
            shadows.from = shadows.shown();
            shadows.to = target;
            shadows.progress.set(0.0);
            shadows.progress.to(1.0, run.transition.clone());
        }
        if run.tick(&mut shadows.progress) {
            style.box_shadow = Some(shadows.shown());
        }
    }

    /// Steps every property.
    fn update(&mut self, run: &mut Run, style: &mut StyleRefinement) {
        run.table(&COLORS, &mut self.colors, style);
        run.table(&SCALARS, &mut self.scalars, style);
        run.table(&PIXELS, &mut self.pixels, style);
        self.shadows(run, style);
    }
}

impl<E: Element + Styled> Element for Transitioned<Stateful<E>> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        self.id.clone()
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI calls request_layout once per element"
    )]
    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let mut element = self.element.take().expect(
            "GPUI lays an element out once per frame and Transitioned is built with its element",
        );
        let transition = self.delayed_transition();
        // The id comes from the `Stateful` element, so it is always there.
        if let Some(global_id) = global_id {
            // Unset in the theme, or no theme: the OS setting decides.
            let reduce_motion = match Theme::try_global(cx) {
                Ok(_) => cx.theme().motion.reduce_motion,
                Err(_) => ReduceMotion::System,
            };
            window.with_element_state(global_id, |state, window| {
                let frame = match state {
                    None => Frame::First(self.starting.as_ref()),
                    Some(_) => Frame::Later,
                };
                let mut state = state.unwrap_or_else(State::new);
                let mut run = Run {
                    props: self.props,
                    transition,
                    cx,
                    rem: window.rem_size(),
                    frame,
                    reduce_motion,
                    moving: false,
                };
                state.update(&mut run, element.style());
                if run.moving {
                    window.request_animation_frame();
                }
                ((), state)
            });
        }
        let mut element = element.into_any_element();
        let layout_id = element.request_layout(window, cx);
        (layout_id, element)
    }

    // The element paints its own (animated) transform, so these only pass through.
    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}
