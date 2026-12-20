//! gpui-base's progress tests (named after the source test), Flutter's indeterminate lines, React Aria's range and
//! value text, and the styling contract's rows.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AnyElement, Context, Render, TestAppContext, VisualTestContext, accesskit::Role as A11yRole,
    px, size,
};

use super::*;
use crate::test_support::{endless_frame, init_with_theme, redraw_with_sheet};

type Build = Rc<dyn Fn() -> AnyElement>;

struct Host(Build);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child((self.0)())
    }
}

fn harness(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(init_with_theme);
    let build: Build = Rc::new(build);
    let (_, cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(size(px(400.), px(200.)));
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn frames_asked(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.simulate_next_frame(cx))
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(selector).expect(selector)
}

/// Flutter's four curves at the ends of their intervals: (name, t, expected ends: line 1 tail, line 1 head, line 2
/// tail, line 2 head; NaN for an end mid-curve at `t`).
#[test]
fn indeterminate_lines_follow_flutter() {
    let rows = [
        ("a run starts empty", 0., [0., 0., 0., 0.]),
        (
            "line 1's head is at the end at 750 ms, line 2 not started",
            750. / 1800.,
            [f32::NAN, 1., 0., 0.],
        ),
        (
            "line 1 has left by 1083 ms",
            1083. / 1800.,
            [1., 1., f32::NAN, f32::NAN],
        ),
        (
            "line 2's head is at the end at 1567 ms",
            1567. / 1800.,
            [1., 1., f32::NAN, 1.],
        ),
        ("both lines have left by the end", 1., [1., 1., 1., 1.]),
    ];
    for (name, t, expected) in rows {
        let [(tail1, head1), (tail2, head2)] = indeterminate_lines(t);
        let ends = [tail1, head1, tail2, head2]
            .into_iter()
            .zip(expected)
            .enumerate();
        for (end, (found, expected)) in ends.filter(|(_, (_, expected))| !expected.is_nan()) {
            assert!(
                (found - expected).abs() < 1e-5,
                "{name}: end {end} is {found}, expected {expected}"
            );
        }
    }
}

/// React Aria's range: a value's place in `min..=max`, clamped; an empty range shows nothing done.
#[test]
fn fraction_of_the_range() {
    // (name, value, min, max, fraction)
    let rows = [
        ("middle", 50., 0., 100., 0.5),
        ("custom range", 3., 0., 10., 0.3),
        ("below", -5., 0., 100., 0.),
        ("above", 120., 0., 100., 1.),
        ("empty range", 5., 10., 10., 0.),
    ];
    for (name, value, min, max, expected) in rows {
        assert_eq!(fraction(value, min, max), expected, "{name}");
    }
}

/// gpui-base `clamps_and_projects_numeric_accessibility`, `indeterminate_progress_omits_numeric_value`,
/// `progress_projects_its_accessible_name`, plus React Aria's `aria-valuetext` and the range:
/// (name, value, range, value text, numeric value, max, busy, value string).
#[gpui::test]
fn a_bar_is_a_progress_indicator(cx: &mut TestAppContext) {
    let rows = [
        (
            "clamps_and_projects_numeric_accessibility",
            Some(120.),
            (0., 100.),
            None,
            Some(100.),
            100.,
            false,
            None,
        ),
        (
            "indeterminate_progress_omits_numeric_value",
            None,
            (0., 100.),
            None,
            None,
            100.,
            true,
            None,
        ),
        (
            "a range and value text",
            Some(3.),
            (0., 10.),
            Some("3 of 10 files"),
            Some(3.),
            10.,
            false,
            Some("3 of 10 files"),
        ),
    ];
    for (name, value, (min, max), text, numeric, expected_max, busy, value_string) in rows {
        let cx = harness(cx, move || {
            ProgressBar::new("bar")
                .value(value)
                .range(min, max)
                .accessibility_label("Downloading release")
                .when_some(text, |bar, text| bar.value_text(text))
                .into_any_element()
        });
        let update = cx.a11y_tree_updates().pop().expect("a tree update");
        let (_, node) = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ProgressIndicator)
            .expect("a progress indicator");
        assert_eq!(
            node.label(),
            Some("Downloading release"),
            "{name}: progress_projects_its_accessible_name"
        );
        assert_eq!(node.numeric_value(), numeric, "{name}");
        assert_eq!(node.min_numeric_value(), Some(0.), "{name}");
        assert_eq!(node.max_numeric_value(), Some(expected_max), "{name}");
        assert_eq!(node.is_busy(), busy, "{name}");
        assert_eq!(node.value(), value_string, "{name}");
    }
}

