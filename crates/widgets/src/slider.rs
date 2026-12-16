// Ported from longbridge/gpui-kit crates/base/src/slider.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the deprecated `SliderScale`; the unstyled parts `SliderTrack`, `SliderIndicator` and `SliderThumb` (one
// themed `Slider` draws track, fill and thumbs); the cached `percentage` (computed from the value when drawn); the
// test-support observation and the retained-views test (gpui-fast). Changed: `dragging` and `touch_drag` are one
// `Hold` state; a touch drag competes for the touch (wins past the touch slop of the platform behaviour row, so a tap
// stays a tap that jumps the thumb) instead of claiming it at touch down; a range slider's thumbs are each a focusable
// slider node with its own keys (the WAI-ARIA multi-thumb slider) instead of the keys moving the end thumb only.
// Added: themed track, fill and thumbs, thumb motion on the theme's `motion.toggle`, touch-target hit area. From
// crates/component/src/slider.rs @ 57db94a: `reverse`, `tab_stop`, per-instance colours (as part styles).
//
// Also ported, each marked where it lands:
// - flutter/flutter packages/flutter/lib/src/material/range_slider.dart @ 3.50.1 (`_defaultRangeThumbSelector`) and
//   slider.dart (`onChangeStart`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// - adobe/react-spectrum packages/react-stately/src/utils/number.ts @ 0621b6d (`roundToStepPrecision`). Copyright
//   2020 Adobe. Apache-2.0, see third_party/react-aria/LICENSE.
// - radix-ui/primitives packages/react/slider/src/slider.tsx @ eb3a2b7 (`getLabel`). Copyright (c) 2022 WorkOS.
//   MIT, see third_party/radix/LICENSE.

//! A slider: one value or a range, horizontal or vertical, on a step grid; keys, pointer, touch and screen readers.

use std::{ops::Range, rc::Rc};

use parallax_motion::Transition;

use gpui::{
    AccessibleAction, Along as _, AnyElement, App, AppContext as _, Axis, Bounds, Context, Div,
    Empty, Entity, EntityId, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, Keystroke, MouseButton, Orientation, ParentElement, Pixels, Point, Render,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    TouchDragEvent, TouchDragKind, Window, accesskit::ActionData, canvas, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::part_draw::ring_band;
use crate::{
    ActiveTheme as _, ControlSize, Customize, LayoutDirection, MotionTokens, State, StyleSheet,
    ValueMapping,
    a11y_disabled::A11yDisabledExt as _,
    part_style::{Pointer, PointerStyle, apply_part, bare},
    pointer::Holder,
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
    toggle_control::{Hold, ThumbMotion, TouchStep, ink, touch_drag_layer},
};

/// Events emitted by the [`SliderState`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum SliderEvent {
    /// A pointer or finger picked up a thumb, before its first change (Flutter's `onChangeStart`): pause a media
    /// seek here.
    Start(SliderValue),
    /// The value changed while the user moves a thumb.
    Change(SliderValue),
    /// The user let go after a press or drag, and after each key or screen reader step.
    Release(SliderValue),
}

/// A slider's value: one value, or a range from a start thumb to an end thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliderValue {
    /// One thumb at this value.
    Single(f32),
    /// Two thumbs: the start value, then the end value.
    Range(f32, f32),
}

impl std::fmt::Display for SliderValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SliderValue::Single(value) => write!(f, "{value}"),
            SliderValue::Range(start, end) => write!(f, "{start}..{end}"),
        }
    }
}

impl From<f32> for SliderValue {
    fn from(value: f32) -> Self {
        SliderValue::Single(value)
    }
}

impl From<(f32, f32)> for SliderValue {
    fn from(value: (f32, f32)) -> Self {
        SliderValue::Range(value.0, value.1)
    }
}

impl From<Range<f32>> for SliderValue {
    fn from(value: Range<f32>) -> Self {
        SliderValue::Range(value.start, value.end)
    }
}

impl SliderValue {
    /// Clamps the value into `min..=max`.
    pub fn clamp(self, min: f32, max: f32) -> Self {
        match self {
            SliderValue::Single(value) => SliderValue::Single(value.clamp(min, max)),
            SliderValue::Range(start, end) => {
                SliderValue::Range(start.clamp(min, max), end.clamp(min, max))
            }
        }
    }

    /// Whether this is a range.
    pub fn is_range(&self) -> bool {
        matches!(self, SliderValue::Range(_, _))
    }

    /// The start value (a single value's only one).
    pub fn start(&self) -> f32 {
        match self {
            SliderValue::Single(value) | SliderValue::Range(value, _) => *value,
        }
    }

    /// The end value (a single value's only one).
    pub fn end(&self) -> f32 {
        match self {
            SliderValue::Single(value) | SliderValue::Range(_, value) => *value,
        }
    }

    /// The value of `thumb`.
    pub fn thumb(&self, thumb: Thumb) -> f32 {
        match thumb {
            Thumb::Start => self.start(),
            Thumb::End => self.end(),
        }
    }

    /// Moves `thumb` to `value`, never past the other thumb. A single value has only the end thumb.
    fn set_thumb(&mut self, thumb: Thumb, value: f32) {
        *self = match (*self, thumb) {
            (SliderValue::Range(_, end), Thumb::Start) => SliderValue::Range(value.min(end), end),
            (SliderValue::Range(start, _), Thumb::End) => {
                SliderValue::Range(start, value.max(start))
            }
            (SliderValue::Single(_), _) => SliderValue::Single(value),
        };
    }
}

/// A slider's thumbs: a range has both, a single value only `End`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thumb {
    /// A range's thumb at its start (minimum) value.
    Start,
    /// The thumb at the end (maximum) value; a single value's only thumb.
    End,
}

impl Thumb {
    /// The thumbs a value has, in order.
    fn of(value: SliderValue) -> &'static [Thumb] {
        if value.is_range() {
            &[Thumb::Start, Thumb::End]
        } else {
            &[Thumb::End]
        }
    }

    /// Radix's `getLabel` for a range's two thumbs: what a thumb is called when the app names neither.
    fn name(self) -> &'static str {
        match self {
            Thumb::Start => "Minimum",
            Thumb::End => "Maximum",
        }
    }
}

/// What a pointer holds on a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Thumb(Thumb),
    /// A press on both of a range's thumbs where they meet: the first move's direction picks one (Flutter's range
    /// thumb selector), so the pair can be pulled apart either way.
    Coincident {
        press: Point<Pixels>,
    },
}

