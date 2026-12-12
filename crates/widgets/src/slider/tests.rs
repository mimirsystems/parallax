//! gpui-base's slider tests, one row or test per source test (named after it; the value-mapping ones went with
//! `ValueMapping`), plus each input through GPUI's test platform: keys, mouse, touch and the screen reader.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Context, Keystroke, Modifiers, MouseButton, Render, TestAppContext, TouchEvent, TouchId,
    TouchPhase, VisualTestContext,
    accesskit::{Action, ActionData},
    point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::{init_with_theme, redraw_with_sheet},
    toggle_control::tests::{act, node, nodes},
};

#[test]
fn legacy_value_conversions_and_clamping_are_preserved() {
    assert_eq!(SliderValue::from(5.), SliderValue::Single(5.));
    assert_eq!(SliderValue::from((2., 8.)), SliderValue::Range(2., 8.));
    assert_eq!(SliderValue::from(2.0..8.0), SliderValue::Range(2., 8.));
    assert_eq!(
        SliderValue::Range(-1., 12.).clamp(0., 10.),
        SliderValue::Range(0., 10.)
    );
}

/// gpui-base's `legacy_linear_state_keeps_percentage_and_range_ordering` and
/// `min_can_be_set_above_the_default_max_before_max`: (state) → where the fill runs.
#[test]
fn fractions_follow_the_value_and_builder_order() {
    let rows = [
        (
            SliderState::new()
                .min(0.)
                .max(200.)
                .default_value((50., 150.)),
            0.25..0.75,
        ),
        (
            SliderState::new().min(150.).max(200.).default_value(175.),
            0.0..0.5,
        ),
        (
            SliderState::new()
                .default_value((160., 180.))
                .min(150.)
                .max(200.),
            0.2..0.6,
        ),
        // Clamped into the range.
        (SliderState::new().default_value(150.), 0.0..1.0),
        // An empty range stands at the start.
        (
            SliderState::new().min(5.).max(5.).default_value(5.),
            0.0..0.0,
        ),
    ];
    for (ix, (state, fractions)) in rows.into_iter().enumerate() {
        assert_eq!(state.fractions(), fractions, "row {ix}");
    }
}

/// gpui-base's `keys_map_to_steps`: (key, axis, rtl) → delta, with step 5 over a range of 100.
#[test]
fn keys_map_to_steps() {
    let h = Axis::Horizontal;
    let v = Axis::Vertical;
    let rows = [
        ("right", h, false, Some(5.)),
        ("left", h, false, Some(-5.)),
        ("up", h, false, Some(5.)),
        ("down", h, false, Some(-5.)),
        ("pageup", h, false, Some(50.)),
        ("pagedown", h, false, Some(-50.)),
        ("home", h, false, Some(-100.)),
        ("end", h, false, Some(100.)),
        ("right", v, false, Some(5.)),
        ("down", v, false, Some(-5.)),
        ("a", h, false, None),
        ("ctrl-right", h, false, None),
        ("shift-home", v, false, None),
        // Right to left turns only a horizontal slider's left and right.
        ("right", h, true, Some(-5.)),
        ("left", h, true, Some(5.)),
        ("up", h, true, Some(5.)),
        ("home", h, true, Some(-100.)),
        ("right", v, true, Some(5.)),
    ];
    for (key, axis, rtl, delta) in rows {
        let keystroke = Keystroke::parse(key).expect("a valid keystroke");
        assert_eq!(
            key_delta(&keystroke, axis, rtl, 5., 100.),
            delta,
            "{key} {axis:?} rtl {rtl}"
        );
    }
}

/// A snapped value never falls below `min`, even when `min` is off the step grid: the precision rounding must not
/// move the floor down.
#[test]
fn a_snapped_value_never_falls_below_min() {
    let rows = [
        ("off-grid min", 0.123, 0.123, 10., 0.1, 0.123),
        ("an ordinary step", 1., 0., 10., 1., 1.),
    ];
    for (name, value, min, max, step, expected) in rows {
        let got = snap_value_to_step(value, min, max, step);
        assert!(got >= min, "{name}: {got} < {min}");
        assert!((got - expected).abs() < 1e-9, "{name}: {got} != {expected}");
    }
}

/// gpui-base's `dragging_snaps_from_min`: (value, min, max, step) → snapped.
#[test]
fn dragging_snaps_from_min() {
    let rows = [
        // Steps count from `min`: 3 + 5k, not multiples of 5.
        (9.4, 3., 100., 5., 8.),
        (11., 3., 100., 5., 13.),
        // A step past the end stays inside the range.
        (99., 3., 100., 5., 98.),
        (100., 0., 99., 10., 99.),
        // A step that is not a positive finite number leaves the value continuous.
        (42.5, 0., 100., 0., 42.5),
        (42.5, 0., 100., -5., 42.5),
        (42.5, 0., 100., f32::NAN, 42.5),
        (42.5, 0., 100., f32::INFINITY, 42.5),
    ];
    for (value, min, max, step, snapped) in rows {
        assert_eq!(
            snap_to_step(value, min, max, step),
            snapped,
            "{value} step {step}"
        );
    }
}

