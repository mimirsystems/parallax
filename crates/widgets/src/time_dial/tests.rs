//! Flutter's dial maths as rows (time_picker_test.dart's taps and drags, its increment and decrement cases), the
//! keys, the dial driven by clicks, a drag, keys and its toggles, its nodes, and the styling contract's rows.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, Modifiers, MouseButton, TestAppContext, VisualTestContext,
    accesskit::{Role as A11yRole, Toggled},
    point, size,
};
use jiff::civil::time;
use parallax_motion::{Curve as _, Curves, Timing};

use super::*;
use crate::test_support::{init_with_theme, redraw_with_sheet};

/// `_handleTapUp` / `_handlePanUpdate` at `offset` from the centre of Flutter's M3 dial (256 wide).
fn pick(offset: (f64, f64), round: bool, selected: Time, mode: DialMode, cycle: HourCycle) -> Time {
    let (theta, radius) = theta_for_pan(offset, 256., round, selected, mode, cycle);
    time_for_theta(theta, round, radius, selected, mode, cycle)
}

/// A narrow dial clamps its painted radii to the minimum; the pan classification uses the same radii, so a tap on
/// the painted inner ring is inner (before, unclamped radii called it outer).
#[test]
fn a_narrow_dial_classifies_its_inner_ring_as_it_paints() {
    let side = 100.;
    let (_, inner, _) = radii(side, 0.);
    let (_, radius) = theta_for_pan(
        (inner, 0.),
        side,
        true,
        time(9, 0, 0, 0),
        DialMode::Hour,
        HourCycle::H23,
    );
    assert_eq!(radius, 0., "a tap on the painted inner ring");
}

/// time_picker_test.dart's dial taps and drags (from 7:00, 50 px off the centre), and the 24-hour rings. (name,
/// offset, tap, selected, mode, cycle, picked)
#[test]
fn taps_and_drags_pick_flutters_values() {
    use DialMode::{Hour, Minute};
    use HourCycle::{H12, H23};
    let seven = time(7, 0, 0, 0);
    let six = time(6, 0, 0, 0);
    let rows = [
        (
            "tap-select an hour: 12",
            (0., -50.),
            true,
            seven,
            Hour,
            H12,
            time(0, 0, 0, 0),
        ),
        (
            "tap-select an hour: 3",
            (50., 0.),
            true,
            seven,
            Hour,
            H12,
            time(3, 0, 0, 0),
        ),
        (
            "tap-select an hour: 6",
            (0., 50.),
            true,
            seven,
            Hour,
            H12,
            six,
        ),
        (
            "tap-select an hour: 9",
            (-50., 0.),
            true,
            seven,
            Hour,
            H12,
            time(9, 0, 0, 0),
        ),
        (
            "a PM hour keeps its period",
            (50., 0.),
            true,
            time(19, 0, 0, 0),
            Hour,
            H12,
            time(15, 0, 0, 0),
        ),
        (
            "tap-select switches from hour to minute",
            (-50., 0.),
            true,
            six,
            Minute,
            H12,
            time(6, 45, 0, 0),
        ),
        (
            "tap-select rounds down to nearest 5 minute increment",
            (-50., -5.),
            true,
            six,
            Minute,
            H12,
            time(6, 45, 0, 0),
        ),
        (
            "tap-select rounds up to nearest 5 minute increment",
            (-50., -15.),
            true,
            six,
            Minute,
            H12,
            time(6, 50, 0, 0),
        ),
        (
            "drag-select switches from hour to minute",
            (50., 0.),
            false,
            time(9, 0, 0, 0),
            Minute,
            H12,
            time(9, 15, 0, 0),
        ),
        (
            "a drag does not round",
            (-50., -5.),
            false,
            six,
            Minute,
            H12,
            time(6, 46, 0, 0),
        ),
        (
            "24 h outer ring: 00",
            (0., -100.),
            true,
            seven,
            Hour,
            H23,
            time(0, 0, 0, 0),
        ),
        (
            "24 h inner ring: 12",
            (0., -50.),
            true,
            seven,
            Hour,
            H23,
            time(12, 0, 0, 0),
        ),
        (
            "24 h inner ring: 15",
            (50., 0.),
            true,
            seven,
            Hour,
            H23,
            time(15, 0, 0, 0),
        ),
        (
            "24 h outer ring: 3",
            (100., 0.),
            true,
            time(19, 0, 0, 0),
            Hour,
            H23,
            time(3, 0, 0, 0),
        ),
    ];
    for (name, offset, tap, selected, mode, cycle, picked) in rows {
        assert_eq!(pick(offset, tap, selected, mode, cycle), picked, "{name}");
    }
}