/// Flutter's `_defaultRangeThumbSelector`: the thumb a press at `tap` (a fraction of the track from the minimum end)
/// takes, given the thumbs at `fractions`, their touch radius (a fraction of the track) and how far the pointer has
/// moved toward the maximum end. On both thumbs' touch targets the direction decides, and with no movement yet
/// nothing does; elsewhere the nearer thumb wins.
fn select_thumb(fractions: Range<f32>, tap: f32, radius: f32, toward_end: f32) -> Option<Thumb> {
    let in_start = (tap - fractions.start).abs() < radius;
    let in_end = (tap - fractions.end).abs() < radius;
    match (in_start && in_end, toward_end.partial_cmp(&0.)) {
        (true, Some(std::cmp::Ordering::Less)) => Some(Thumb::Start),
        (true, Some(std::cmp::Ordering::Greater)) => Some(Thumb::End),
        (true, _) => None,
        (false, _) if tap * 2. < fractions.start + fractions.end => Some(Thumb::Start),
        (false, _) => Some(Thumb::End),
    }
}

/// A slider's value, range, step and mapping, and the track geometry pointer input maps through.
pub struct SliderState {
    min: f32,
    max: f32,
    step: f32,
    mapping: ValueMapping,
    value: SliderValue,
    /// The track's bounds when last drawn.
    bounds: Bounds<Pixels>,
    hold: Hold<Grip>,
}

impl EventEmitter<SliderEvent> for SliderState {}

