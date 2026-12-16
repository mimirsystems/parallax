// Ported from flutter/flutter packages/flutter/lib/src/widgets/interactive_viewer.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Kept: `minScale` 0.8 and `maxScale` 2.5, `boundaryMargin` (zero) and `constrained`, the scale clamp that never lets
// the child shrink inside its boundary (`_matrixScale`), the translation clamp that keeps the viewport inside the
// boundary (`_matrixTranslate`), the focal point that stays on the same scene point while scaling (`_onScaleStart`,
// `_onScaleUpdate`), the gesture type (pan until the scale changes), the inertia after release (`_onScaleEnd`: a
// pan faster than kMinFlingVelocity coasts to `FrictionSimulation(_kDrag).finalX` over `_getFinalTime` on
// `Curves.decelerate`; a scale faster than 0.1 per second coasts by `FrictionSimulation(_kDrag * scaleFactor,
// scale, scaleVelocity / 10)`), and the mouse wheel's `exp(-scrollDelta.dy / scaleFactor)` with `scaleFactor` 200
// (`_receivedPointerSignal`). Changed: past a limit a pinch or drag stretches on the owner's rubber band
// (touch_physics.rs `band`, the containers' 2T) and springs back on release (iOS Photos' feel; Flutter clamps
// hard), so a fling heads to a clamped target instead of clamping each frame; the wheel zooms only with Ctrl or
// Cmd held, and a plain wheel or touch pan moves the view only while zoomed in, so at 1× the scroll view around it
// keeps its scroll (and a wheel pan stopped by an edge goes on to it); the touch pan competes for the drag only
// while zoomed, on every axis (docs/touch-drag-axis.md). Added: double tap zooms to 2× about the tap and back (iOS
// Photos' convention; Flutter has none). Dropped: rotation (`_rotateEnabled` is false in Flutter too; GPUI's paint
// transform, patch 0098, has no rotation), `panAxis`, `panEnabled` / `scaleEnabled`, `trackpadScrollCausesScale`,
// `alignment`, `clipBehavior` (always clips), `TransformationController` and the `builder` constructor,
// `onInteraction*` (one `on_change` with the scale).

//! A zoom view: pinch, double tap, Ctrl/Cmd + wheel or a trackpad pinch to zoom its child, drag to pan it while
//! zoomed, with Flutter's inertia and a rubber band at the limits. See docs/widgets-zoom.md.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Edges, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PaintTransform, ParentElement as _, PinchEvent, Pixels, Point, RenderOnce, Role,
    ScrollEvent, ScrollSource, SharedString, Size, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TouchDragEvent, TouchDragKind, TouchDragStart, TouchPhase, TouchPinch,
    VelocityTracker, VelocityTrackerKind, Window, canvas,
    constants::{kMaxFlingVelocity, kMinFlingVelocity},
    div,
    physics::{FrictionSimulation, Simulation, Tolerance},
    point,
    prelude::FluentBuilder as _,
    px,
};
use parallax_motion::{
    Curves, Lerp, Motion, ReduceMotion, Spring, Timing, Transition,
    motion::{Components, MotionValue},
    touch_physics::band,
};
use web_time::Instant;

use crate::{
    StyledExt as _,
    containers::kit::Base,
    measure::measure,
    pointer::{Holder, MOUSE_SLOP, press_by_touch},
};

/// Every number a zoom view runs on. Defaults: Flutter's `InteractiveViewer` where it has the number, else derived
/// from the containers' [`Base`]; change any field with [`ZoomView::tuning`] or the named setters.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoomTuning {
    /// The smallest scale (Flutter's `minScale`, 0.8). The child never shrinks inside its boundary, so with no
    /// boundary margin the view rests at 1 or more.
    pub min_scale: f32,
    /// The largest scale (Flutter's `maxScale`, 2.5).
    pub max_scale: f32,
    /// The scale a double tap zooms to about the tap; `None` turns double tap off. 2: iOS Photos' convention of a
    /// double tap doubling the view (Flutter has no double tap zoom).
    pub double_tap_scale: Option<f32>,
    /// How far past the child the view may pan, per edge (Flutter's `boundaryMargin`, zero; `Pixels::MAX`-like
    /// large values make it free).
    pub boundary_margin: Edges<Pixels>,
    /// The inertia's drag coefficient after a release (Flutter's `_kDrag`, 0.0000135: velocity kept per second).
    pub friction: f64,
    /// Wheel pixels for a factor of e in scale (Flutter's `kDefaultMouseScrollToScaleFactor`, 200).
    pub wheel_scale_factor: f32,
    /// Slowest pan release that coasts, px/s (Flutter's `kMinFlingVelocity`, 50).
    pub min_fling_velocity: f32,
    /// Slowest scale release that coasts, scale per second (Flutter's `_onScaleEnd`: 0.1).
    pub min_scale_fling_velocity: f32,
    /// How far, px, a pinch or drag may stretch past a limit before it stops: the containers' rubber band, 2T = 88
    /// (the owner's Encouraged #19, rubber band at edges).
    pub band: f32,
    /// The spring back inside the limits and the double tap's zoom: the containers' settle, damping ratio 1 over
    /// 300 ms (no bounce, Material medium).
    pub settle: Spring,
}