/// `_getThetaForTime` and `_getRadiusForTime`. (name, time, mode, cycle, theta, radius)
#[test]
fn a_time_has_flutters_angle_and_ring() {
    use DialMode::{Hour, Minute};
    use HourCycle::{H12, H23};
    let rows = [
        ("12 at the top", time(0, 0, 0, 0), Hour, H12, PI / 2., 1.),
        ("3 at the right", time(3, 0, 0, 0), Hour, H12, 0., 1.),
        (
            "6 at the bottom",
            time(6, 0, 0, 0),
            Hour,
            H12,
            3. * PI / 2.,
            1.,
        ),
        ("9 at the left", time(9, 0, 0, 0), Hour, H12, PI, 1.),
        ("15 as 3", time(15, 0, 0, 0), Hour, H12, 0., 1.),
        ("15 on the inner ring", time(15, 0, 0, 0), Hour, H23, 0., 0.),
        (
            "11 on the outer ring",
            time(11, 0, 0, 0),
            Hour,
            H23,
            PI / 2. + TWO_PI / 12.,
            1.,
        ),
        (
            "15 minutes at the right",
            time(9, 15, 0, 0),
            Minute,
            H23,
            0.,
            1.,
        ),
        (
            "30 minutes at the bottom",
            time(21, 30, 0, 0),
            Minute,
            H23,
            3. * PI / 2.,
            1.,
        ),
    ];
    for (name, at, mode, cycle, theta, radius) in rows {
        assert!(
            (theta_for_time(at, mode) - theta).abs() < 1e-9,
            "{name}: theta"
        );
        assert_eq!(radius_for_time(at, mode, cycle), radius, "{name}: radius");
    }
}

/// time_picker_test.dart's 'can increment and decrement hours' and '… minutes': the toggles' steps keep the period
/// and the hour; `_togglePeriod`. (name, time, mode, cycle, by, next)
#[test]
fn steps_wrap_as_flutters_toggles_do() {
    use DialMode::{Hour, Minute};
    use HourCycle::{H12, H23};
    let rows = [
        (
            "11 up: 12",
            time(11, 0, 0, 0),
            Hour,
            H12,
            1,
            time(0, 0, 0, 0),
        ),
        (
            "12 up: 1, still AM",
            time(0, 0, 0, 0),
            Hour,
            H12,
            1,
            time(1, 0, 0, 0),
        ),
        (
            "1 down: 12",
            time(1, 0, 0, 0),
            Hour,
            H12,
            -1,
            time(0, 0, 0, 0),
        ),
        (
            "11 PM up: 12 PM",
            time(23, 0, 0, 0),
            Hour,
            H12,
            1,
            time(12, 0, 0, 0),
        ),
        (
            "23 up: 00",
            time(23, 0, 0, 0),
            Hour,
            H23,
            1,
            time(0, 0, 0, 0),
        ),
        (
            "00 up: 01",
            time(0, 0, 0, 0),
            Hour,
            H23,
            1,
            time(1, 0, 0, 0),
        ),
        (
            "01 down: 00",
            time(1, 0, 0, 0),
            Hour,
            H23,
            -1,
            time(0, 0, 0, 0),
        ),
        (
            "00 down: 23",
            time(0, 0, 0, 0),
            Hour,
            H23,
            -1,
            time(23, 0, 0, 0),
        ),
        (
            "58 up: 59",
            time(11, 58, 0, 0),
            Minute,
            H12,
            1,
            time(11, 59, 0, 0),
        ),
        (
            "59 up: 00, same hour",
            time(11, 59, 0, 0),
            Minute,
            H12,
            1,
            time(11, 0, 0, 0),
        ),
        (
            "00 down: 59",
            time(11, 0, 0, 0),
            Minute,
            H12,
            -1,
            time(11, 59, 0, 0),
        ),
    ];
    for (name, at, mode, cycle, by, next) in rows {
        assert_eq!(step(at, mode, cycle, by), next, "{name}");
    }
    let periods = [
        ("AM to PM", time(9, 30, 0, 0), time(21, 30, 0, 0)),
        ("PM to AM", time(12, 5, 0, 0), time(0, 5, 0, 0)),
    ];
    for (name, at, next) in periods {
        assert_eq!(toggle_period(at), next, "{name}");
    }
}