impl SliderState {
    /// 0 to 100 in steps of 1, at 0, linear.
    pub fn new() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            mapping: ValueMapping::Linear,
            value: SliderValue::Single(0.),
            bounds: Bounds::default(),
            hold: Hold::Idle,
        }
    }

    /// Sets the minimum, default 0.
    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    /// Sets the maximum, default 100.
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// `value` inside the bounds, with a range's ends in order: the one place a stored
    /// value is brought into line, so `value()` and the screen reader never disagree
    /// with the track. Bounds are ordered here, so a crossed min/max cannot invert it.
    fn clamped(&self, value: SliderValue) -> SliderValue {
        let (lo, hi) = (self.min.min(self.max), self.min.max(self.max));
        match value.clamp(lo, hi) {
            SliderValue::Range(start, end) if start > end => SliderValue::Range(end, start),
            value => value,
        }
    }

    /// Sets the step, default 1. A step that is not a positive finite number makes the slider continuous.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Sets how the track maps to values, default [`ValueMapping::Linear`]. Steps still count from `min` in value
    /// units.
    ///
    /// ```
    /// use parallax_widgets::{SliderState, ValueMapping};
    ///
    /// let hz = SliderState::new().min(20.0).max(20_000.0).mapping(ValueMapping::custom(
    ///     |hz| (hz / 20.0).log(1000.0),
    ///     |fraction| 20.0 * 1000.0_f32.powf(fraction),
    /// ));
    /// ```
    pub fn mapping(mut self, mapping: ValueMapping) -> Self {
        self.mapping = mapping;
        self
    }

    /// Sets the starting value: an `f32` for one thumb, a tuple or range for two.
    pub fn default_value(mut self, value: impl Into<SliderValue>) -> Self {
        self.value = value.into();
        self
    }

    /// Sets the value.
    pub fn set_value(&mut self, value: impl Into<SliderValue>, cx: &mut Context<Self>) {
        self.value = self.clamped(value.into());
        cx.notify();
    }

    /// The current value, brought inside the bounds when read, so the builders may come in any order.
    pub fn value(&self) -> SliderValue {
        self.clamped(self.value)
    }

    /// The minimum.
    pub fn min_value(&self) -> f32 {
        self.min
    }

    /// The maximum.
    pub fn max_value(&self) -> f32 {
        self.max
    }

    /// The step; not a positive finite number for a continuous slider.
    pub fn step_value(&self) -> f32 {
        self.step
    }

    /// What a key and a screen reader's Increment and Decrement move a thumb by, and the step screen readers hear:
    /// the step, or a hundredth of the range for a continuous slider.
    pub fn accessibility_step(&self) -> f32 {
        if is_step(self.step) {
            self.step
        } else {
            (self.max - self.min) / 100.
        }
    }

    /// `value` as screen readers hear it: rounded to the step's precision, so a 0.1 step reads 0.3, not
    /// 0.30000001192092896 (the `f32` widened).
    fn spoken(&self, value: f32) -> f64 {
        round_to_step_precision(f64::from(value), self.accessibility_step())
    }

    /// Where `value` sits along the track, from 0 at `min` to 1 at `max`.
    fn value_to_fraction(&self, value: f32) -> f32 {
        self.mapping.to_fraction(value, self.min, self.max)
    }

    /// Where the fill starts and ends along the track (a single value's starts at 0).
    pub fn fractions(&self) -> Range<f32> {
        let value = self.value();
        let start = match value {
            SliderValue::Single(_) => 0.,
            SliderValue::Range(start, _) => self.value_to_fraction(start),
        };
        start..self.value_to_fraction(value.end())
    }

    /// How far `position` is from the minimum end: the start edge of a horizontal slider (the right in RTL) or the
    /// bottom of a vertical one.
    fn offset_along(&self, axis: Axis, position: Point<Pixels>, rtl: bool) -> Pixels {
        match (axis, rtl) {
            (Axis::Vertical, _) => self.bounds.bottom() - position.y,
            (Axis::Horizontal, true) => self.bounds.right() - position.x,
            (Axis::Horizontal, false) => position.x - self.bounds.left(),
        }
    }

    /// The thumb a pointer at `position`, moved `toward_end` (pixels toward the maximum end) since its press, takes
    /// on a track whose thumbs reach `radius` either side. A single value always takes its thumb.
    fn select(
        &self,
        axis: Axis,
        position: Point<Pixels>,
        toward_end: Pixels,
        radius: Pixels,
        rtl: bool,
    ) -> Option<Thumb> {
        if !self.value().is_range() {
            return Some(Thumb::End);
        }
        let total = self.bounds.size.along(axis);
        if total <= px(0.) {
            return Some(Thumb::End);
        }
        let tap = self.offset_along(axis, position, rtl) / total;
        select_thumb(self.fractions(), tap, radius / total, toward_end / total)
    }

    /// A pointer takes `thumb`: reports the start, then moves it to `position`.
    fn take(
        &mut self,
        axis: Axis,
        position: Point<Pixels>,
        thumb: Thumb,
        rtl: bool,
        cx: &mut Context<Self>,
    ) {
        cx.emit(SliderEvent::Start(self.value()));
        self.move_thumb_to(axis, position, thumb, rtl, cx);
    }

    /// Moves `thumb` to the step nearest `position`, without passing the other thumb, and emits a change.
    fn move_thumb_to(
        &mut self,
        axis: Axis,
        position: Point<Pixels>,
        thumb: Thumb,
        rtl: bool,
        cx: &mut Context<Self>,
    ) {
        let total = self.bounds.size.along(axis);
        if total <= px(0.) {
            return;
        }
        let fraction = self.offset_along(axis, position, rtl).clamp(px(0.), total) / total;
        let target = self.mapping.to_value(fraction, self.min, self.max);
        self.value = thumb_value_at(self.value(), thumb, target, self.min, self.max, self.step);
        cx.emit(SliderEvent::Change(self.value));
        cx.notify();
    }

    /// Moves `thumb` by `delta`, as a key and a screen reader's Increment and Decrement do, and emits a change then a
    /// release if it moved. The thumb lands on the step grid counted from `min` and stops at the other thumb and at
    /// the ends.
    pub fn step_thumb(&mut self, thumb: Thumb, delta: f32, cx: &mut Context<Self>) {
        let value = step_thumb(self.value(), thumb, delta, self.min, self.max, self.step);
        self.commit(value, cx);
    }

    /// A screen reader's SetValue on `thumb`: the step nearest `target`.
    fn set_thumb_value(&mut self, thumb: Thumb, data: Option<&ActionData>, cx: &mut Context<Self>) {
        let Some(ActionData::NumericValue(target)) = data else {
            return;
        };
        if !target.is_finite() || !steppable(self.value(), self.min, self.max) {
            return;
        }
        let value = thumb_value_at(
            self.value(),
            thumb,
            *target as f32,
            self.min,
            self.max,
            self.step,
        );
        self.commit(value, cx);
    }

    fn commit(&mut self, value: SliderValue, cx: &mut Context<Self>) {
        // A NaN never equals itself: `steppable` kept it out before here.
        if value != self.value() {
            self.set_value(value, cx);
            cx.emit(SliderEvent::Change(value));
            // A key or screen reader step is a whole gesture.
            cx.emit(SliderEvent::Release(value));
        }
    }

    /// The thumb a pointer or finger holds, if any (it follows them without animating).
    fn held_thumb(&self) -> Option<Thumb> {
        match self.hold.grip() {
            Some(Grip::Thumb(thumb)) => Some(thumb),
            Some(Grip::Coincident { .. }) | None => None,
        }
    }

    /// The pointer being dispatched lifted: ends its press or drag, with a release if it held a thumb.
    fn release(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.hold.own_grip(window).is_none() {
            return;
        }
        let held = self.held_thumb().is_some();
        self.hold = Hold::Idle;
        if held {
            cx.emit(SliderEvent::Release(self.value()));
            cx.notify();
        }
    }

    /// A touch drag event on a slider whose touch layer is hit (`hit`, at the drag's start) along `axis`.
    #[allow(clippy::too_many_arguments)]
    fn touch_drag(
        &mut self,
        event: &TouchDragEvent,
        axis: Axis,
        hit: bool,
        radius: Pixels,
        rtl: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start_position = event.start_position;
        let by = Holder::current(window);
        match (self.hold.touch_step(event, hit, window), self.hold) {
            (TouchStep::Offer, _) => {
                let kind = touch_drag_kind(axis);
                window.compete_for_touch_drag(kind);
                self.hold = Hold::TouchOffered { by, kind };
            }
            (TouchStep::Win, _) => {
                cx.stop_propagation();
                let toward_end = self.offset_along(axis, event.position, rtl)
                    - self.offset_along(axis, start_position, rtl);
                // Past the slop the finger has moved, so only a drag straight across the axis is undecided.
                let thumb = self
                    .select(axis, start_position, toward_end, radius, rtl)
                    .unwrap_or(Thumb::End);
                self.hold = Hold::Held {
                    by,
                    grip: Grip::Thumb(thumb),
                };
                self.take(axis, event.position, thumb, rtl, cx);
            }
            (
                TouchStep::Move,
                Hold::Held {
                    grip: Grip::Thumb(thumb),
                    ..
                },
            ) => {
                cx.stop_propagation();
                self.move_thumb_to(axis, event.position, thumb, rtl, cx);
            }
            (TouchStep::End, _) => {
                cx.stop_propagation();
                self.release(window, cx);
            }
            (TouchStep::Move, _) | (TouchStep::Ignore, _) => {}
        }
    }

    /// A press at `position`, unless another pointer has the slider: takes the thumb it selects, or waits for the first
    /// move on coincident thumbs.
    fn press(
        &mut self,
        axis: Axis,
        position: Point<Pixels>,
        radius: Pixels,
        rtl: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Thumb> {
        if !self.hold.open(window) {
            return None;
        }
        let thumb = self.select(axis, position, px(0.), radius, rtl);
        self.hold = Hold::Held {
            by: Holder::current(window),
            grip: match thumb {
                Some(thumb) => Grip::Thumb(thumb),
                None => Grip::Coincident { press: position },
            },
        };
        if let Some(thumb) = thumb {
            self.take(axis, position, thumb, rtl, cx);
        }
        thumb
    }

    /// A mouse drag to `position`: moves the held thumb, first deciding a coincident press by its direction.
    /// Returns the thumb it decided on, if this move decided one.
    fn drag_to(
        &mut self,
        axis: Axis,
        position: Point<Pixels>,
        radius: Pixels,
        rtl: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Thumb> {
        match self.hold.own_grip(window)? {
            Grip::Thumb(thumb) => {
                self.move_thumb_to(axis, position, thumb, rtl, cx);
                None
            }
            Grip::Coincident { press } => {
                let toward_end =
                    self.offset_along(axis, position, rtl) - self.offset_along(axis, press, rtl);
                let thumb = self.select(axis, press, toward_end, radius, rtl)?;
                self.hold = Hold::Held {
                    by: Holder::current(window),
                    grip: Grip::Thumb(thumb),
                };
                self.take(axis, position, thumb, rtl, cx);
                Some(thumb)
            }
        }
    }
}

impl Default for SliderState {
    fn default() -> Self {
        Self::new()
    }
}

/// The touch drag a slider competes for: horizontal travel for a horizontal slider, any travel for a vertical one
/// (GPUI has no vertical-only kind).
fn touch_drag_kind(axis: Axis) -> TouchDragKind {
    match axis {
        Axis::Horizontal => TouchDragKind::Horizontal,
        Axis::Vertical => TouchDragKind::Vertical,
    }
}

/// How far a key moves a thumb, in what unit.
#[derive(Clone, Copy)]
enum KeyUnit {
    Step,
    /// Ten steps (Page Up, Page Down).
    Page,
    /// The whole range (Home, End).
    Range,
}

/// Steps Page Up and Page Down move a thumb.
const PAGE_STEPS: f32 = 10.;

/// The WAI-ARIA slider keys: (key, direction toward the end, unit, mirrored on a horizontal slider in right to left).
/// Add a key with a row.
const KEYS: [(&str, f32, KeyUnit, bool); 8] = [
    ("right", 1., KeyUnit::Step, true),
    ("left", -1., KeyUnit::Step, true),
    ("up", 1., KeyUnit::Step, false),
    ("down", -1., KeyUnit::Step, false),
    ("pageup", 1., KeyUnit::Page, false),
    ("pagedown", -1., KeyUnit::Page, false),
    ("home", -1., KeyUnit::Range, false),
    ("end", 1., KeyUnit::Range, false),
];

/// How far `keystroke` moves a thumb, or `None` for another key or one held with a modifier.
fn key_delta(keystroke: &Keystroke, axis: Axis, rtl: bool, step: f32, range: f32) -> Option<f32> {
    if keystroke.modifiers.modified() {
        return None;
    }
    let (_, direction, unit, mirrored) = KEYS
        .iter()
        .find(|(key, ..)| *key == keystroke.key.as_str())?;
    // A horizontal slider grows to the left in a right-to-left layout.
    let flip = if *mirrored && rtl && axis == Axis::Horizontal {
        -1.
    } else {
        1.
    };
    let amount = match unit {
        KeyUnit::Step => step,
        KeyUnit::Page => step * PAGE_STEPS,
        KeyUnit::Range => range,
    };
    Some(direction * flip * amount)
}

/// Whether `step` divides the range into steps: a positive finite number.
fn is_step(step: f32) -> bool {
    step > 0. && step.is_finite()
}

/// React Aria's `roundToStepPrecision`: `value` rounded to one decimal more than `step` has, which sheds the binary
/// noise a sum of steps picks up (0.1 + 0.2). Rust prints an `f32` without exponents, so React Aria's `1e-7` branch
/// has no counterpart.
pub(crate) fn round_to_step_precision(value: f64, step: f32) -> f64 {
    let text = step.to_string();
    let precision = text.find('.').map_or(0, |point| text.len() - point);
    if precision == 0 {
        return value;
    }
    let pow = 10f64.powi(precision as i32);
    (value * pow).round() / pow
}

/// React Aria's `snapValueToStep`: `value` on the nearest step counted from `min`, rounded to the step's precision.
/// Below `min` it is `min`; past `max` it takes the last whole step under `max` (so an off-grid `max` is never
/// reached). A `max` under `min` counts as `min`. A step that is not a positive finite number only clamps.
pub(crate) fn snap_value_to_step(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let max = max.max(min);
    if !(step > 0. && step.is_finite()) {
        return value.max(min).min(max);
    }
    let round = |value: f64| round_to_step_precision(value, step as f32);
    let remainder = (value - min) % step;
    let snapped = round(match remainder.abs() * 2. >= step {
        true => value + remainder.signum() * (step - remainder.abs()),
        false => value - remainder,
    });
    let snapped = match (snapped < min, snapped > max) {
        (true, _) => min,
        (false, true) => min + round((max - min) / step).floor() * step,
        (false, false) => snapped,
    };
    // Rounding to the step's precision can move an off-grid `min` back below it; the floor holds.
    round(snapped).max(min)
}

/// A slider's snap: [`snap_value_to_step`] with no upper limit, then clamped to `max`. Deliberately not React Aria's
/// max rule: gpui-base's `dragging_snaps_from_min` (ported as a test row) has a thumb dragged to the track's end reach
/// an off-grid `max`.
pub(crate) fn snap_to_step(value: f32, min: f32, max: f32, step: f32) -> f32 {
    let snapped = snap_value_to_step(
        f64::from(value),
        f64::from(min),
        f64::INFINITY,
        f64::from(step),
    );
    (snapped as f32).min(max)
}

/// Whether `value` can be stepped inside `min..=max`: not for a NaN value or bound, a `min` above `max`, or a range
/// whose start is past its end.
fn steppable(value: SliderValue, min: f32, max: f32) -> bool {
    let (start, end) = (value.start(), value.end());
    min <= max && !start.is_nan() && !end.is_nan() && (!value.is_range() || start <= end)
}

/// `value` with `thumb` moved by `delta` and snapped to the step grid, inside `min..=max` and not past the other
/// thumb. A value that is not [`steppable`] comes back unchanged.
fn step_thumb(
    value: SliderValue,
    thumb: Thumb,
    delta: f32,
    min: f32,
    max: f32,
    step: f32,
) -> SliderValue {
    if !steppable(value, min, max) {
        return value;
    }
    thumb_value_at(value, thumb, value.thumb(thumb) + delta, min, max, step)
}

fn thumb_value_at(
    mut value: SliderValue,
    thumb: Thumb,
    target: f32,
    min: f32,
    max: f32,
    step: f32,
) -> SliderValue {
    value.set_thumb(
        thumb,
        snap_to_step(target, min, max, step).min(max).max(min),
    );
    value
}

/// The value a pointer drag carries: the slider it started on.
#[derive(Clone)]
struct SliderDrag(EntityId);

impl Render for SliderDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Per-slider state kept across frames: each thumb's focus handle and animated position, in [`Thumb`] order.
struct SliderView {
    focus: [FocusHandle; 2],
    thumbs: [ThumbMotion; 2],
}

/// A slider's visible pieces, for [`Slider::part`]: the track (the whole bar), the range (the filled part) and each
/// thumb. The hit box around them is styled through GPUI's `Styled`. The states a slider sets: `Hovered` (the
/// pointer over a thumb, or over the slider for the track and range), `Pressed` (a pointer or finger holds a thumb:
/// that thumb, the track and the range), `FocusVisible` (a thumb focused from the keyboard), `Disabled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SliderPart {
    /// The whole bar.
    Track,
    /// The filled part of the track.
    Range,
    /// Each thumb.
    Thumb,
    /// G7: a stop indicator at a track end.
    Stop,
    /// G7: the value label above the thumb.
    ValueLabel,
    /// G25: the inner dot of a nested thumb.
    InnerThumb,
}