impl ZoomTuning {
    /// The defaults, with the band and spring from `b`.
    pub fn derive(b: Base) -> Self {
        Self {
            min_scale: 0.8,
            max_scale: 2.5,
            double_tap_scale: Some(2.),
            boundary_margin: Edges::default(),
            friction: 0.0000135,
            wheel_scale_factor: 200.,
            min_fling_velocity: kMinFlingVelocity,
            min_scale_fling_velocity: 0.1,
            band: b.band,
            settle: Spring::from_ratio_stiffness(b.zeta, b.settle().0),
        }
    }
}

impl Default for ZoomTuning {
    fn default() -> Self {
        Self::derive(Base::DEFAULT)
    }
}

/// The app's scale handler (`cx.listener(…)` fits).
type OnChange = Rc<dyn Fn(&f32, &mut Window, &mut App)>;

/// What the child looks like: a point `p` of the viewport (its own pixels) shows the child's point
/// `(p - offset) / scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zoom {
    scale: f32,
    offset: Point<Pixels>,
}

impl Zoom {
    const REST: Self = Self {
        scale: 1.,
        offset: Point {
            x: Pixels::ZERO,
            y: Pixels::ZERO,
        },
    };

    /// The child's point under viewport point `p` (Flutter's `toScene`).
    fn scene(self, p: Point<Pixels>) -> Point<Pixels> {
        (p - self.offset).map(|v| v / self.scale)
    }

    /// At `scale`, with child point `scene` under viewport point `p`.
    fn pinned(scale: f32, scene: Point<Pixels>, p: Point<Pixels>) -> Self {
        Self {
            scale,
            offset: p - scene * scale,
        }
    }
}

impl Lerp for Zoom {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        Self {
            scale: f32::lerp(a.scale, b.scale, t),
            offset: Point::lerp(a.offset, b.offset, t),
        }
    }
}

impl MotionValue for Zoom {
    const COMPONENTS: usize = 3;
    fn to_components(&self) -> Components {
        [
            self.scale,
            self.offset.x.as_f32(),
            self.offset.y.as_f32(),
            0.,
        ]
    }
    fn from_components(c: Components) -> Self {
        Self {
            scale: c[0],
            offset: point(px(c[1]), px(c[2])),
        }
    }
}

/// The measured box the view works in: the viewport's size and the boundary (the child's box, in viewport pixels at
/// scale 1, grown by the margin).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    viewport: Size<Pixels>,
    boundary: Bounds<Pixels>,
}

impl Frame {
    /// The scales the view rests between: `_matrixScale`'s floor (the boundary never smaller than the viewport) and
    /// the tuning's limits.
    fn scale_limits(&self, t: &ZoomTuning) -> (f32, f32) {
        // NaN/degenerate tuning scales fall back to the defaults: a NaN bound panics `clamp` in render.
        let sane = |scale: f32, fallback: f32| {
            if scale.is_finite() && scale > 0. {
                scale
            } else {
                fallback
            }
        };
        let (min_scale, max_scale) = (sane(t.min_scale, 0.8), sane(t.max_scale, 2.5));
        let fit = (self.viewport.width / self.boundary.size.width)
            .max(self.viewport.height / self.boundary.size.height);
        (fit.max(min_scale).min(max_scale), max_scale)
    }