/// (name, key, mode, cycle, direction, next) from 09:30.
#[test]
fn keys_step_page_and_move_on() {
    use DialMode::{Hour, Minute};
    use HourCycle::{H12, H23};
    use LayoutDirection::{Ltr, Rtl};
    let at = time(9, 30, 0, 0);
    let to = |hour, minute, mode| Some((time(hour, minute, 0, 0), mode));
    let rows = [
        ("up: an hour", "up", Hour, H12, Ltr, to(10, 30, Hour)),
        (
            "up is up right to left",
            "up",
            Hour,
            H12,
            Rtl,
            to(10, 30, Hour),
        ),
        (
            "right: on an hour",
            "right",
            Hour,
            H12,
            Ltr,
            to(10, 30, Hour),
        ),
        (
            "right to left, right goes back",
            "right",
            Hour,
            H12,
            Rtl,
            to(8, 30, Hour),
        ),
        (
            "left: back a minute",
            "left",
            Minute,
            H12,
            Ltr,
            to(9, 29, Minute),
        ),
        (
            "right to left, left goes on",
            "left",
            Minute,
            H12,
            Rtl,
            to(9, 31, Minute),
        ),
        (
            "page up: two hours",
            "pageup",
            Hour,
            H12,
            Ltr,
            to(11, 30, Hour),
        ),
        (
            "page down: fifteen minutes",
            "pagedown",
            Minute,
            H12,
            Ltr,
            to(9, 15, Minute),
        ),
        (
            "home: 1 o'clock on a 12-hour dial",
            "home",
            Hour,
            H12,
            Ltr,
            to(1, 30, Hour),
        ),
        (
            "end: 12 o'clock, the period kept",
            "end",
            Hour,
            H12,
            Ltr,
            to(0, 30, Hour),
        ),
        (
            "home: 00 on a 24-hour dial",
            "home",
            Hour,
            H23,
            Ltr,
            to(0, 30, Hour),
        ),
        (
            "end: 23 on a 24-hour dial",
            "end",
            Hour,
            H23,
            Ltr,
            to(23, 30, Hour),
        ),
        ("home: minute 0", "home", Minute, H23, Ltr, to(9, 0, Minute)),
        ("end: minute 59", "end", Minute, H23, Rtl, to(9, 59, Minute)),
        (
            "enter: on to the minutes",
            "enter",
            Hour,
            H12,
            Ltr,
            Some((at, Minute)),
        ),
        (
            "space: on to the minutes",
            "space",
            Hour,
            H23,
            Ltr,
            Some((at, Minute)),
        ),
        (
            "enter in the minutes goes on to the app",
            "enter",
            Minute,
            H12,
            Ltr,
            None,
        ),
        ("space in the minutes too", "space", Minute, H23, Ltr, None),
        ("another key", "tab", Hour, H12, Ltr, None),
    ];
    for (name, key, mode, cycle, direction, next) in rows {
        assert_eq!(key_move(key, at, mode, cycle, direction), next, "{name}");
    }
    let pm = time(21, 30, 0, 0);
    let period = [
        ("home keeps PM", "home", to(13, 30, Hour)),
        ("end keeps PM: noon", "end", to(12, 30, Hour)),
    ];
    for (name, key, next) in period {
        assert_eq!(key_move(key, pm, Hour, H12, Ltr), next, "{name}");
    }
}

/// `_animateTo`'s start (the short way round). (name, target, value, start)
#[test]
fn the_hand_turns_the_short_way() {
    let rows = [
        ("across 0: from just under a turn", 0.1, TWO_PI - 0.1, -0.1),
        ("across 0 the other way", TWO_PI - 0.1, 0.1, TWO_PI + 0.1),
        ("no wrap needed", 1., 2., 2.),
    ];
    for (name, target, value, start) in rows {
        let got = animation_start(target, value, value - TWO_PI, value + TWO_PI);
        assert!((got - start).abs() < 1e-9, "{name}: {got}");
    }
    let radius = [
        ("to the inner ring: jumps", 0., 1., 0.),
        ("to the outer: jumps", 1., 0., 1.),
    ];
    for (name, target, value, start) in radius {
        assert_eq!(animation_start(target, value, 0., 1.), start, "{name}");
    }
}