/// G7: one piece of a track cut at its thumbs. Fractions run from the minimum end.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    from: f32,
    to: f32,
    /// A thumb sits at `from`, so a gap opens there.
    gap_before: bool,
    /// A thumb sits at `to`.
    gap_after: bool,
    /// The filled piece.
    active: bool,
}

/// The pieces of a track whose thumbs are at `at` (`at[1]` alone for a single value).
fn track_pieces(range: bool, reverse: bool, at: [f32; 2]) -> Vec<Piece> {
    let cuts: &[f32] = match range {
        true => &at,
        false => &at[1..],
    };
    let bounds: Vec<f32> = [0.]
        .into_iter()
        .chain(cuts.iter().copied())
        .chain([1.])
        .collect();
    let last = bounds.len() - 2;
    // (range, reverse) → the filled piece: a range's middle one; a single value's first, or second when reversed.
    let active = match (range, reverse) {
        (true, _) | (false, true) => 1,
        (false, false) => 0,
    };
    (0..=last)
        .map(|i| Piece {
            from: bounds[i],
            to: bounds[i + 1],
            gap_before: i > 0,
            gap_after: i < last,
            active: i == active,
        })
        .collect()
}

/// G7: where the stop indicators sit, as fractions along the track: at the end the fill does not start from.
fn stop_ends(range: bool, reverse: bool) -> &'static [f32] {
    // (range, reverse) → the ends. Add a row for a new fill direction.
    match (range, reverse) {
        (true, _) => &[0., 1.],
        (false, false) => &[1.],
        (false, true) => &[0.],
    }
}