    /// The offsets at `scale` that keep the viewport inside the boundary (`_matrixTranslate`), per axis as
    /// (lowest, highest); an axis the boundary can't fill centres it.
    fn offset_range(&self, scale: f32) -> [(f32, f32); 2] {
        let b = self.boundary;
        let axis = |view: Pixels, start: Pixels, end: Pixels| {
            let (lo, hi) = ((view - end * scale).as_f32(), (-start * scale).as_f32());
            match lo <= hi {
                true => (lo, hi),
                false => ((lo + hi) / 2., (lo + hi) / 2.),
            }
        };
        [
            axis(self.viewport.width, b.left(), b.right()),
            axis(self.viewport.height, b.top(), b.bottom()),
        ]
    }

    /// `z` inside the limits, its viewport point `pin` held where the scale allows.
    fn clamp(&self, z: Zoom, pin: Point<Pixels>, t: &ZoomTuning) -> Zoom {
        let (lo, hi) = self.scale_limits(t);
        let scale = z.scale.clamp(lo, hi);
        let z = Zoom::pinned(scale, z.scene(pin), pin);
        let [x, y] = self.offset_range(scale);
        Zoom {
            scale,
            offset: point(
                px(z.offset.x.as_f32().clamp(x.0, x.1)),
                px(z.offset.y.as_f32().clamp(y.0, y.1)),
            ),
        }
    }

    /// `z` stretched on the rubber band past each limit, pinned at `pin`: the scale's overshoot is measured as the
    /// travel of a point half the viewport's short side from `pin`.
    fn banded(&self, z: Zoom, pin: Point<Pixels>, t: &ZoomTuning) -> Zoom {
        let (lo, hi) = self.scale_limits(t);
        let reach = (self.viewport.width.min(self.viewport.height) / 2.).max(px(1.));
        let reach = reach.as_f32();
        let stretch = |limit: f32| limit + band((z.scale - limit) * reach, t.band) / reach;
        let scale = match (z.scale < lo, z.scale > hi) {
            (true, _) => stretch(lo),
            (false, true) => stretch(hi),
            (false, false) => z.scale,
        };
        let z = Zoom::pinned(scale, z.scene(pin), pin);
        let [x, y] = self.offset_range(scale);
        let axis = |v: Pixels, (lo, hi): (f32, f32)| {
            let v = v.as_f32();
            px(match (v < lo, v > hi) {
                (true, _) => lo + band(v - lo, t.band),
                (false, true) => hi + band(v - hi, t.band),
                (false, false) => v,
            })
        };
        Zoom {
            scale,
            offset: point(axis(z.offset.x, x), axis(z.offset.y, y)),
        }
    }

    /// Whether the view is zoomed in past rest, and so pans: past 1 and past the lowest scale it rests at.
    fn zoomed(&self, z: Zoom, t: &ZoomTuning) -> bool {
        z.scale > self.scale_limits(t).0.max(1.) + 1e-3
    }
}

/// `_getFinalTime`: when a coast from `velocity` with `drag` slows below `motionless`, s.
fn final_time(velocity: f64, drag: f64, motionless: f64) -> f64 {
    (motionless / velocity).ln() / (drag / 100.).ln()
}

/// What a pinch has done so far (Flutter's `_GestureType`, rotation dropped): a pan until the scale changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinchKind {
    Pan,
    Scale,
}

/// What moves the view. Transitions: a finger down while zoomed → `Offered`; its drag wins → `Panning`; a mouse down
/// while zoomed → `Pressed`, past the slop → `Panning`; a pinch → `Pinching`; a release → `Flinging` (it coasts),
/// `Settling` (it springs inside the limits or to a double tap's scale) or `Idle`; any gesture stops a motion.
enum Gesture {
    /// Nothing: the view rests.
    Idle,
    /// A finger came down on a zoomed view and it competes for the finger's pan (so a tap stays a tap).
    Offered { by: Holder },
    /// The mouse went down at `at` on a zoomed view; it pans once it travels [`MOUSE_SLOP`].
    Pressed { at: Point<Pixels> },
    /// Two fingers or a trackpad zoom: `raw` is the scale the fingers ask for (before the band), `scene` the child
    /// point held under the focal point `focal` (viewport pixels).
    Pinching {
        start: f32,
        raw: f32,
        scene: Point<Pixels>,
        focal: Point<Pixels>,
        kind: PinchKind,
    },
    /// A finger or the mouse pans: the offset is `from` plus the pointer's travel from `grab`.
    Panning {
        by: Holder,
        grab: Point<Pixels>,
        from: Point<Pixels>,
        tracker: Box<VelocityTracker>,
    },
    /// The view coasts after a release, to `to`.
    Flinging { to: Zoom },
    /// The view springs inside its limits, or to a double tap's scale: to `to`.
    Settling { to: Zoom },
}