/// The hand turns on the theme's `dial`: by default Flutter's `_kDialAnimateDuration` on `standardEasing`.
/// (name, theme, duration, curve at half way)
#[test]
fn the_hand_turns_on_the_themes_dial() {
    let slow = Timing::new(Duration::from_secs(2), Curves::LINEAR);
    let rows = [
        (
            "the neutral theme: Flutter's",
            crate::MotionTokens::neutral(),
            Duration::from_millis(200),
            Curves::FAST_OUT_SLOW_IN.transform(0.5),
        ),
        (
            "a theme's own dial",
            {
                let mut motion = crate::MotionTokens::neutral();
                motion.dial = slow.clone().into();
                motion
            },
            Duration::from_secs(2),
            0.5,
        ),
    ];
    for (name, theme, duration, half) in rows {
        let turn = match TimeDialMotion::from_theme(&theme).hand {
            Transition::Timing(timing) => Some((timing.duration, timing.curve.transform(0.5))),
            Transition::Spring(_) => None,
        };
        assert_eq!(turn, Some((duration, half)), "{name}");
    }
}

/// `_DialPainter`'s radii (name, side, radius, radii) and its dot between labels (name, minute, dot).
#[test]
fn the_face_paints_as_flutters() {
    let rows = [
        ("outer handle", 256., 1., (100., 72., 100.)),
        ("inner handle", 256., 0., (100., 72., 72.)),
        (
            "a small dial keeps the minimum radius",
            100.,
            1.,
            (50., 22., 50.),
        ),
    ];
    for (name, side, radius, expected) in rows {
        assert_eq!(radii(side, radius), expected, "{name}");
    }
    let minute = |m: f64| PI / 2. - m / 60. * TWO_PI;
    let dots = [
        ("on a label", 30., false),
        ("two minutes past", 32., true),
        ("four past", 34., true),
    ];
    for (name, at, dot) in dots {
        assert_eq!(shows_dot(minute(at), 12), dot, "{name}");
    }
}

/// `_amHours`, `_twentyFourHours`, the minute markers. (name, mode, cycle, index, label)
#[test]
fn the_rings_hold_flutters_labels() {
    use DialMode::{Hour, Minute};
    use HourCycle::{H12, H23};
    let rows = [
        ("12-hour ring starts at 12", Hour, H12, 0, (12, false, "12")),
        ("12-hour ring ends at 11", Hour, H12, 11, (11, false, "11")),
        ("24-hour ring starts at 00", Hour, H23, 0, (0, false, "00")),
        ("1 is one digit", Hour, H23, 1, (1, false, "1")),
        ("13 on the inner ring", Hour, H23, 13, (13, true, "13")),
        ("minutes start at 00", Minute, H12, 0, (0, false, "00")),
        ("then 05", Minute, H12, 1, (5, false, "05")),
    ];
    for (name, mode, cycle, ix, label) in rows {
        assert_eq!(dial_row(mode, cycle).ring[ix], label, "{name}");
    }
}

/// The mode table: each (mode, cycle)'s range, value, padding and ring size. (name, mode,
/// cycle, range, value at 21:05, toggle text at 21:05, labels)
#[test]
fn the_mode_table_reads_as_flutters_dial() {
    use DialMode::{Hour, Minute};
    use HourCycle::{H12, H23};
    let at = time(21, 5, 0, 0);
    let rows = [
        ("12-hour hours", Hour, H12, (1, 12), 9, "9", 12),
        ("24-hour hours", Hour, H23, (0, 23), 21, "21", 24),
        (
            "minutes on a 12-hour clock",
            Minute,
            H12,
            (0, 59),
            5,
            "05",
            12,
        ),
        (
            "minutes on a 24-hour clock",
            Minute,
            H23,
            (0, 59),
            5,
            "05",
            12,
        ),
    ];
    for (name, mode, cycle, range, value, text, count) in rows {
        let row = dial_row(mode, cycle);
        assert_eq!(
            (
                row.range,
                dial_value(at, mode, cycle),
                format_value(at, mode, cycle).as_str(),
                row.ring.len()
            ),
            (range, value, text, count),
            "{name}"
        );
    }
    assert_eq!(
        format_value(time(9, 5, 0, 0), Hour, H23),
        "09",
        "a 24-hour hour pads to two"
    );
}