/// The group name a slider's track and range follow the pointer by.
const SLIDER_GROUP: &str = "parallax-slider";

/// The transitions a slider runs, from the theme's `motion.toggle`; reduced motion still lands them at once.
#[derive(Clone)]
#[non_exhaustive]
pub struct SliderMotion {
    /// The thumbs' slide to a new value after a key, click or screen reader step (a held thumb follows the pointer
    /// at once).
    pub thumb: Transition,
}

impl SliderMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            thumb: motion.toggle.clone(),
        }
    }

    /// The thumbs' slide.
    pub fn thumb(mut self, transition: impl Into<Transition>) -> Self {
        self.thumb = transition.into();
        self
    }
}

/// What a thumb shows inside it instead of nothing, given which thumb and its value.
type ThumbSlot = Rc<dyn Fn(Thumb, f32) -> AnyElement>;

/// Formats a thumb's value for screen readers (ARIA's `aria-valuetext`).
type ValueText = Rc<dyn Fn(f32) -> SharedString>;

/// A slider: a track, a fill and one or two thumbs, from the theme. Its hit area is at least the touch-target
/// minimum across the track; GPUI's [`Styled`] API styles that outer box (a vertical slider fills its parent's
/// height unless given one).
///
/// Keys (focused): arrows a step (left and right mirrored in right to left), Page Up and Page Down ten, Home and End
/// to the ends. Pointer: a press jumps the nearer thumb there and a drag moves it; on a range's coincident thumbs the
/// drag's direction picks the thumb. Touch: a tap jumps, a drag past the touch slop moves the thumb. Screen readers: a
/// slider node with value (and value text), minimum, maximum and step that takes Increment, Decrement and SetValue; a
/// range has one such node per thumb, named apart.
#[derive(IntoElement)]
pub struct Slider {
    state: Entity<SliderState>,
    axis: Axis,
    size: ControlSize,
    disabled: bool,
    reverse: bool,
    accessibility_label: Option<SharedString>,
    thumb_labels: Option<[SharedString; 2]>,
    value_text: Option<ValueText>,
    tab_index: isize,
    tab_stop: bool,
    focus_handle: Option<FocusHandle>,
    parts: StyleSheet<SliderPart>,
    motion: Option<Customize<SliderMotion>>,
    thumb_slot: Option<ThumbSlot>,
    base: Stateful<Div>,
}

impl Slider {
    /// A horizontal, medium slider showing `state`.
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            base: div().id(("slider", state.entity_id())),
            state: state.clone(),
            axis: Axis::Horizontal,
            size: ControlSize::Medium,
            disabled: false,
            reverse: false,
            accessibility_label: None,
            thumb_labels: None,
            value_text: None,
            tab_index: 0,
            tab_stop: true,
            focus_handle: None,
            parts: StyleSheet::default(),
            motion: None,
            thumb_slot: None,
        }
    }

    /// Lays the slider out from the start edge to the end edge (the default).
    pub fn horizontal(self) -> Self {
        self.axis(Axis::Horizontal)
    }

    /// Lays the slider out from the bottom (minimum) to the top.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Lays the slider out along `axis`.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets the size of the track and thumbs (`size.toggle`). The default is medium.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether the slider ignores input. A disabled slider is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Fills from the thumb to the maximum end instead of from the minimum (a remaining amount, such as time left).
    /// Only the look changes; a range ignores it.
    pub fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    /// Sets the name screen readers read: the slider's, or for a range the group's.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Names a range's start and end thumbs for screen readers. Without them a thumb is "Minimum" or "Maximum"
    /// after the slider's label ("Price, Minimum").
    pub fn thumb_labels(
        mut self,
        start: impl Into<SharedString>,
        end: impl Into<SharedString>,
    ) -> Self {
        self.thumb_labels = Some([start.into(), end.into()]);
        self
    }

    /// Formats each thumb's value for screen readers ("50 %", "€20", "3:05"); they read the number without it.
    pub fn value_text(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.value_text = Some(Rc::new(format));
        self
    }

    /// Sets the focus traversal index. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether the thumbs are Tab stops. The default is `true`.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Uses a caller-owned focus handle for the end thumb (a single value's only one), so the app can focus it.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Layers `parts` over the slider's own part styles (a widget forwarding its part onto the slider it draws).
    pub(crate) fn parts(mut self, parts: StyleSheet<SliderPart>) -> Self {
        self.parts = self.parts.then(&parts);
        self
    }

    /// Draws `slot`'s element inside each thumb (an icon, the value), given the thumb and its value.
    pub fn thumb_slot(mut self, slot: impl Fn(Thumb, f32) -> AnyElement + 'static) -> Self {
        self.thumb_slot = Some(Rc::new(slot));
        self
    }
}

crate::state_style::stylable!(
    Slider,
    SliderPart,
    parts,
    "Styles `part` while it is in `state` (hovered, pressed, focus-visible, disabled), over its base style.",
    SliderMotion,
    motion,
    "Changes the transitions it runs, over the theme's ([`SliderMotion`]).",
);

impl crate::Disableable for Slider {
    fn disabled(self, disabled: bool) -> Self {
        Slider::disabled(self, disabled)
    }
}

impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for Slider {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Slider {}

/// The name screen readers read for `thumb`: one value's is the slider's; a range's is the app's thumb label, else
/// Radix's "Minimum" or "Maximum" after the slider's label.
fn thumb_label(
    value: SliderValue,
    thumb: Thumb,
    label: Option<&SharedString>,
    thumb_labels: Option<&[SharedString; 2]>,
) -> Option<SharedString> {
    match (value.is_range(), thumb_labels, label) {
        (false, _, label) => label.cloned(),
        (true, Some([start, end]), _) => Some(match thumb {
            Thumb::Start => start.clone(),
            Thumb::End => end.clone(),
        }),
        (true, None, Some(label)) => Some(format!("{label}, {}", thumb.name()).into()),
        (true, None, None) => Some(thumb.name().into()),
    }
}

/// What a thumb's slider node needs: its own value bounds, focus and the shared settings.
struct ThumbNode<'a> {
    thumb: Thumb,
    state: &'a Entity<SliderState>,
    focus: &'a FocusHandle,
    label: Option<SharedString>,
    value_text: Option<ValueText>,
    axis: Axis,
    disabled: bool,
    tab_index: isize,
    tab_stop: bool,
}

impl ThumbNode<'_> {
    /// Makes `element` the slider node of this thumb: role, value, bounds (a range's thumb stops at the other),
    /// focus, keys and screen reader actions.
    fn apply(self, element: Stateful<Div>, window: &Window, cx: &App) -> Stateful<Div> {
        let Self {
            thumb,
            state,
            focus,
            label,
            value_text,
            axis,
            disabled,
            tab_index,
            tab_stop,
        } = self;
        let s = state.read(cx);
        let (min, max) = match (s.value(), thumb) {
            (SliderValue::Range(_, end), Thumb::Start) => (s.min, end),
            (SliderValue::Range(start, _), Thumb::End) => (start, s.max),
            (SliderValue::Single(_), _) => (s.min, s.max),
        };
        let value = s.value().thumb(thumb);
        let step = s.accessibility_step();
        let actions: [(AccessibleAction, f32); 2] = [
            (AccessibleAction::Increment, step),
            (AccessibleAction::Decrement, -step),
        ];
        element
            .role(Role::Slider)
            .when_some(label, |this, label| this.aria_label(label))
            .aria_numeric_value(s.spoken(value))
            .when_some(value_text, |this, format| this.aria_value(format(value)))
            .aria_min_numeric_value(s.spoken(min))
            .aria_max_numeric_value(s.spoken(max))
            .aria_numeric_value_step(s.spoken(step))
            .aria_orientation(match axis {
                Axis::Horizontal => Orientation::Horizontal,
                Axis::Vertical => Orientation::Vertical,
            })
            // Keep the current focus in the dispatch tree when the slider is disabled while focused, so Tab can
            // still leave in either direction.
            .when(!disabled || focus.is_focused(window), |this| {
                this.track_focus(
                    &focus
                        .clone()
                        .tab_index(tab_index)
                        .tab_stop(tab_stop && !disabled),
                )
            })
            .when(!disabled, |this| {
                let this = actions.into_iter().fold(this, |this, (action, delta)| {
                    let state = state.clone();
                    this.on_a11y_action(action, move |_, _, cx| {
                        state.update(cx, |state, cx| state.step_thumb(thumb, delta, cx));
                    })
                });
                let set_value = state.clone();
                let keys = state.clone();
                this.on_a11y_action(AccessibleAction::SetValue, move |data, _, cx| {
                    set_value.update(cx, |state, cx| state.set_thumb_value(thumb, data, cx));
                })
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    keys.update(cx, |state, cx| {
                        let range = state.max - state.min;
                        let step = state.accessibility_step();
                        if let Some(delta) = key_delta(&event.keystroke, axis, rtl, step, range) {
                            state.step_thumb(thumb, delta, cx);
                            cx.stop_propagation();
                        }
                    });
                })
            })
    }
}

impl RenderOnce for Slider {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.slider.then(&self.parts);
        let theme = cx.theme();
        let (colors, size, t) = (theme.colors, theme.size, theme.size.toggle(self.size));
        let thumb_material = theme.material.control;
        let radius = theme.radius.full;
        let label_radius = theme.radius.md;
        let tokens = theme.parts.track;
        let label_role = theme.text.control(ControlSize::Small);
        let scale = cx.text_scale_factor();
        let motion = SliderMotion::from_theme(&theme.motion);
        let transition = match self.motion.take() {
            Some(customize) => customize(motion),
            None => motion,
        }
        .thumb;
        let reduce_motion = theme.motion.reduce_motion;
        let (axis, disabled) = (self.axis, self.disabled);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let entity_id = self.state.entity_id();
        // How far either side of a thumb a press still takes it (Flutter's thumb touch radius).
        let touch_radius = t.slider_thumb.max(size.min_touch_target) / 2.;

        let (value, fractions, held) = {
            let s = self.state.read(cx);
            (s.value(), s.fractions(), s.held_thumb())
        };
        let held_any = held.is_some();
        let view = window.use_keyed_state(("slider-view", entity_id), cx, |_, cx| SliderView {
            focus: [cx.focus_handle(), cx.focus_handle()],
            thumbs: [fractions.start, fractions.end].map(|at| ThumbMotion::new(at, reduce_motion)),
        });
        // A held thumb follows the finger; a key, click or screen reader step slides it.
        let transition = (!held_any).then_some(transition);
        let (focus, at) = view.update(cx, |view, cx| {
            let [start, end] = &mut view.thumbs;
            let at = [
                start.sample(fractions.start, transition.clone(), window, cx),
                end.sample(fractions.end, transition, window, cx),
            ];
            (view.focus.clone(), at)
        });
        let focus = [
            focus[0].clone(),
            self.focus_handle.clone().unwrap_or(focus[1].clone()),
        ];
        let focus_of = |thumb: Thumb| match thumb {
            Thumb::Start => &focus[0],
            Thumb::End => &focus[1],
        };
        let node = |thumb: Thumb| ThumbNode {
            thumb,
            state: &self.state,
            focus: focus_of(thumb),
            label: thumb_label(
                value,
                thumb,
                self.accessibility_label.as_ref(),
                self.thumb_labels.as_ref(),
            ),
            value_text: self.value_text.clone(),
            axis,
            disabled,
            tab_index: self.tab_index,
            tab_stop: self.tab_stop,
        };