/// A zoom view's memory between frames, kept under its id.
struct ZoomState {
    view: Motion<Zoom>,
    gesture: Gesture,
    viewport: Option<Bounds<Pixels>>,
    content: Option<Bounds<Pixels>>,
}

impl ZoomState {
    /// The measured frame, once the viewport and child have a size.
    fn frame(&self, t: &ZoomTuning) -> Option<Frame> {
        let (viewport, content) = (self.viewport?, self.content?);
        let m = t.boundary_margin;
        let boundary = Bounds::from_corners(
            content.origin - viewport.origin - point(m.left, m.top),
            content.bottom_right() - viewport.origin + point(m.right, m.bottom),
        );
        let empty = |s: Size<Pixels>| s.width <= Pixels::ZERO || s.height <= Pixels::ZERO;
        (!empty(viewport.size) && !empty(boundary.size)).then_some(Frame {
            viewport: viewport.size,
            boundary,
        })
    }

    /// `p` (window pixels) in viewport pixels.
    fn local(&self, p: Point<Pixels>) -> Point<Pixels> {
        p - self.viewport.map_or(Point::default(), |v| v.origin)
    }

    /// Shows `z` now, stopping any motion.
    fn show(&mut self, z: Zoom) {
        self.view.set(z);
    }

    /// Animates to `target`: `Settling` on the tuning's spring.
    fn settle(&mut self, target: Zoom, t: &ZoomTuning) {
        self.view.to(target, t.settle);
        self.gesture = Gesture::Settling { to: target };
    }

    /// Coasts to `target` over `seconds` on `Curves.decelerate` (Flutter's inertia tween).
    fn fling(&mut self, target: Zoom, seconds: f64) {
        let duration = Duration::try_from_secs_f64(seconds).unwrap_or_default();
        self.view.to(
            target,
            Transition::from(Timing::new(duration, Curves::DECELERATE)),
        );
        self.gesture = Gesture::Flinging { to: target };
    }

    /// A gesture let go with pan `velocity` (px/s) and `scale_velocity`, the view held at `pin`: spring inside the
    /// limits if stretched past them, else coast as `_onScaleEnd` does for `kind`, else rest.
    fn release(
        &mut self,
        kind: PinchKind,
        velocity: Point<f32>,
        scale_velocity: f32,
        pin: Point<Pixels>,
        t: &ZoomTuning,
    ) {
        self.gesture = Gesture::Idle;
        let Some(frame) = self.frame(t) else { return };
        let z = self.view.value();
        let inside = frame.clamp(z, pin, t);
        let speed = velocity.x.hypot(velocity.y).min(kMaxFlingVelocity);
        let scale_speed = scale_velocity.abs();
        match (inside == z, kind) {
            (false, _) => self.settle(inside, t),
            (true, PinchKind::Pan) if speed >= t.min_fling_velocity => {
                let coast = |x: Pixels, v: f32| {
                    let v = f64::from(v.clamp(-kMaxFlingVelocity, kMaxFlingVelocity));
                    let sim = FrictionSimulation::new(
                        t.friction,
                        x.as_f32().into(),
                        v,
                        Tolerance::DEFAULT_TOLERANCE,
                        0.,
                    );
                    px(sim.final_x() as f32)
                };
                let target = Zoom {
                    scale: z.scale,
                    offset: point(coast(z.offset.x, velocity.x), coast(z.offset.y, velocity.y)),
                };
                let seconds = final_time(f64::from(speed), t.friction, 10.);
                self.fling(frame.clamp(target, pin, t), seconds);
            }
            (true, PinchKind::Scale) if scale_speed >= t.min_scale_fling_velocity => {
                let seconds = final_time(
                    f64::from(scale_speed),
                    t.friction,
                    f64::from(t.min_scale_fling_velocity),
                );
                let sim = FrictionSimulation::new(
                    t.friction * f64::from(t.wheel_scale_factor),
                    f64::from(z.scale),
                    f64::from(scale_velocity / 10.),
                    Tolerance::DEFAULT_TOLERANCE,
                    0.,
                );
                let target = Zoom::pinned(sim.x(seconds) as f32, z.scene(pin), pin);
                self.fling(frame.clamp(target, pin, t), seconds);
            }
            (true, _) => {}
        }
    }
}

