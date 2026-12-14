//! gpui-kit's spinner and progress circle tests (named after the source test), Flutter's indicator maths and
//! androidx's loading indicator timing as rows, and the styling contract's rows.

use std::{f32::consts::TAU, rc::Rc, time::Duration};

use gpui::{
    AnyElement, Context, Render, TestAppContext, VisualTestContext, accesskit::Role as A11yRole,
    px, size,
};

use super::*;
use crate::{
    test_support::{endless_frame, init_with_theme, redraw_with_sheet},
    theme_feedback::SpinnerLook,
};

type Build = Rc<dyn Fn() -> AnyElement>;

struct Host(Build);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.0)())
    }
}

fn harness(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(init_with_theme);
    let build: Build = Rc::new(build);
    let (_, cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(size(px(200.), px(200.)));
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

/// Frames the window still asks for after a draw.
fn frames_asked(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.simulate_next_frame(cx))
}

/// Flutter's circular tweens at chosen phases: (name, t, start, sweep). One path is 1/2222 of the cycle; the head
/// runs over its first half, the tail over its second (`_strokeHeadTween`, `_strokeTailTween`).
#[test]
fn circular_arc_follows_flutters_tweens() {
    let path = 1. / 2222.;
    let rotation = |t: f32| (t * 1333.).fract();
    let rows = [
        ("start: no sweep", 0., -TAU / 4., 0.001),
        (
            "half a path: head at its end, tail at its start",
            path * 0.5,
            -TAU / 4. + rotation(path * 0.5) * TAU + 0.5 * 0.25 * TAU,
            0.75 * TAU,
        ),
    ];
    for (name, t, start, sweep) in rows {
        let (s, w) = circular_arc(t);
        assert!((s - start).abs() < 1e-3, "{name}: start {s} vs {start}");
        assert!((w - sweep).abs() < 1e-3, "{name}: sweep {w} vs {sweep}");
    }
}

/// Cupertino's painter: (name, position, progress, alphas clockwise from the top).
#[test]
fn spokes_follow_cupertinos_painter() {
    let rows: [(&str, f32, f32, [Option<u8>; 8]); 3] = [
        (
            "the bright spoke ends the trail",
            0.,
            1.,
            [47, 47, 47, 47, 72, 97, 122, 147].map(Some),
        ),
        (
            "an eighth of a turn later the trail moves one spoke on",
            0.125,
            1.,
            [147, 47, 47, 47, 47, 72, 97, 122].map(Some),
        ),
        (
            "partiallyRevealed: half the spokes at one alpha",
            0.,
            0.5,
            [
                Some(147),
                Some(147),
                Some(147),
                Some(147),
                None,
                None,
                None,
                None,
            ],
        ),
    ];
    for (name, position, progress, alphas) in rows {
        assert_eq!(spoke_alphas(position, progress), alphas, "{name}");
    }
}

/// Flutter's determinate sweep: the shortest arc for nothing or a tiny value, and a full circle at one.
#[test]
fn a_determinate_sweep_is_bounded() {
    let rows = [
        ("none", 0., EPSILON),
        ("a tiny value", 0.00001, EPSILON),
        ("half", 0.5, 0.5 * TAU),
        ("all", 1., TAU),
    ];
    for (name, value, expected) in rows {
        let got = determinate_sweep(value);
        assert!((got - expected).abs() < 1e-6, "{name}: {got} != {expected}");
    }
}

/// gpui-base `clamps_and_projects_numeric_accessibility`, `indeterminate_progress_omits_numeric_value` and
/// `progress_projects_its_accessible_name`, for both looks: (name, look, value, numeric value, busy).
#[gpui::test]
fn a_spinner_is_a_progress_indicator(cx: &mut TestAppContext) {
    let rows = [
        ("endless circular", SpinnerLook::Circular, None, None, true),
        ("endless spokes", SpinnerLook::Spokes, None, None, true),
        ("endless morph", SpinnerLook::Morph, None, None, true),
        (
            "a morph value",
            SpinnerLook::Morph,
            Some(0.25),
            Some(25.),
            false,
        ),
        (
            "a value",
            SpinnerLook::Circular,
            Some(0.4),
            Some(40.),
            false,
        ),
        ("clamped", SpinnerLook::Spokes, Some(1.2), Some(100.), false),
    ];
    for (name, look, value, numeric, busy) in rows {
        let cx = harness(cx, move || {
            Spinner::new("spin")
                .look(look)
                .value(value)
                .accessibility_label("Loading")
                .into_any_element()
        });
        let update = cx.a11y_tree_updates().pop().expect("a tree update");
        let (_, node) = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ProgressIndicator)
            .expect("a progress indicator");
        assert_eq!(node.label(), Some("Loading"), "{name}");
        assert_eq!(node.numeric_value(), numeric, "{name}");
        assert_eq!(node.min_numeric_value(), Some(0.), "{name}");
        assert_eq!(node.max_numeric_value(), Some(100.), "{name}");
        assert_eq!(node.is_busy(), busy, "{name}");
    }
}