        let ink = ink(disabled, &colors);
        let track_color = if disabled { colors.muted } else { colors.input };
        // G7: with a gap the track box draws no fill of its own: its pieces do.
        let track_fill = match tokens.gap > Pixels::ZERO {
            true => gpui::transparent_black(),
            false => track_color,
        };
        // Along the track from the minimum end: which edge that is, per axis and direction.
        let place = move |el: Div, from: f32, length: Option<f32>| -> Div {
            let el = match (axis, rtl) {
                (Axis::Vertical, _) => el.bottom(relative(from)),
                (Axis::Horizontal, true) => el.right(relative(from)),
                (Axis::Horizontal, false) => el.left(relative(from)),
            };
            match (length, axis, rtl) {
                (None, _, _) => el,
                (Some(to), Axis::Vertical, _) => el.top(relative(1. - to)),
                (Some(to), Axis::Horizontal, true) => el.left(relative(1. - to)),
                (Some(to), Axis::Horizontal, false) => el.right(relative(1. - to)),
            }
        };
        // (range, reversed) → where the fill runs: from the start thumb (or the minimum) to the end thumb, or from a
        // reversed single value's thumb to the maximum.
        let (fill_from, fill_to) = match (value.is_range(), self.reverse) {
            (true, _) => (at[0], at[1]),
            (false, false) => (0., at[1]),
            (false, true) => (at[1], 1.),
        };
        // The states known now; the pointer's hover is GPUI's.
        let active = |pressed: bool, focus_visible: bool| -> Vec<State> {
            [
                (pressed, State::Pressed),
                (focus_visible, State::FocusVisible),
                (disabled, State::Disabled),
            ]
            .into_iter()
            .filter_map(|(on, state)| on.then_some(state))
            .collect()
        };
        let hover: &[PointerStyle] = if disabled {
            &[]
        } else {
            &[bare(State::Hovered, Pointer::Hover)]
        };
        let bar_states = active(held_any, false);
        let parts = &self.parts;
        let piece_fill = parts.resolve(SliderPart::Track, &bar_states).background;
        // Across the track: the whole of it, or (G7) `indicator_thickness` centred on it.
        let across = move |el: Div, thickness: Option<Pixels>| -> Div {
            match (thickness, axis) {
                (None, Axis::Horizontal) => el.top_0().h_full(),
                (None, Axis::Vertical) => el.left_0().w_full(),
                (Some(th), Axis::Horizontal) => el.top((t.slider_track - th) / 2.).h(th),
                (Some(th), Axis::Vertical) => el.left((t.slider_track - th) / 2.).w(th),
            }
        };
        // G7: a margin on the edge a piece starts (`end` false) or ends at, to open a gap at a thumb.
        let edge_margin = move |el: Div, end: bool, by: Pixels| -> Div {
            match (axis, rtl, end) {
                (Axis::Vertical, _, false) => el.mb(by),
                (Axis::Vertical, _, true) => el.mt(by),
                (Axis::Horizontal, true, false) | (Axis::Horizontal, false, true) => el.mr(by),
                (Axis::Horizontal, true, true) | (Axis::Horizontal, false, false) => el.ml(by),
            }
        };
        let gapped = tokens.gap > Pixels::ZERO;
        // G7: the thumb's extent along the track (a bar thumb is narrower than it is tall) and across it.
        let along = tokens.thumb_width.unwrap_or(t.slider_thumb);
        let gap_by = along / 2. + tokens.gap;
        let pieces = match gapped {
            true => track_pieces(value.is_range(), self.reverse, at),
            false => vec![Piece {
                from: fill_from,
                to: fill_to,
                gap_before: false,
                gap_after: false,
                active: true,
            }],
        };
        let pieces: Vec<AnyElement> = pieces
            .into_iter()
            .filter(|piece| !gapped || piece.to > piece.from)
            .map(|piece| {
                let el = place(div(), piece.from, Some(piece.to)).absolute();
                let el = [(false, piece.gap_before), (true, piece.gap_after)]
                    .into_iter()
                    .filter(|(_, gap)| *gap)
                    .fold(el, |el, (end, _)| edge_margin(el, end, gap_by));
                match piece.active {
                    true => {
                        let fill = across(el, tokens.indicator_thickness)
                            .debug_selector(|| "slider-fill".into())
                            .rounded(radius)
                            .bg(ink)
                            .id("range");
                        apply_part(
                            parts,
                            SliderPart::Range,
                            fill,
                            &bar_states,
                            hover,
                            Some(SLIDER_GROUP.into()),
                        )
                        .into_any_element()
                    }
                    // Only a gap cuts the track into pieces; each takes the track's colour, the Track part's fill
                    // when the look's sheet gives one.
                    false => across(el, None)
                        .debug_selector(|| "slider-track-piece".into())
                        .rounded(radius)
                        .bg(track_color)
                        .when_some(piece_fill.clone(), |el, fill| el.bg(fill))
                        .into_any_element(),
                }
            })
            .collect();
        // G7: a dot of `stop_size` inside each end the fill does not start from.
        let stops: Vec<AnyElement> = match tokens.stop_size > Pixels::ZERO {
            true => stop_ends(value.is_range(), self.reverse)
                .iter()
                .map(|&end| {
                    let inset = (t.slider_track - tokens.stop_size) / 2.;
                    let by = if end > 0. {
                        -(tokens.stop_size + inset)
                    } else {
                        inset
                    };
                    let el = edge_margin(place(div(), end, None).absolute(), false, by);
                    let el = match axis {
                        Axis::Horizontal => el.top(inset),
                        Axis::Vertical => el.left(inset),
                    };
                    apply_part(
                        parts,
                        SliderPart::Stop,
                        el.size(tokens.stop_size)
                            .debug_selector(move || format!("slider-stop-{end}"))
                            .rounded(radius)
                            .bg(ink)
                            .id(("slider-stop", end as usize)),
                        &bar_states,
                        &[],
                        None,
                    )
                    .into_any_element()
                })
                .collect(),
            false => Vec::new(),
        };
        let cross = (t.slider_track - t.slider_thumb) / 2.;
        let half = -(along / 2.);
        let (outset, ring) = ring_band(cx.theme().parts.ring, size.focus_ring_width);
        let thumbs = Thumb::of(value).iter().map(|&thumb| {
            let at = match thumb {
                Thumb::Start => at[0],
                Thumb::End => at[1],
            };
            // The ring shows for keyboard focus only (focus-visible), as every other control's.
            let ringed = focus_of(thumb).is_focused(window) && window.last_input_was_keyboard();
            let positioned = place(div(), at, None)
                .debug_selector(move || format!("slider-thumb-{thumb:?}"))
                .absolute()
                .map(|this| match axis {
                    Axis::Horizontal => this.w(along).h(t.slider_thumb),
                    Axis::Vertical => this.w(t.slider_thumb).h(along),
                })
                .rounded(radius)
                .border(size.border_width * 2.)
                .border_color(ink)
                .material(thumb_material)
                .flex()
                .items_center()
                .justify_center()
                .children(
                    self.thumb_slot
                        .as_ref()
                        .map(|slot| slot(thumb, value.thumb(thumb))),
                )
                .when_some(tokens.inner_thumb, |this, diameter| {
                    this.child(apply_part(
                        parts,
                        SliderPart::InnerThumb,
                        div()
                            .id(match thumb {
                                Thumb::Start => "slider-inner-start",
                                Thumb::End => "slider-inner-end",
                            })
                            .debug_selector(|| "slider-inner-thumb".into())
                            .size(diameter)
                            .rounded(radius)
                            .bg(ink),
                        &active(held == Some(thumb), ringed),
                        hover,
                        None,
                    ))
                })
                .when(tokens.value_label && held == Some(thumb), |this| {
                    let text = match &self.value_text {
                        Some(format) => format(value.thumb(thumb)),
                        None => value.thumb(thumb).to_string().into(),
                    };
                    let label = apply_part(
                        parts,
                        SliderPart::ValueLabel,
                        div()
                            .id("slider-value-label")
                            .debug_selector(|| "slider-value-label".into())
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(label_radius)
                            .bg(colors.foreground)
                            .text_color(colors.background)
                            .whitespace_nowrap()
                            .typeset(label_role, scale)
                            .child(text),
                        &active(true, ringed),
                        &[],
                        None,
                    );
                    // Above a horizontal slider's thumb, beside a vertical one's, centred on it.
                    this.child(match axis {
                        Axis::Horizontal => div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(relative(1.))
                            .mb(px(8.))
                            .flex()
                            .justify_center()
                            .child(label),
                        Axis::Vertical => div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right(relative(1.))
                            .mr(px(8.))
                            .flex()
                            .items_center()
                            .child(label),
                    })
                })
                .when(ringed, |this| {
                    this.child(
                        div()
                            .debug_selector(|| "slider-focus-ring".into())
                            .absolute()
                            .top(-outset)
                            .left(-outset)
                            .right(-outset)
                            .bottom(-outset)
                            .rounded(radius)
                            .border(ring)
                            .border_color(colors.ring),
                    )
                });
            let positioned = match (axis, rtl) {
                (Axis::Vertical, _) => positioned.left(cross).mb(half),
                (Axis::Horizontal, true) => positioned.top(cross).mr(half),
                (Axis::Horizontal, false) => positioned.top(cross).ml(half),
            };
            let element = positioned.id(match thumb {
                Thumb::Start => "slider-thumb-start",
                Thumb::End => "slider-thumb-end",
            });
            let element = apply_part(
                parts,
                SliderPart::Thumb,
                element,
                &active(held == Some(thumb), ringed),
                hover,
                None,
            );
            // A range's thumbs are each a slider node; a single value's node is the whole slider.
            match value.is_range() {
                true => node(thumb)
                    .apply(element, window, cx)
                    .a11y_disabled(disabled)
                    .into_any_element(),
                false => element.into_any_element(),
            }
        });
        let thumbs: Vec<_> = thumbs.collect();