/// A zoom view over `child`: pinch (two fingers or a trackpad), double tap, or Ctrl/Cmd + wheel zooms it about the
/// pointer; a finger, the mouse or the wheel pans it while zoomed in. At rest a touch drag or wheel goes to what
/// holds it (a scroll view or carousel keeps its scroll). Its scale, offset and motion live under `id`.
#[derive(IntoElement)]
pub struct ZoomView {
    id: ElementId,
    child: AnyElement,
    tuning: ZoomTuning,
    constrained: bool,
    style: StyleRefinement,
    label: Option<SharedString>,
    on_change: Option<OnChange>,
}

impl ZoomView {
    /// A zoom view of `child`, sized to fill its parent (style it with [`Styled`]).
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            child: child.into_any_element(),
            tuning: ZoomTuning::default(),
            constrained: true,
            style: StyleRefinement::default(),
            label: None,
            on_change: None,
        }
    }

    /// Every number at once.
    pub fn tuning(mut self, tuning: ZoomTuning) -> Self {
        self.tuning = tuning;
        self
    }

    /// The smallest scale (default 0.8).
    pub fn min_scale(mut self, scale: f32) -> Self {
        self.tuning.min_scale = scale;
        self
    }

    /// The largest scale (default 2.5).
    pub fn max_scale(mut self, scale: f32) -> Self {
        self.tuning.max_scale = scale;
        self
    }

    /// The scale a double tap zooms to (default 2); `None` turns double tap off.
    pub fn double_tap_zoom(mut self, scale: impl Into<Option<f32>>) -> Self {
        self.tuning.double_tap_scale = scale.into();
        self
    }

    /// How far past the child it may pan, per edge (default zero).
    pub fn boundary_margin(mut self, margin: Edges<Pixels>) -> Self {
        self.tuning.boundary_margin = margin;
        self
    }

    /// Whether the child is sized to the view (default, Flutter's `constrained`) or keeps its own size, larger
    /// than the view for a map or a big canvas.
    pub fn constrained(mut self, constrained: bool) -> Self {
        self.constrained = constrained;
        self
    }

    /// What screen readers call it.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called with the scale when the user changes it: while pinching or wheel zooming, and with the scale a
    /// release or double tap heads to.
    pub fn on_change(mut self, on_change: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }
}