/// A non-finite bound must not panic the accessibility value (`f32::clamp` does); the value is sanitised.
#[gpui::test]
fn a_non_finite_bound_does_not_panic(cx: &mut TestAppContext) {
    let cx = harness(cx, || {
        ProgressBar::new("bar")
            .value(Some(50.))
            .range(f32::NAN, 100.)
            .into_any_element()
    });
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let (_, node) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::ProgressIndicator)
        .expect("a progress indicator");
    assert_eq!(node.numeric_value(), Some(50.));
}

/// The bar fills from the start edge (the right in right to left, gpui-kit), the buffer ahead of it; an endless bar
/// under reduced motion is a still line across the middle and asks for no frames.
#[gpui::test]
#[ignore = "patch 0132 regression since the b3503fc sync: a paint animation renders its view every frame (docs/upstream-notes.md)"]
fn the_indicator_fills_from_the_start_edge(cx: &mut TestAppContext) {
    // (name, right to left, indicator's left, right edge)
    let rows = [
        ("left to right", false, px(0.), px(100.)),
        ("right to left", true, px(100.), px(200.)),
    ];
    for (name, rtl, left, right) in rows {
        let cx = harness(cx, || {
            ProgressBar::new("bar")
                .value(Some(50.))
                .buffer(Some(75.))
                .into_any_element()
        });
        cx.update(|_, cx| {
            let direction = if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            direction.set_global(cx);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let indicator = bounds(cx, "progress-indicator");
        assert_eq!(
            (indicator.left(), indicator.right()),
            (left, right),
            "{name}"
        );
        assert_eq!(
            bounds(cx, "progress-buffer").size.width,
            px(150.),
            "{name}: buffer"
        );
        cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    }

    let cx = harness(cx, || ProgressBar::new("bar").into_any_element());
    cx.update(|_, cx| cx.set_reduce_motion(true));
    endless_frame(cx);
    assert_eq!(endless_frame(cx), (0, 0), "reduced: no frames");
    let still = bounds(cx, "progress-indicator");
    assert_eq!(
        (still.left(), still.right()),
        (px(65.), px(135.)),
        "reduced: a still line"
    );
    cx.update(|_, cx| cx.set_reduce_motion(false));
    endless_frame(cx);
    let (asked, painted) = endless_frame(cx);
    assert_eq!(
        (asked, painted > 0),
        (0, true),
        "endless: it paints at each present and renders no view"
    );
}

/// The styling contract: (a) root style, (b) part style, (c) a busy part style only while endless, (d) a value
/// transition override keeps it moving longer.
#[gpui::test]
fn root_part_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    // (name, value, track height, indicator height)
    let rows = [
        ("a value", Some(40.), px(6.), px(10.)),
        ("endless: busy style", None, px(6.), px(3.)),
    ];
    for (name, value, track, indicator) in rows {
        let cx = harness(cx, move || {
            ProgressBar::new("bar")
                .value(value)
                .h(px(10.))
                .part(ProgressPart::Track, |s| s.h(px(6.)))
                .part_state(ProgressPart::Indicator, State::Busy, |s| s.h(px(3.)))
                .into_any_element()
        });
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            bounds(cx, "progress-track").size.height,
            track,
            "{name}: part"
        );
        assert_eq!(
            bounds(cx, "progress-indicator").size.height,
            indicator,
            "{name}: root and busy"
        );
        cx.update(|_, cx| cx.set_reduce_motion(false));
    }

    // (long value transition, still moving 300 ms after the value changed)
    for (long, moving) in [(false, false), (true, true)] {
        let value = Rc::new(Cell::new(0.));
        let cx = harness(cx, {
            let value = value.clone();
            move || {
                ProgressBar::new("moving")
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
        value.set(80.);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(Duration::from_millis(300));
        frames_asked(cx);
        assert_eq!(frames_asked(cx) > 0, moving, "long value transition {long}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.progress` takes effect, and the app's own row
/// beats it. (name, the app's row, track height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, px(6.)),
        ("the app's row beats it", true, px(8.)),
    ];
    for (name, own, track) in rows {
        let cx = harness(cx, move || {
            ProgressBar::new("bar")
                .value(Some(40.))
                .when(own, |bar| bar.part(ProgressPart::Track, |s| s.h(px(8.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            progress: s.progress.part(ProgressPart::Track, |s| s.h(px(6.))),
            ..s
        });
        assert_eq!(bounds(cx, "progress-track").size.height, track, "{name}");
    }
}