        let bounds_state = self.state.clone();
        let track = div()
            .id("track")
            .debug_selector(|| "slider-track".into())
            .relative()
            .flex_none()
            .rounded(radius)
            .bg(track_fill)
            .when(axis == Axis::Horizontal, |this| {
                this.w_full().h(t.slider_track)
            })
            .when(axis == Axis::Vertical, |this| {
                this.h_full().w(t.slider_track)
            })
            .map(|track| {
                apply_part(
                    parts,
                    SliderPart::Track,
                    track,
                    &bar_states,
                    hover,
                    Some(SLIDER_GROUP.into()),
                )
            })
            // Records the track's bounds, which pointer positions map through.
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if bounds_state.read(cx).bounds != bounds {
                            bounds_state.update(cx, |state, _| state.bounds = bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(pieces)
            .children(stops)
            .children(thumbs);

        // Touch: GPUI offers a finger drag as a `TouchDragEvent`; `on_drag` below is mouse-only.
        let touch_layer = (!disabled).then(|| {
            let state = self.state.clone();
            touch_drag_layer(move |event, hit, window, cx| {
                let rtl = LayoutDirection::global(cx).is_rtl();
                state.update(cx, |state, cx| {
                    state.touch_drag(event, axis, hit, touch_radius, rtl, window, cx)
                });
            })
        });

        let root = self
            .base
            .debug_selector(|| "slider-root".into())
            .group(SLIDER_GROUP)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .when(axis == Axis::Horizontal, |this| {
                this.w_full().min_h(size.min_touch_target)
            })
            .when(axis == Axis::Vertical, |this| {
                this.h_full().min_w(size.min_touch_target)
            });
        let root = match value.is_range() {
            // A range is a group of two slider nodes.
            true => root
                .role(Role::Group)
                .when_some(self.accessibility_label.clone(), |this, label| {
                    this.aria_label(label)
                }),
            false => node(Thumb::End).apply(root, window, cx),
        };
        let state = self.state.clone();
        let focus_thumb =
            move |focus: &[FocusHandle; 2], thumb: Thumb, window: &mut Window, cx: &mut App| {
                let handle = match thumb {
                    Thumb::Start => &focus[0],
                    Thumb::End => &focus[1],
                };
                window.focus(handle, cx);
            };
        root.when(!disabled, |this| {
            this.on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                let focus = focus.clone();
                move |event, window, cx| {
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    let thumb = state.update(cx, |state, cx| {
                        state.press(axis, event.position, touch_radius, rtl, window, cx)
                    });
                    if let Some(thumb) = thumb {
                        focus_thumb(&focus, thumb, window, cx);
                    }
                }
            })
            .on_drag(SliderDrag(entity_id), |drag, _, _, cx| {
                cx.stop_propagation();
                cx.new(|_| drag.clone())
            })
            .on_drag_move({
                let state = state.clone();
                let focus = focus.clone();
                move |event: &gpui::DragMoveEvent<SliderDrag>, window, cx| {
                    if event.drag(cx).0 != entity_id {
                        return;
                    }
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    let position = event.event.position;
                    let decided = state.update(cx, |state, cx| {
                        state.drag_to(axis, position, touch_radius, rtl, window, cx)
                    });
                    if let Some(thumb) = decided {
                        focus_thumb(&focus, thumb, window, cx);
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let state = state.clone();
                move |_, window, cx| state.update(cx, |state, cx| state.release(window, cx))
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                state.update(cx, |state, cx| state.release(window, cx))
            })
        })
        .child(track)
        .children(touch_layer)
        .a11y_disabled(disabled)
    }
}

pub mod elastic; // the owner's design, calmer: the knob follows the finger, stretches and springs home

#[cfg(test)]
mod tests;