impl Styled for ZoomView {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Reports the scale `state` shows or heads to, if it changed from `before`.
fn report(
    on_change: &Option<OnChange>,
    before: f32,
    after: f32,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(on_change) = on_change
        && (after - before).abs() > f32::EPSILON
    {
        on_change(&after, window, cx);
    }
}

/// The scale the view shows, or heads to while it moves on its own.
fn heading(state: &ZoomState) -> f32 {
    match state.gesture {
        Gesture::Flinging { to } | Gesture::Settling { to } => to.scale,
        Gesture::Idle
        | Gesture::Offered { .. }
        | Gesture::Pressed { .. }
        | Gesture::Pinching { .. }
        | Gesture::Panning { .. } => state.view.value().scale,
    }
}

impl RenderOnce for ZoomView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reduce = cx
            .try_global::<crate::Theme>()
            .map_or(ReduceMotion::System, |theme| theme.motion.reduce_motion);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ZoomState {
            view: Motion::new(Zoom::REST).with_reduce_motion(reduce),
            gesture: Gesture::Idle,
            viewport: None,
            content: None,
        });
        let t = Rc::new(self.tuning);
        let z = state.update(cx, |s, cx| {
            let z = s.view.sample(window, cx);
            if matches!(
                s.gesture,
                Gesture::Flinging { .. } | Gesture::Settling { .. }
            ) && !s.view.is_animating()
            {
                s.gesture = Gesture::Idle;
            }
            // A resized view or new limits: back inside them at once.
            match (&s.gesture, s.frame(&t)) {
                (Gesture::Idle, Some(frame)) => {
                    let inside = frame.clamp(z, Point::default(), &t);
                    s.show(inside);
                    inside
                }
                _ => z,
            }
        });
        let on_change = self.on_change;

        let content = div()
            .map(|this| match self.constrained {
                true => this.relative().size_full(),
                false => this.absolute().top_0().left_0(),
            })
            .child(self.child)
            .child(measure({
                let state = state.clone();
                move |bounds, _, cx| {
                    state.update(cx, |s, _| {
                        let changed = s.content != Some(bounds);
                        s.content = Some(bounds);
                        changed
                    })
                }
            }));

        let (pinch, down, wheel) = (state.clone(), state.clone(), state.clone());
        let (pinch_t, down_t, wheel_t) = (t.clone(), t.clone(), t.clone());
        let (pinch_report, down_report, wheel_report) =
            (on_change.clone(), on_change.clone(), on_change.clone());
        div()
            .id(self.id)
            .role(Role::Group)
            .when_some(self.label, |this, label| this.aria_label(label))
            .relative()
            .overflow_hidden()
            .size_full()
            .child(ZoomLayer {
                zoom: z,
                child: content.into_any_element(),
            })
            .child(measure({
                let state = state.clone();
                move |bounds, _, cx| {
                    state.update(cx, |s, _| {
                        let changed = s.viewport != Some(bounds);
                        s.viewport = Some(bounds);
                        changed
                    })
                }
            }))
            .on_pinch(move |event: &PinchEvent, window, cx| {
                let t = &pinch_t;
                let before = heading(pinch.read(cx));
                pinch.update(cx, |s, cx| {
                    let Some(frame) = s.frame(t) else { return };
                    let z = s.view.value();
                    // (focal point, the fingers' scale since the start: None for a trackpad's delta)
                    let (focal, scale) = match &event.touch {
                        Some(TouchPinch::Start(d)) => (d.local_focal_point, Some(1.)),
                        Some(TouchPinch::Update(d)) => (d.local_focal_point, Some(d.scale)),
                        Some(TouchPinch::End(_)) | None => (s.local(event.position), None),
                    };
                    let begin = Gesture::Pinching {
                        start: z.scale,
                        raw: z.scale,
                        scene: z.scene(focal),
                        focal,
                        kind: PinchKind::Pan,
                    };
                    match (event.phase, &s.gesture) {
                        (TouchPhase::Started, _) => {
                            s.show(z);
                            s.gesture = begin;
                        }
                        (TouchPhase::Moved, gesture) => {
                            // A trackpad may skip its start: the first move starts the pinch.
                            if !matches!(gesture, Gesture::Pinching { .. }) {
                                s.show(z);
                                s.gesture = begin;
                            }
                            let Gesture::Pinching {
                                start,
                                raw,
                                scene,
                                focal: held,
                                kind,
                            } = &mut s.gesture
                            else {
                                return;
                            };
                            *raw = match scale {
                                Some(scale) => *start * scale,
                                None => *raw * (1. + event.delta),
                            };
                            if (*raw - *start).abs() > f32::EPSILON {
                                *kind = PinchKind::Scale;
                            }
                            *held = focal;
                            let stretched =
                                frame.banded(Zoom::pinned(*raw, *scene, focal), focal, t);
                            s.view.set(stretched);
                        }
                        (
                            TouchPhase::Ended | TouchPhase::Cancelled,
                            Gesture::Pinching { focal, kind, .. },
                        ) => {
                            let (pin, kind) = (*focal, *kind);
                            let (velocity, scale_velocity) = match &event.touch {
                                Some(TouchPinch::End(d)) => (d.velocity, d.scale_velocity),
                                _ => (Point::default(), 0.),
                            };
                            s.release(kind, velocity, scale_velocity, pin, t);
                        }
                        (TouchPhase::Ended | TouchPhase::Cancelled, _) => return,
                    }
                    cx.stop_propagation();
                    cx.notify();
                });
                let after = heading(pinch.read(cx));
                report(&pinch_report, before, after, window, cx);
            })
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    let t = &down_t;
                    let by_touch = press_by_touch(window);
                    let before = heading(down.read(cx));
                    down.update(cx, |s, cx| {
                        let Some(frame) = s.frame(t) else { return };
                        let z = s.view.value();
                        let at = s.local(event.position);
                        match (event.click_count, t.double_tap_scale, by_touch) {
                            (2, Some(zoom), _) => {
                                let target = match frame.zoomed(z, t) {
                                    true => Zoom::REST,
                                    false => Zoom::pinned(zoom, z.scene(at), at),
                                };
                                s.settle(frame.clamp(target, at, t), t);
                                cx.notify();
                            }
                            (_, _, false) if frame.zoomed(z, t) => {
                                s.show(z);
                                s.gesture = Gesture::Pressed { at: event.position };
                            }
                            _ => {}
                        }
                    });
                    let after = heading(down.read(cx));
                    report(&down_report, before, after, window, cx);
                },
            )
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                let t = &wheel_t;
                let before = heading(wheel.read(cx));
                let zoom = event.modifiers.control || event.modifiers.platform;
                wheel.update(cx, |s, cx| {
                    let Some(frame) = s.frame(t) else { return };
                    if let Gesture::Offered { by } | Gesture::Panning { by, .. } = &s.gesture
                        && by.blocks(window)
                    {
                        return;
                    }
                    let z = s.view.value();
                    let at = s.local(event.position);
                    let delta = event.delta.pixel_delta(window.line_height());
                    let next = match (
                        zoom && event.source != ScrollSource::Touch,
                        frame.zoomed(z, t),
                    ) {
                        (true, _) => {
                            // GPUI's delta is Flutter's scrollDelta negated.
                            let scale = z.scale * (delta.y.as_f32() / t.wheel_scale_factor).exp();
                            frame.clamp(Zoom::pinned(scale, z.scene(at), at), at, t)
                        }
                        (false, true) => frame.clamp(
                            Zoom {
                                scale: z.scale,
                                offset: z.offset + delta,
                            },
                            at,
                            t,
                        ),
                        (false, false) => return,
                    };
                    // A pan the edge stopped goes on to what holds the view (scroll chaining).
                    if next != z {
                        s.show(next);
                        s.gesture = Gesture::Idle;
                        cx.stop_propagation();
                        cx.notify();
                    }
                });
                let after = heading(wheel.read(cx));
                report(&wheel_report, before, after, window, cx);
            })
            .child(drag_layer(state, t))
            .refine_style(&self.style)
    }
}