/// gpui-kit `reduced_motion_spinner_is_static_and_requests_no_frame`, for both looks; and an endless spinner paints
/// at each present without asking for a frame, so its view is not rendered again (patch 0132).
#[gpui::test]
fn reduced_motion_spinner_is_static_and_requests_no_frame(cx: &mut TestAppContext) {
    for (look, contained) in [
        (SpinnerLook::Circular, false),
        (SpinnerLook::Spokes, false),
        (SpinnerLook::Morph, false),
        (SpinnerLook::Morph, true),
    ] {
        for (reduce, paints) in [(false, true), (true, false)] {
            let cx = harness(cx, move || {
                Spinner::new("spin")
                    .look(look)
                    .contained(contained)
                    .into_any_element()
            });
            cx.update(|_, cx| cx.set_reduce_motion(reduce));
            endless_frame(cx);
            let (asked, painted) = endless_frame(cx);
            assert_eq!(
                (asked, painted > 0),
                (0, paints),
                "{look:?}, reduced {reduce}"
            );
        }
    }
}

/// The styling contract: (a) a root style sizes the spinner, (b) a part style sizes its indicator, (c) a busy
/// part style applies only while it spins endlessly, (d) a value transition override keeps it moving longer.
#[gpui::test]
fn root_part_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    // (name, value, indicator width)
    let rows = [
        ("endless: busy style", None, px(12.)),
        ("a value: base style", Some(0.5), px(20.)),
    ];
    for (name, value, indicator) in rows {
        let cx = harness(cx, move || {
            div()
                .flex()
                .child(
                    div().debug_selector(|| "styled".into()).child(
                        Spinner::new("styled")
                            .size(px(48.))
                            .value(value)
                            .part(SpinnerPart::Indicator, |s| s.size(px(20.)))
                            .part_state(SpinnerPart::Indicator, crate::State::Busy, |s| {
                                s.size(px(12.))
                            }),
                    ),
                )
                .into_any_element()
        });
        let root = cx.debug_bounds("styled").expect("the spinner");
        assert_eq!(root.size.width, px(48.), "{name}: root style");
        let part = cx.debug_bounds("spinner-indicator").expect("its indicator");
        assert_eq!(part.size.width, indicator, "{name}: part style");
    }

    // (long value transition, still moving 300 ms after the value changed)
    for (long, moving) in [(false, false), (true, true)] {
        let value = Rc::new(std::cell::Cell::new(0.));
        let cx = harness(cx, {
            let value = value.clone();
            move || {
                Spinner::new("moving")
                    .value(Some(value.get()))
                    .motion(move |m| match long {
                        true => m.value(parallax_motion::Timing::new(
                            Duration::from_secs(10),
                            parallax_motion::Curves::LINEAR,
                        )),
                        false => m,
                    })
                    .into_any_element()
            }
        });
        value.set(1.);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(Duration::from_millis(300));
        frames_asked(cx);
        assert_eq!(frames_asked(cx) > 0, moving, "long value transition {long}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.spinner` takes effect, and the app's own row
/// beats it. (name, the app's row, indicator width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, px(20.)),
        ("the app's row beats it", true, px(30.)),
    ];
    for (name, own, indicator) in rows {
        let cx = harness(cx, move || {
            Spinner::new("styled")
                .size(px(48.))
                .value(Some(0.5))
                .when(own, |s| s.part(SpinnerPart::Indicator, |s| s.size(px(30.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            spinner: s.spinner.part(SpinnerPart::Indicator, |s| s.size(px(20.))),
            ..s
        });
        let part = cx.debug_bounds("spinner-indicator").expect("its indicator");
        assert_eq!(part.size.width, indicator, "{name}");
    }
}

/// LoadingIndicator's indeterminate timing: (name, ms into the loop, morph, progress, rotation in degrees). A morph
/// starts every 650 ms with its spring at 0 and a quarter turn more; the global turn takes 4666 ms.
#[test]
fn indeterminate_frames_follow_loading_indicator() {
    let global = |ms: f32| ms / 4666. * 360.;
    let rows = [
        ("the first shape, a quarter turn in", 0, 0, 0., 90.),
        (
            "the spring has ended: the next shape",
            400,
            0,
            1.,
            90. + 90. + global(400.),
        ),
        ("the second morph starts", 650, 1, 0., 180. + global(650.)),
        ("the last morph", 6 * 650, 6, 0., 7. * 90. + global(3900.)),
        (
            "the sequence starts over, three quarters on",
            7 * 650,
            0,
            0.,
            8. * 90. + global(4550.),
        ),
    ];
    for (name, ms, morph, progress, rotation) in rows {
        let frame = indeterminate_frame(Duration::from_millis(ms), 7);
        assert_eq!(frame.morph, morph, "{name}: morph");
        assert!(
            (frame.progress - progress).abs() < 1e-4,
            "{name}: progress {}",
            frame.progress
        );
        assert!(
            ((frame.rotation - rotation) % 360.).abs() < 1e-2,
            "{name}: rotation {} vs {rotation}",
            frame.rotation
        );
    }
    // The spring (0.6 damping, 200 stiffness) overshoots, and Compose ends it once within its 0.1 visibility threshold
    // of 1: about 298 ms in.
    let spring = |ms| indeterminate_frame(Duration::from_millis(ms), 7).progress;
    assert!((0.1..1.).contains(&spring(50)), "rising: {}", spring(50));
    assert!(spring(250) > 1., "overshooting: {}", spring(250));
    assert!(
        (spring(297) - 1.).abs() < 0.1,
        "within the threshold: {}",
        spring(297)
    );
    assert_eq!(spring(299), 1., "ended");
    // The loop's end is its start.
    assert_eq!(
        indeterminate_frame(INDETERMINATE_PERIOD, 7),
        indeterminate_frame(Duration::ZERO, 7),
        "the period"
    );
}

/// LoadingIndicator's determinate frames: (name, progress, morph progress, rotation). Its one morph follows the value
/// and the shape turns counterclockwise half a turn.
#[test]
fn determinate_frames_follow_loading_indicator() {
    let rows = [
        ("none", 0., 0., 0.),
        ("a quarter", 0.25, 0.25, -45.),
        ("done: the last shape, not the first", 1., 1., -180.),
    ];
    for (name, value, progress, rotation) in rows {
        let frame = determinate_frame(value, 1);
        assert_eq!(
            frame,
            MorphFrame {
                morph: 0,
                progress,
                rotation
            },
            "{name}"
        );
    }
}

/// `processPath`: every frame's shape, placed in a 48 px box, is centred and stays inside it as it turns, at the
/// indicator's 38/48 at most.
#[test]
fn placed_shapes_fit_their_box() {
    let side = 48.;
    let centre = gpui::point(24., 24.);
    let sequences = [
        ("indeterminate", MorphSequence::indeterminate()),
        ("determinate", MorphSequence::determinate()),
    ];
    for (name, sequence) in &sequences {
        assert!(
            (0.5..=38. / 48.).contains(&sequence.scale_factor),
            "{name}: scale {}",
            sequence.scale_factor
        );
        for (index, morph) in sequence.morphs.iter().enumerate() {
            for (progress, rotation) in [(0., 0.), (0.5, 45.), (1., 300.)] {
                let placed = place(
                    &morph.as_cubics(progress),
                    side,
                    sequence.scale_factor,
                    rotation,
                    centre,
                );
                let reach = placed
                    .iter()
                    .flat_map(|c| [c.anchor0(), c.anchor1()])
                    .map(|p| ((p.x - 24.).powi(2) + (p.y - 24.).powi(2)).sqrt())
                    .fold(0f32, f32::max);
                assert!(
                    (10. ..=24.).contains(&reach),
                    "{name} morph {index} at {progress}: reaches {reach}"
                );
            }
        }
    }
}

/// The contained variant draws the round container filling the spinner, behind the indicator; the plain one none.
#[gpui::test]
fn a_contained_spinner_draws_its_container(cx: &mut TestAppContext) {
    for contained in [false, true] {
        let cx = harness(cx, move || {
            Spinner::new("contained")
                .look(SpinnerLook::Morph)
                .contained(contained)
                .size(px(48.))
                .into_any_element()
        });
        let container = cx.debug_bounds("spinner-container");
        assert_eq!(
            container.map(|b| b.size.width),
            contained.then_some(px(48.)),
            "contained {contained}"
        );
    }
}