/// gpui-base's `accessibility_steps_move_only_the_stepped_thumb`, `accessibility_steps_land_on_the_step_grid`,
/// `stepping_leaves_an_invalid_value_or_range_alone` and `an_accessibility_step_keeps_a_range`:
/// (value, thumb, delta, min, max, step) → value.
#[test]
fn steps_move_one_thumb_onto_the_grid_and_clamp() {
    use SliderValue::{Range as R, Single as S};
    use Thumb::{End, Start};
    let rows = [
        (R(20., 60.), End, 1., 0., 100., 1., R(20., 61.), "end up"),
        (
            R(20., 20.),
            End,
            -1.,
            0.,
            100.,
            1.,
            R(20., 20.),
            "the end never passes the start",
        ),
        (S(99.5), End, 1., 0., 100., 1., S(100.), "clamped at max"),
        (S(0.), End, -1., 0., 100., 1., S(0.), "clamped at min"),
        (
            R(20., 60.),
            Start,
            -1.,
            0.,
            100.,
            1.,
            R(19., 60.),
            "start down",
        ),
        (
            R(60., 60.),
            Start,
            1.,
            0.,
            100.,
            1.,
            R(60., 60.),
            "the start never passes the end",
        ),
        (
            R(25., 61.),
            Start,
            100.,
            0.,
            100.,
            1.,
            R(61., 61.),
            "a thumb stops at the other",
        ),
        (S(33.), End, 10., 0., 100., 10., S(40.), "onto the grid up"),
        (
            S(33.),
            End,
            -10.,
            0.,
            100.,
            10.,
            S(20.),
            "onto the grid down",
        ),
        (
            S(33.),
            End,
            0.5,
            0.,
            100.,
            0.,
            S(33.5),
            "a continuous slider does not snap",
        ),
        (S(50.), End, 1., 100., 0., 1., S(50.), "min above max"),
        (
            R(60., 20.),
            Start,
            1.,
            0.,
            100.,
            1.,
            R(60., 20.),
            "a reversed range",
        ),
    ];
    for (value, thumb, delta, min, max, step, expected, why) in rows {
        assert_eq!(
            step_thumb(value, thumb, delta, min, max, step),
            expected,
            "{why}"
        );
    }
    let nan = step_thumb(S(f32::NAN), End, 1., 0., 100., 1.);
    assert!(nan.end().is_nan(), "a NaN value does not jump to max");
}

/// gpui-base's `a_continuous_slider_steps_by_a_hundredth_of_its_range`.
#[test]
fn a_continuous_slider_steps_by_a_hundredth_of_its_range() {
    for step in [0., -1., f32::NAN] {
        let state = SliderState::new().min(0.).max(200.).step(step);
        assert_eq!(state.accessibility_step(), 2., "step {step}");
    }
    assert_eq!(SliderState::new().step(5.).accessibility_step(), 5.);
}

/// A 200 px wide (or tall) slider and the events it emitted.
struct Harness {
    state: Entity<SliderState>,
    axis: Axis,
    disabled: bool,
    /// The builder settings a test adds.
    configure: fn(Slider) -> Slider,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).h(px(200.)).flex().child((self.configure)(
            Slider::new(&self.state)
                .axis(self.axis)
                .disabled(self.disabled)
                .accessibility_label("Volume"),
        ))
    }
}

type Events = Rc<RefCell<Vec<SliderEvent>>>;

struct Fixture<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<Harness>,
    state: Entity<SliderState>,
    events: Events,
}

impl Fixture<'_> {
    fn draw(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn value(&mut self) -> SliderValue {
        self.state.read_with(self.cx, |state, _| state.value())
    }

    fn take(&mut self) -> Vec<SliderEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }

    fn focus(&mut self) {
        self.cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
    }

    fn set_disabled(&mut self, disabled: bool) {
        self.view.update(self.cx, |view, cx| {
            view.disabled = disabled;
            cx.notify();
        });
        self.draw();
    }

    fn touch(&mut self, phase: TouchPhase, x: f32, y: f32) {
        self.cx
            .simulate_event(TouchEvent::new(TouchId(1), phase, point(px(x), px(y))));
        self.cx.executor().advance_clock(Duration::from_millis(16));
        self.cx.run_until_parked();
        self.draw();
    }
}

fn fixture(cx: &mut TestAppContext, state: SliderState, axis: Axis) -> Fixture<'_> {
    configured(cx, state, axis, |slider| slider)
}

fn configured(
    cx: &mut TestAppContext,
    state: SliderState,
    axis: Axis,
    configure: fn(Slider) -> Slider,
) -> Fixture<'_> {
    cx.update(init_with_theme);
    let events = Events::default();
    let (view, cx) = cx.add_window_view(|_, cx| Harness {
        state: cx.new(|_| state),
        axis,
        disabled: false,
        configure,
    });
    let state = view.read_with(cx, |view, _| view.state.clone());
    cx.update({
        let events = events.clone();
        |_, cx| {
            cx.subscribe(&state, move |_, event: &SliderEvent, _| {
                events.borrow_mut().push(*event)
            })
            .detach()
        }
    });
    let mut f = Fixture {
        cx,
        view,
        state,
        events,
    };
    f.draw();
    f
}