/// The kinds a zoomed view competes with for a finger. Every kind, since the arena keeps the innermost competitor
/// per kind and picks the kind by the axis moved (docs/touch-drag-axis.md): competing as `Pan` alone, a vertical move
/// in a vertical scroll view (the Scaffold's body) or a sideways one in a carousel would go to that container. As the
/// inner competitor of each kind, the zoomed view pans every way and the container is left out.
const ZOOMED_DRAG_KINDS: [TouchDragKind; 3] = [
    TouchDragKind::Pan,
    TouchDragKind::Horizontal,
    TouchDragKind::Vertical,
];

/// The pans: a held mouse followed anywhere in the window, and the finger's pan, competed for in the touch arena
/// only while zoomed (carousel.rs's pattern), so at rest a drag scrolls what holds the view.
fn drag_layer(state: gpui::Entity<ZoomState>, t: Rc<ZoomTuning>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let (moved, up) = (state.clone(), state.clone());
            let (move_t, up_t) = (t.clone(), t.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let now = cx.background_executor().now();
                moved.update(cx, |s, cx| {
                    s.gesture = match std::mem::replace(&mut s.gesture, Gesture::Idle) {
                        Gesture::Pressed { at }
                            if (event.position - at).magnitude()
                                >= f64::from(MOUSE_SLOP.as_f32()) =>
                        {
                            Gesture::Panning {
                                by: Holder::Mouse,
                                grab: at,
                                from: s.view.value().offset,
                                tracker: Box::new(VelocityTracker::with_kind(
                                    VelocityTrackerKind::LeastSquares,
                                )),
                            }
                        }
                        gesture => gesture,
                    };
                    if pan_to(s, Holder::current(window), event.position, now, &move_t) {
                        cx.notify();
                    }
                });
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if !phase.bubble() || event.button != MouseButton::Left {
                    return;
                }
                let now = cx.background_executor().now();
                up.update(cx, |s, cx| {
                    if end_pan(s, Holder::current(window), now, &up_t) {
                        cx.notify();
                    }
                });
            });
            let (state, t) = (state.clone(), t.clone());
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                let hit = hitbox.is_hovered(window);
                let now = cx.background_executor().now();
                let current = Holder::current(window);
                state.update(cx, |s, cx| {
                    let zoomed = s
                        .frame(&t)
                        .is_some_and(|frame| frame.zoomed(s.view.value(), &t));
                    let handled = match (event.phase, event.start, &s.gesture) {
                        (TouchPhase::Started, TouchDragStart::Down, gesture) => {
                            // A finger stops a coast, as on iOS (a settle runs on until the drag wins). A pan and a
                            // pinch are the fingers' that have them.
                            let open = match gesture {
                                Gesture::Offered { by } | Gesture::Panning { by, .. } => {
                                    !by.blocks(window)
                                }
                                Gesture::Pinching { .. } => false,
                                Gesture::Idle
                                | Gesture::Pressed { .. }
                                | Gesture::Flinging { .. }
                                | Gesture::Settling { .. } => true,
                            };
                            if hit && zoomed && open && !window.default_prevented() {
                                if matches!(gesture, Gesture::Flinging { .. }) {
                                    let z = s.view.value();
                                    s.show(z);
                                }
                                for kind in ZOOMED_DRAG_KINDS {
                                    window.compete_for_touch_drag(kind);
                                }
                                s.gesture = Gesture::Offered { by: current };
                            }
                            false
                        }
                        (
                            TouchPhase::Started,
                            TouchDragStart::PastSlop(_),
                            Gesture::Offered { by },
                        ) if *by == current => {
                            let z = s.view.value();
                            s.show(z);
                            // The slop already travelled: pan from where the drag won.
                            s.gesture = Gesture::Panning {
                                by: current,
                                grab: event.position,
                                from: z.offset,
                                tracker: Box::new(VelocityTracker::with_kind(
                                    VelocityTrackerKind::LeastSquares,
                                )),
                            };
                            true
                        }
                        (TouchPhase::Moved, _, Gesture::Panning { .. }) => {
                            pan_to(s, current, event.position, now, &t)
                        }
                        (TouchPhase::Ended | TouchPhase::Cancelled, _, Gesture::Panning { .. }) => {
                            end_pan(s, current, now, &t)
                        }
                        _ => false,
                    };
                    if handled {
                        cx.stop_propagation();
                        cx.notify();
                    }
                });
            });
        },
    )
    .absolute()
    .size_full()
    .top_0()
    .left_0()
}