struct Host {
    state: Entity<TimeDialState>,
    /// The app's own face width, if any.
    face: Option<Pixels>,
}

impl gpui::Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let face = self.face;
        div().w(px(400.)).child(
            TimeDial::new("time", &self.state)
                .accessibility_id("m3-time")
                .when_some(face, |dial, width| {
                    dial.part(TimeDialPart::Face, move |s| s.size(width))
                }),
        )
    }
}

type Seen = Rc<RefCell<Vec<TimeDialEvent>>>;

/// A 12-hour dial at 09:30, reporting its events; `face` is the app's own face width.
fn harness(
    cx: &mut TestAppContext,
    face: Option<Pixels>,
) -> (&mut VisualTestContext, Entity<TimeDialState>, Seen) {
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let seen = Seen::default();
    let slot: Rc<RefCell<Option<Entity<TimeDialState>>>> = Rc::default();
    let (_, cx) = cx.add_window_view({
        let (seen, slot) = (seen.clone(), slot.clone());
        move |_, cx| {
            let state =
                cx.new(|cx| TimeDialState::new(time(9, 30, 0, 0), cx).hour_cycle(HourCycle::H12));
            cx.subscribe(&state, move |_, _, event: &TimeDialEvent, _| {
                seen.borrow_mut().push(*event);
            })
            .detach();
            slot.replace(Some(state.clone()));
            Host { state, face }
        }
    });
    cx.simulate_resize(size(px(400.), px(600.)));
    cx.simulate_a11y_activation();
    draw(cx);
    draw(cx);
    let state = slot.borrow().clone().expect("the state");
    (cx, state, seen)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
}

/// A tap picks the hour and moves on to the minutes; a tap rounds the minute, a drag does not; keys step; the toggles
/// switch modes and AM/PM flips the period.
#[gpui::test]
fn taps_drags_keys_and_toggles_pick_the_time(cx: &mut TestAppContext) {
    let (cx, state, seen) = harness(cx, None);
    let face = cx.debug_bounds("time-dial-face").expect("the face");
    assert_eq!(face.size.width, px(DIAL_SIZE), "M3's 256 dial");
    let c = face.center();
    let read = |cx: &mut VisualTestContext| state.read_with(cx, |s, _| (s.time(), s.mode()));

    click(cx, point(c.x + px(50.), c.y));
    assert_eq!(
        read(cx),
        (time(3, 30, 0, 0), DialMode::Minute),
        "tap 3, then minutes"
    );
    click(cx, point(c.x - px(50.), c.y - px(5.)));
    assert_eq!(
        read(cx),
        (time(3, 45, 0, 0), DialMode::Minute),
        "tap 46: rounds to 45"
    );

    let from = point(c.x + px(50.), c.y);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    let to = point(c.x - px(50.), c.y - px(5.));
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(
        read(cx),
        (time(3, 46, 0, 0), DialMode::Minute),
        "a drag to 46 stays"
    );

    crate::button::tests::press(cx, "up");
    assert_eq!(read(cx), (time(3, 47, 0, 0), DialMode::Minute), "up");

    let hour = cx
        .debug_bounds("time-dial-hour")
        .expect("hour toggle")
        .center();
    click(cx, hour);
    assert_eq!(read(cx), (time(3, 47, 0, 0), DialMode::Hour), "hour toggle");
    let pm = cx.debug_bounds("time-dial-pm").expect("pm").center();
    click(cx, pm);
    assert_eq!(read(cx), (time(15, 47, 0, 0), DialMode::Hour), "PM");

    let changes: Vec<_> = seen
        .borrow()
        .iter()
        .filter_map(|event| match event {
            TimeDialEvent::Changed(at) => Some((at.hour(), at.minute())),
            TimeDialEvent::ModeChanged(_) => None,
        })
        .collect();
    assert_eq!(
        changes,
        [(3, 30), (3, 45), (3, 46), (3, 47), (15, 47)],
        "a change each pick"
    );
}