/// The horizontal track's centre line: the root is the touch target's 48 px tall, the track centred in it.
const Y: f32 = 24.;

/// gpui-base's `a_focused_slider_steps_on_keys_and_reports_each_step`: each key row reports a change then a release
/// at the new value; at an end, with a modifier, or disabled, a key reports nothing.
#[gpui::test]
fn a_focused_slider_steps_on_keys_and_reports_each_step(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().step(5.).default_value(50.),
        Axis::Horizontal,
    );
    f.focus();
    let rows = [
        ("right", 55.),
        ("left", 50.),
        ("up", 55.),
        ("down", 50.),
        ("pageup", 100.),
        ("pagedown", 50.),
        ("home", 0.),
        ("end", 100.),
    ];
    for (key, value) in rows {
        press(f.cx, key);
        let value = SliderValue::Single(value);
        assert_eq!(
            f.take(),
            [SliderEvent::Change(value), SliderEvent::Release(value)],
            "{key}"
        );
    }
    for key in ["end", "pageup", "ctrl-left"] {
        press(f.cx, key);
    }
    f.set_disabled(true);
    press(f.cx, "home");
    assert!(f.take().is_empty());
    assert_eq!(f.value(), SliderValue::Single(100.));
}

/// Right to left: a horizontal slider's right arrow moves toward its minimum.
#[gpui::test]
fn right_to_left_mirrors_left_and_right(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().default_value(50.), Axis::Horizontal);
    f.cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    f.focus();
    for (key, value) in [("right", 49.), ("left", 50.), ("left", 51.), ("up", 52.)] {
        press(f.cx, key);
        assert_eq!(f.value(), SliderValue::Single(value), "{key}");
    }
}