/// Moves a pan by `by` to pointer `position` (window pixels); whether it did.
fn pan_to(
    s: &mut ZoomState,
    by: Holder,
    position: Point<Pixels>,
    now: Instant,
    t: &ZoomTuning,
) -> bool {
    let Some(frame) = s.frame(t) else {
        return false;
    };
    let Gesture::Panning {
        by: panning,
        grab,
        from,
        tracker,
    } = &mut s.gesture
    else {
        return false;
    };
    if *panning != by {
        return false;
    }
    tracker.add_position(now, position);
    let z = Zoom {
        scale: s.view.value().scale,
        offset: *from + (position - *grab),
    };
    let pin = Point::default();
    s.view.set(frame.banded(z, pin, t));
    true
}

/// Ends a pan by `by`: coasts or springs back; whether one ended.
fn end_pan(s: &mut ZoomState, by: Holder, now: Instant, t: &ZoomTuning) -> bool {
    match &s.gesture {
        Gesture::Panning {
            by: panning,
            tracker,
            ..
        } if *panning == by => {
            let velocity = tracker.get_velocity(now);
            s.release(PinchKind::Pan, velocity, 0., Point::default(), t);
            true
        }
        Gesture::Pressed { .. } if by == Holder::Mouse => {
            s.gesture = Gesture::Idle;
            false
        }
        _ => false,
    }
}

/// Paints its child scaled by `zoom` about the child's top left corner, then moved by its offset (GPUI's paint
/// transform, patch 0098). Layout and hit testing stay where layout put the child.
struct ZoomLayer {
    zoom: Zoom,
    child: AnyElement,
}

impl ZoomLayer {
    fn transform(&self, bounds: Bounds<Pixels>) -> PaintTransform {
        PaintTransform::scale_about(self.zoom.scale, bounds.origin)
            .then(PaintTransform::translate(self.zoom.offset))
    }
}

impl Element for ZoomLayer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let transform = self.transform(bounds);
        let child = &mut self.child;
        window.with_paint_transform(transform, |window| child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let transform = self.transform(bounds);
        let child = &mut self.child;
        window.with_paint_transform(transform, |window| child.paint(window, cx));
    }
}