/// A finger drag on the face moves the hand (the face claims the touch, so the page does not scroll from it).
#[gpui::test]
fn a_touch_drag_moves_the_hand(cx: &mut TestAppContext) {
    let (cx, state, _) = harness(cx, None);
    let c = cx
        .debug_bounds("time-dial-face")
        .expect("the face")
        .center();
    let from = point(c.x + px(50.), c.y);
    let to = point(c.x - px(50.), c.y);
    crate::button::tests::touch(cx, TouchPhase::Started, from);
    crate::button::tests::touch(cx, TouchPhase::Moved, to);
    crate::button::tests::touch(cx, TouchPhase::Ended, to);
    draw(cx);
    assert_eq!(
        state.read_with(cx, |s, _| (s.time(), s.mode())),
        (time(9, 30, 0, 0), DialMode::Minute),
        "the touch drag picked 9 and moved on to minutes"
    );
}

/// A press shows `Pressed` until the pointer lifts; lifted off the face (or outside the window) without a drag it is no
/// tap. (name, lift offset from the centre, the time and mode after)
#[gpui::test]
fn a_press_lifted_off_the_face_lets_go(cx: &mut TestAppContext) {
    let rows = [
        (
            "lifted on the face: a tap on 3",
            (px(51.), px(0.)),
            (time(3, 30, 0, 0), DialMode::Minute),
        ),
        (
            "lifted beside the face: no tap",
            (px(200.), px(0.)),
            (time(9, 30, 0, 0), DialMode::Hour),
        ),
        (
            "lifted outside the window: no tap",
            (px(900.), px(900.)),
            (time(9, 30, 0, 0), DialMode::Hour),
        ),
    ];
    for (name, (dx, dy), after) in rows {
        let (cx, state, _) = harness(cx, None);
        let c = cx
            .debug_bounds("time-dial-face")
            .expect("the face")
            .center();
        cx.simulate_mouse_down(
            point(c.x + px(50.), c.y),
            MouseButton::Left,
            Modifiers::default(),
        );
        let pressed = state.read_with(cx, |s, _| s.gesture);
        assert!(
            matches!(pressed, Gesture::Pressed { .. }),
            "{name}: pressed"
        );
        cx.simulate_mouse_up(
            point(c.x + dx, c.y + dy),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        let got = state.read_with(cx, |s, _| (s.time(), s.mode(), s.gesture));
        assert_eq!(got, (after.0, after.1, Gesture::Idle), "{name}");
    }
}

/// The picker's group named by the time; the toggles are buttons named by their mode, pressed in it and valued by
/// what they show; AM and PM are toggle buttons; the face is a slider in the current mode.
#[gpui::test]
fn its_nodes_follow_flutters_semantics(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, None);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let find = |role, label: &str| {
        update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == role && node.label() == Some(label))
            .cloned()
    };
    assert!(find(A11yRole::Group, "9:30 AM").is_some(), "the time");
    let rows = [
        (
            "hour toggle",
            A11yRole::Button,
            "Select hours",
            Some("9"),
            Some(Toggled::True),
        ),
        (
            "minute toggle",
            A11yRole::Button,
            "Select minutes",
            Some("30"),
            Some(Toggled::False),
        ),
        ("AM", A11yRole::Button, "AM", None, Some(Toggled::True)),
        ("PM", A11yRole::Button, "PM", None, Some(Toggled::False)),
        (
            "the face",
            A11yRole::Slider,
            "Select hours",
            Some("9"),
            None,
        ),
    ];
    for (name, role, label, value, toggled) in rows {
        let node = find(role, label).map(|node| (node.value().map(String::from), node.toggled()));
        assert_eq!(node, Some((value.map(String::from), toggled)), "{name}");
    }
    let face = find(A11yRole::Slider, "Select hours").expect("the face");
    assert_eq!(face.numeric_value(), Some(9.), "the dial's hour");
    assert_eq!(face.max_numeric_value(), Some(12.), "a 12-hour dial");
}

/// The styling contract: (b) a part, (e) a theme sheet row with the app's row beating it. (name, app row, face width)
#[gpui::test]
fn part_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", None, px(200.)),
        ("the app's row beats it", Some(px(220.)), px(220.)),
    ];
    for (name, own, width) in rows {
        let (cx, _, _) = harness(cx, own);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            time_dial: s.time_dial.part(TimeDialPart::Face, |s| s.size(px(200.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("time-dial-face").map(|b| b.size.width),
            Some(width),
            "{name}"
        );
    }
}