/// Mouse: a press jumps the thumb to its step and reports a change, a drag follows, the release reports once.
/// (gpui-base's `a_drag_snaps_to_steps_counted_from_min` and `a_dropped_thumb_stands_at_its_value`.)
#[gpui::test]
fn a_press_jumps_and_a_drag_snaps_to_steps(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().min(3.).max(103.).step(5.),
        Axis::Horizontal,
    );
    // 12 px of 200 is 6: between the steps 8 and 13 counted from 3, nearer 8.
    f.cx.simulate_mouse_down(
        point(px(12.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.draw();
    assert_eq!(f.value(), SliderValue::Single(8.));
    f.cx.simulate_mouse_move(
        point(px(60.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.cx.simulate_mouse_move(
        point(px(101.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.cx.simulate_mouse_up(
        point(px(101.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.draw();
    assert_eq!(f.value(), SliderValue::Single(53.));
    let events = f.take();
    assert_eq!(
        events[..2],
        [
            SliderEvent::Start(SliderValue::Single(0.)),
            SliderEvent::Change(SliderValue::Single(8.))
        ]
    );
    assert_eq!(
        events.last(),
        Some(&SliderEvent::Release(SliderValue::Single(53.)))
    );
    let releases = events
        .iter()
        .filter(|event| matches!(event, SliderEvent::Release(_)))
        .count();
    assert_eq!(releases, 1);
    // Off the end the thumb stays at the end.
    f.cx.simulate_mouse_down(
        point(px(150.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    f.draw();
    // The first move starts GPUI's drag; the moves after it move the thumb.
    for x in [170., 400.] {
        f.cx.simulate_mouse_move(point(px(x), px(Y)), MouseButton::Left, Modifiers::default());
    }
    f.cx.simulate_mouse_up(
        point(px(400.), px(Y)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(f.value(), SliderValue::Single(103.));
}

/// gpui-base's `a_right_to_left_slider_grows_from_the_right`: 30 px from the left is 70 px from the start edge.
#[gpui::test]
fn a_right_to_left_slider_grows_from_the_right(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().step(25.), Axis::Horizontal);
    f.cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    f.draw();
    f.cx.simulate_click(point(px(60.), px(Y)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Single(75.));
}

/// Vertical: the minimum is at the bottom; up and down step it.
#[gpui::test]
fn a_vertical_slider_grows_upward(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().step(25.), Axis::Vertical);
    f.cx.simulate_click(point(px(24.), px(40.)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Single(75.));
    press(f.cx, "down");
    assert_eq!(f.value(), SliderValue::Single(50.));
}

/// gpui-base's `a_zero_step_drags_continuously`.
#[gpui::test]
fn a_zero_step_drags_continuously(cx: &mut TestAppContext) {
    for step in [0., -5., f32::NAN, f32::INFINITY] {
        let mut f = fixture(cx, SliderState::new().step(step), Axis::Horizontal);
        f.cx.simulate_click(point(px(60.), px(Y)), Modifiers::default());
        let value = f.value().end();
        assert!((value - 30.).abs() < 1e-3, "step {step}: {value}");
    }
}

/// Touch: a tap jumps the thumb (GPUI's touch to mouse); a drag moves it once past the touch slop, with one release.
#[gpui::test]
fn a_tap_jumps_and_a_touch_drag_moves_the_thumb(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new(), Axis::Horizontal);
    tap(f.cx, point(px(150.), px(Y)));
    assert_eq!(f.value(), SliderValue::Single(75.));
    f.take();

    f.touch(TouchPhase::Started, 40., Y);
    f.touch(TouchPhase::Moved, 42., Y);
    assert_eq!(
        f.value(),
        SliderValue::Single(75.),
        "inside the slop the thumb stays"
    );
    f.touch(TouchPhase::Moved, 80., Y);
    f.touch(TouchPhase::Moved, 100., Y);
    f.touch(TouchPhase::Ended, 100., Y);
    assert_eq!(f.value(), SliderValue::Single(50.));
    let releases: Vec<_> = f
        .take()
        .into_iter()
        .filter(|event| matches!(event, SliderEvent::Release(_)))
        .collect();
    assert_eq!(releases, [SliderEvent::Release(SliderValue::Single(50.))]);
}

/// Touch on a vertical slider: a slow drag (each move under the 36 px pan slop) is the slider's vertical drag, not
/// GPUI's pan (patch 0138: it competed as a pan before, which the pan always beat).
#[gpui::test]
fn a_slow_touch_drag_moves_a_vertical_thumb(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new(), Axis::Vertical);
    f.touch(TouchPhase::Started, 24., 150.);
    f.touch(TouchPhase::Moved, 24., 140.);
    f.touch(TouchPhase::Moved, 24., 125.);
    f.touch(TouchPhase::Moved, 24., 100.);
    f.touch(TouchPhase::Ended, 24., 100.);
    assert_eq!(f.value(), SliderValue::Single(50.));
}

/// Disabled: no key, click, tap, drag or screen reader action changes the value.
#[gpui::test]
fn a_disabled_slider_rejects_every_input(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().default_value(50.), Axis::Horizontal);
    f.cx.simulate_a11y_activation();
    f.set_disabled(true);
    f.focus();
    press(f.cx, "right");
    f.cx.simulate_click(point(px(20.), px(Y)), Modifiers::default());
    tap(f.cx, point(px(20.), px(Y)));
    f.touch(TouchPhase::Started, 40., Y);
    f.touch(TouchPhase::Moved, 120., Y);
    f.touch(TouchPhase::Ended, 120., Y);
    for (action, data) in [
        (Action::Increment, None),
        (Action::SetValue, Some(ActionData::NumericValue(10.))),
    ] {
        act(f.cx, "Volume", action, data);
    }
    assert_eq!(f.value(), SliderValue::Single(50.));
    assert!(f.take().is_empty());
    let (_, slider) = node(f.cx, "Volume");
    assert!(slider.is_disabled());
}

/// gpui-base's `a_slider_takes_focus_on_its_own_node`, `a_continuous_slider_reports_a_usable_step`,
/// `an_accessibility_step_reports_a_change_then_a_release` and `accessibility_set_value_moves_the_reported_thumb`,
/// through the window's tree: the node's numbers, then each action row → value.
#[gpui::test]
fn screen_readers_read_and_move_the_slider(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().step(5.).default_value(50.),
        Axis::Horizontal,
    );
    f.cx.simulate_a11y_activation();
    f.focus();
    let (_, slider) = node(f.cx, "Volume");
    assert_eq!(slider.role(), Role::Slider);
    assert_eq!(slider.numeric_value(), Some(50.));
    assert_eq!(slider.min_numeric_value(), Some(0.));
    assert_eq!(slider.max_numeric_value(), Some(100.));
    assert_eq!(slider.numeric_value_step(), Some(5.));
    for action in [
        Action::Increment,
        Action::Decrement,
        Action::SetValue,
        Action::Focus,
    ] {
        assert!(slider.supports_action(action), "{action:?}");
    }

    let rows = [
        (Action::Increment, None, 55.),
        (Action::Decrement, None, 50.),
        (Action::SetValue, Some(ActionData::NumericValue(72.)), 70.),
        (
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
            70.,
        ),
        (Action::SetValue, Some(ActionData::NumericValue(500.)), 100.),
        (Action::Increment, None, 100.),
    ];
    for (action, data, value) in rows {
        act(f.cx, "Volume", action, data.clone());
        assert_eq!(f.value(), SliderValue::Single(value), "{action:?} {data:?}");
        let (_, slider) = node(f.cx, "Volume");
        assert_eq!(slider.numeric_value(), Some(f64::from(value)));
    }
    // One change and one release per action that moved it (four of six).
    assert_eq!(f.take().len(), 8);
}

/// A range: one slider node per thumb, each bounded by the other, each with its own keys.
#[gpui::test]
fn a_range_has_a_slider_node_per_thumb(cx: &mut TestAppContext) {
    let mut f = fixture(
        cx,
        SliderState::new().default_value((20., 60.)),
        Axis::Horizontal,
    );
    f.cx.simulate_a11y_activation();
    let thumbs = |cx: &mut VisualTestContext| {
        let mut thumbs: Vec<_> = nodes(cx)
            .into_iter()
            .filter(|(_, node)| node.role() == Role::Slider)
            .map(|(_, node)| {
                (
                    node.numeric_value(),
                    node.min_numeric_value(),
                    node.max_numeric_value(),
                )
            })
            .collect();
        thumbs.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
        thumbs
    };
    assert_eq!(
        thumbs(f.cx),
        [
            (Some(20.), Some(0.), Some(60.)),
            (Some(60.), Some(20.), Some(100.))
        ]
    );
    // Tab reaches the start thumb, then the end thumb.
    f.focus();
    press(f.cx, "end");
    assert_eq!(
        f.value(),
        SliderValue::Range(60., 60.),
        "the start stops at the end"
    );
    f.focus();
    press(f.cx, "home");
    assert_eq!(
        f.value(),
        SliderValue::Range(60., 60.),
        "the end stops at the start"
    );
    press(f.cx, "end");
    assert_eq!(f.value(), SliderValue::Range(60., 100.));
    // A press moves the nearer thumb.
    f.cx.simulate_click(point(px(20.), px(Y)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Range(10., 100.));
}

/// React Aria's `roundToStepPrecision`: (value, step) → value rounded one decimal past the step's.
#[test]
fn values_round_to_the_step_precision() {
    let rows = [
        (f64::from(0.3f32), 0.1, 0.3),
        (f64::from(1.3f32), 0.1, 1.3),
        (12.345_67, 0.01, 12.346),
        (42.4, 1., 42.4),
        (f64::from(0.15f32), 0.05, 0.15),
    ];
    for (value, step, rounded) in rows {
        assert_eq!(
            round_to_step_precision(value, step),
            rounded,
            "{value} step {step}"
        );
    }
}

/// A sum of steps picks up binary noise: 9 × 0.1 is 0.90000004 in `f32`. Snapping rounds it to the step's precision,
/// so the value is the `f32` nearest 0.9. (value, min, max, step) → snapped.
#[test]
fn snapped_values_carry_no_float_noise() {
    let rows = [
        (0.9, 0., 10., 0.1, 0.9),
        (1.3, 0., 10., 0.1, 1.3),
        (0.7, 0.1, 10., 0.1, 0.7),
        (2.4, 0.1, 10., 0.1, 2.4),
    ];
    for (value, min, max, step, snapped) in rows {
        assert_eq!(
            snap_to_step(value, min, max, step),
            snapped,
            "{value} from {min}"
        );
    }
}

/// gpui-base's mapping tests, now that `ValueMapping` is back: (name, state, fraction of the value, value at the
/// track's middle). The asserts of `logarithmic_mapping_validation_is_preserved` became a linear fallback.
#[test]
fn value_mappings_place_values_along_the_track() {
    let rows: [(&str, SliderState, f32, f32); 6] = [
        (
            "legacy_logarithmic_state_keeps_mapping",
            SliderState::new()
                .min(1.)
                .max(1000.)
                .mapping(ValueMapping::Logarithmic)
                .default_value(10.),
            1. / 3.,
            1000f32.sqrt(),
        ),
        (
            "custom_mapping_round_trips_a_value_and_its_position",
            SliderState::new()
                .min(0.)
                .max(100.)
                .mapping(ValueMapping::custom(
                    |value| (value / 100.).sqrt(),
                    |fraction| fraction * fraction * 100.,
                ))
                .default_value(25.),
            0.5,
            25.,
        ),
        (
            "custom_mapping_clamps_its_inputs_and_outputs",
            SliderState::new()
                .min(0.)
                .max(10.)
                .mapping(ValueMapping::custom(|_| 2., |_| 1000.))
                .default_value(5.),
            1.,
            10.,
        ),
        (
            "custom_mapping_falls_back_from_non_finite_results",
            SliderState::new()
                .min(2.)
                .max(8.)
                .mapping(ValueMapping::custom(|_| f32::NAN, |_| f32::INFINITY))
                .default_value(5.),
            0.,
            2.,
        ),
        (
            "custom_mapping_tolerates_builder_bounds_in_any_order",
            SliderState::new()
                .max(20.)
                .min(10.)
                .mapping(ValueMapping::custom(
                    |value| (value - 10.) / 10.,
                    |fraction| 10. + fraction * 10.,
                ))
                .default_value(15.),
            0.5,
            15.,
        ),
        (
            "logarithmic_mapping_validation_is_preserved: a zero min maps linearly",
            SliderState::new()
                .mapping(ValueMapping::Logarithmic)
                .default_value(25.),
            0.25,
            50.,
        ),
    ];
    for (name, state, fraction, middle) in rows {
        assert!(
            (state.fractions().end - fraction).abs() < 1e-4,
            "{name}: {:?}",
            state.fractions()
        );
        let at_middle = state.mapping.to_value(0.5, state.min, state.max);
        assert!((at_middle - middle).abs() < 1e-3, "{name}: {at_middle}");
    }
}

/// A click a third of the way along a logarithmic 1..1000 slider lands on 10.
#[gpui::test]
fn a_logarithmic_slider_maps_the_pointer(cx: &mut TestAppContext) {
    let state = SliderState::new()
        .min(1.)
        .max(1000.)
        .mapping(ValueMapping::Logarithmic);
    let mut f = fixture(cx, state, Axis::Horizontal);
    f.cx.simulate_click(point(px(200. / 3.), px(Y)), Modifiers::default());
    assert_eq!(f.value(), SliderValue::Single(10.));
}

/// Flutter's `_defaultRangeThumbSelector`: (thumbs, tap, touch radius, travel toward the end) → thumb. All as
/// fractions of the track.
#[test]
fn the_range_thumb_selector_follows_flutter() {
    use Thumb::{End, Start};
    let rows = [
        (
            0.5..0.5,
            0.5,
            0.1,
            0.,
            None,
            "coincident, no movement: ambiguous",
        ),
        (
            0.5..0.5,
            0.5,
            0.1,
            -0.05,
            Some(Start),
            "coincident, toward the minimum",
        ),
        (
            0.5..0.5,
            0.52,
            0.1,
            0.05,
            Some(End),
            "coincident, toward the maximum",
        ),
        (
            0.45..0.5,
            0.47,
            0.1,
            -0.01,
            Some(Start),
            "overlapping touch targets",
        ),
        (
            0.2..0.8,
            0.3,
            0.1,
            0.,
            Some(Start),
            "apart: the nearer thumb",
        ),
        (0.2..0.8, 0.6, 0.1, 0., Some(End), "apart: the nearer thumb"),
        (
            0.2..0.8,
            0.5,
            0.1,
            0.,
            Some(End),
            "the midpoint goes to the end",
        ),
    ];
    for (thumbs, tap, radius, toward_end, thumb, why) in rows {
        assert_eq!(
            select_thumb(thumbs, tap, radius, toward_end),
            thumb,
            "{why}"
        );
    }
}

/// Coincident range thumbs part either way: a mouse press waits for the drag's direction, a touch drag uses its
/// travel past the slop. Before, the end thumb always took the press and stuck at the start thumb when pulled left.
/// (input, x after the press at the thumbs, value after release). A mouse's first move past GPUI's 2 px threshold
/// starts the drag; the moves after it move the thumb.
#[gpui::test]
fn coincident_thumbs_part_in_the_drag_direction(cx: &mut TestAppContext) {
    let rows = [
        ("mouse", [97., 60.], SliderValue::Range(30., 50.)),
        ("mouse", [103., 160.], SliderValue::Range(50., 80.)),
        ("touch", [102., 60.], SliderValue::Range(30., 50.)),
        ("touch", [98., 160.], SliderValue::Range(50., 80.)),
    ];
    for (input, xs, value) in rows {
        let mut f = fixture(
            cx,
            SliderState::new().default_value((50., 50.)),
            Axis::Horizontal,
        );
        match input {
            "mouse" => {
                f.cx.simulate_mouse_down(
                    point(px(100.), px(Y)),
                    MouseButton::Left,
                    Modifiers::default(),
                );
                f.draw();
                assert_eq!(f.take(), [], "{input}: a press on both thumbs waits");
                for x in xs {
                    f.cx.simulate_mouse_move(
                        point(px(x), px(Y)),
                        MouseButton::Left,
                        Modifiers::default(),
                    );
                }
                f.cx.simulate_mouse_up(
                    point(px(xs[1]), px(Y)),
                    MouseButton::Left,
                    Modifiers::default(),
                );
                f.draw();
            }
            _ => {
                f.touch(TouchPhase::Started, 100., Y);
                for x in xs {
                    f.touch(TouchPhase::Moved, x, Y);
                }
                f.touch(TouchPhase::Ended, xs[1], Y);
            }
        }
        assert_eq!(f.value(), value, "{input} {xs:?}");
        let events = f.take();
        assert_eq!(
            events.first(),
            Some(&SliderEvent::Start(SliderValue::Range(50., 50.))),
            "{input} {xs:?}"
        );
        assert_eq!(
            events.last(),
            Some(&SliderEvent::Release(value)),
            "{input} {xs:?}"
        );
    }
}

/// Flutter's `onChangeStart`: a press and a touch drag report `Start` once, before their first change; keys and
/// screen reader steps do not.
#[gpui::test]
fn a_held_thumb_reports_its_start(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new(), Axis::Horizontal);
    f.cx.simulate_click(point(px(50.), px(Y)), Modifiers::default());
    let start = |events: &[SliderEvent]| {
        events
            .iter()
            .filter(|event| matches!(event, SliderEvent::Start(_)))
            .count()
    };
    let events = f.take();
    assert_eq!(
        events[..2],
        [
            SliderEvent::Start(SliderValue::Single(0.)),
            SliderEvent::Change(SliderValue::Single(25.))
        ]
    );
    assert_eq!(start(&events), 1, "click");
    f.touch(TouchPhase::Started, 40., Y);
    f.touch(TouchPhase::Moved, 80., Y);
    f.touch(TouchPhase::Moved, 100., Y);
    f.touch(TouchPhase::Ended, 100., Y);
    assert_eq!(start(&f.take()), 1, "touch drag");
    press(f.cx, "right");
    assert_eq!(start(&f.take()), 0, "key");
}

/// Screen readers hear the value at the step's precision (0.3, not 0.30000001192092896) and the app's value text.
#[gpui::test]
fn screen_readers_hear_rounded_values_and_value_text(cx: &mut TestAppContext) {
    let mut f = configured(
        cx,
        SliderState::new().max(1.).step(0.1).default_value(0.3),
        Axis::Horizontal,
        |slider| slider.value_text(|value| format!("{:.0} %", value * 100.).into()),
    );
    f.cx.simulate_a11y_activation();
    f.focus();
    let (_, slider) = node(f.cx, "Volume");
    assert_eq!(slider.numeric_value(), Some(0.3));
    assert_eq!(slider.numeric_value_step(), Some(0.1));
    assert_eq!(slider.max_numeric_value(), Some(1.));
    assert_eq!(slider.value(), Some("30 %"));
    press(f.cx, "right");
    let (_, slider) = node(f.cx, "Volume");
    assert_eq!(slider.numeric_value(), Some(0.4));
    assert_eq!(slider.value(), Some("40 %"));
}

/// A range's thumbs are named apart: (thumb labels given) → the two slider nodes' names, start first.
#[gpui::test]
fn a_range_names_its_thumbs_apart(cx: &mut TestAppContext) {
    let rows: [(Configure, [&str; 2]); 2] = [
        (|slider| slider, ["Volume, Minimum", "Volume, Maximum"]),
        (|slider| slider.thumb_labels("From", "To"), ["From", "To"]),
    ];
    for (configure, labels) in rows {
        let f = configured(
            cx,
            SliderState::new().default_value((20., 60.)),
            Axis::Horizontal,
            configure,
        );
        f.cx.simulate_a11y_activation();
        for (label, value) in labels.into_iter().zip([20., 60.]) {
            let (_, thumb) = node(f.cx, label);
            assert_eq!(thumb.role(), Role::Slider, "{label}");
            assert_eq!(thumb.numeric_value(), Some(value), "{label}");
        }
    }
    let thumb_label_rows = [
        (
            SliderValue::Single(1.),
            Thumb::End,
            Some("Volume"),
            None,
            Some("Volume"),
        ),
        (
            SliderValue::Range(1., 2.),
            Thumb::Start,
            None,
            None,
            Some("Minimum"),
        ),
        (
            SliderValue::Range(1., 2.),
            Thumb::End,
            Some("Price"),
            None,
            Some("Price, Maximum"),
        ),
        (
            SliderValue::Range(1., 2.),
            Thumb::End,
            Some("Price"),
            Some(["Low", "High"]),
            Some("High"),
        ),
    ];
    for (value, thumb, label, labels, expected) in thumb_label_rows {
        let label = label.map(SharedString::from);
        let labels = labels.map(|pair| pair.map(SharedString::from));
        assert_eq!(
            thumb_label(value, thumb, label.as_ref(), labels.as_ref()).as_deref(),
            expected,
            "{value} {thumb:?}"
        );
    }
}

/// gpui-kit's `reverse`: (reversed) → where a single value's fill runs on the 200 px track at 25.
#[gpui::test]
fn reverse_fills_from_the_thumb_to_the_maximum(cx: &mut TestAppContext) {
    let rows: [(Configure, f32, f32); 2] = [
        (|slider| slider, 0., 50.),
        (|slider| slider.reverse(true), 50., 200.),
    ];
    for (configure, left, right) in rows {
        let f = configured(
            cx,
            SliderState::new().default_value(25.),
            Axis::Horizontal,
            configure,
        );
        let fill = f.cx.debug_bounds("slider-fill").expect("fill");
        assert_eq!((fill.left(), fill.right()), (px(left), px(right)));
    }
}

/// gpui-kit's `tab_stop(false)`: Tab passes the slider by.
#[gpui::test]
fn a_slider_can_leave_the_tab_order(cx: &mut TestAppContext) {
    let mut f = configured(
        cx,
        SliderState::new().default_value(50.),
        Axis::Horizontal,
        |slider| slider.tab_stop(false),
    );
    f.focus();
    press(f.cx, "right");
    assert_eq!(f.value(), SliderValue::Single(50.));
}

/// `track_focus`: the app focuses the slider through its own handle, and the keys then move it.
#[gpui::test]
fn the_app_can_focus_a_slider_through_its_handle(cx: &mut TestAppContext) {
    struct Owned {
        state: Entity<SliderState>,
        focus: FocusHandle,
    }
    impl Render for Owned {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(200.))
                .child(Slider::new(&self.state).track_focus(&self.focus))
        }
    }
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(|_, cx| Owned {
        state: cx.new(|_| SliderState::new().default_value(50.)),
        focus: cx.focus_handle(),
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.draw(cx).clear(cx);
    });
    press(cx, "right");
    let value = view.read_with(cx, |view, cx| view.state.read(cx).value());
    assert_eq!(value, SliderValue::Single(51.));
}

/// The styling contract (gpui-kit's per-instance colours, generalised): a root style, a part style, a part × state
/// style and a motion override each take effect. (row, configure, selector, expected height).
#[gpui::test]
fn styles_and_motion_refine_the_slider(cx: &mut TestAppContext) {
    let rows: [(&str, Configure, &str, f32); 3] = [
        ("root", |slider| slider.h(px(60.)), "slider-root", 60.),
        (
            "part",
            |slider| {
                slider
                    .part(SliderPart::Track, |s| s.h(px(10.)))
                    .part(SliderPart::Thumb, |s| s.size(px(24.)))
            },
            "slider-track",
            10.,
        ),
        (
            "part x state",
            |slider| {
                slider
                    .part_state(SliderPart::Thumb, State::Disabled, |s| s.size(px(30.)))
                    .disabled(true)
            },
            "slider-thumb-End",
            30.,
        ),
    ];
    for (row, configure, selector, height) in rows {
        let f = configured(
            cx,
            SliderState::new().default_value(50.),
            Axis::Horizontal,
            configure,
        );
        let bounds = f.cx.debug_bounds(selector).expect(selector);
        assert_eq!(bounds.size.height, px(height), "{row}");
    }

    // Motion: a 1 s linear thumb slide is a fifth of the way after 200 ms where the theme's 150 ms is done.
    let mut f = configured(
        cx,
        SliderState::new().default_value(0.),
        Axis::Horizontal,
        |slider| {
            slider.motion(|motion| {
                motion.thumb(parallax_motion::Timing::new(
                    Duration::from_secs(1),
                    parallax_motion::Curves::LINEAR,
                ))
            })
        },
    );
    f.focus();
    press(f.cx, "end");
    f.cx.executor().advance_clock(Duration::from_millis(200));
    f.cx.run_until_parked();
    f.draw();
    let thumb = f.cx.debug_bounds("slider-thumb-End").expect("thumb");
    let centre = thumb.center().x;
    assert!(
        centre > px(20.) && centre < px(80.),
        "a fifth of 200 px: {centre:?}"
    );
}

/// The focus ring follows keyboard focus only (focus-visible): a click focuses the thumb without it, a key shows it.
/// Before, a mouse press drew it.
#[gpui::test]
fn the_focus_ring_is_for_keyboard_focus(cx: &mut TestAppContext) {
    let mut f = fixture(cx, SliderState::new().default_value(50.), Axis::Horizontal);
    f.cx.simulate_click(point(px(100.), px(Y)), Modifiers::default());
    f.draw();
    assert!(
        f.cx.debug_bounds("slider-focus-ring").is_none(),
        "after a click"
    );
    press(f.cx, "right");
    assert!(
        f.cx.debug_bounds("slider-focus-ring").is_some(),
        "after a key"
    );
}

/// A test row's builder settings.
type Configure = fn(Slider) -> Slider;

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.slider` takes effect, and the app's own row beats
/// it. (row, configure, the track's height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Configure, f32); 2] = [
        ("the sheet's row", |slider| slider, 10.),
        (
            "the app's row beats it",
            |slider| slider.part(SliderPart::Track, |s| s.h(px(12.))),
            12.,
        ),
    ];
    for (row, configure, height) in rows {
        let f = configured(
            cx,
            SliderState::new().default_value(50.),
            Axis::Horizontal,
            configure,
        );
        redraw_with_sheet(f.cx, |s| crate::ThemeStyles {
            slider: s.slider.part(SliderPart::Track, |s| s.h(px(10.))),
            ..s
        });
        let bounds = f.cx.debug_bounds("slider-track").expect("the track");
        assert_eq!(bounds.size.height, px(height), "{row}");
    }
}

/// G7: a track cut at its thumbs. (name, range, reverse, thumbs, [(from, to, gap before, gap after, active)])
#[test]
fn a_track_is_cut_at_its_thumbs() {
    /// (from, to, gap before, gap after, active)
    type Row = (f32, f32, bool, bool, bool);
    type Case = (&'static str, bool, bool, [f32; 2], Vec<Row>);
    let rows: [Case; 3] = [
        (
            "single",
            false,
            false,
            [0., 0.4],
            vec![(0., 0.4, false, true, true), (0.4, 1., true, false, false)],
        ),
        (
            "reversed",
            false,
            true,
            [0., 0.4],
            vec![(0., 0.4, false, true, false), (0.4, 1., true, false, true)],
        ),
        (
            "range",
            true,
            false,
            [0.2, 0.6],
            vec![
                (0., 0.2, false, true, false),
                (0.2, 0.6, true, true, true),
                (0.6, 1., true, false, false),
            ],
        ),
    ];
    for (name, range, reverse, at, expected) in rows {
        let got: Vec<_> = track_pieces(range, reverse, at)
            .into_iter()
            .map(|p| (p.from, p.to, p.gap_before, p.gap_after, p.active))
            .collect();
        assert_eq!(got, expected, "{name}");
    }
}

/// G7: stop indicators sit at the end the fill does not start from. (name, range, reverse, ends)
#[test]
fn stops_sit_at_the_unfilled_ends() {
    let rows: [(&str, bool, bool, &[f32]); 3] = [
        ("single", false, false, &[1.]),
        ("reversed", false, true, &[0.]),
        ("range", true, false, &[0., 1.]),
    ];
    for (name, range, reverse, ends) in rows {
        assert_eq!(stop_ends(range, reverse), ends, "{name}");
    }
}
