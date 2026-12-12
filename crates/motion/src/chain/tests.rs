//! flutter_animate's tests (v4.5.2 test/core_test.dart, test/animate_list_test.dart, test/effects/*_test.dart) as
//! table rows, one per Flutter test, named after it; Reanimated preset rows from the presets' sources; the
//! presence host's merge table; and GPUI test-platform runs of the elements (ticking, delays, reduce motion, no idle
//! frames). Flutter's rows read the effect's look where Flutter's tester reads the transition widget.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AnyElement, Context, Hsla, Pixels, Point, Render, Size, TestAppContext, Window, WindowHandle,
    div, point, prelude::*, px, size,
};

use super::presence::{Item, Life, merge};
use super::presets::in_out_quad;
use super::*;
use crate::curves::Curves;
use crate::motion::{Spring, SpringForm};

const VIEWPORT: Size<Pixels> = Size {
    width: px(800.),
    height: px(600.),
};

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Every drawing row's look `at` into its chain, played forward from the start (Flutter's tester pumping `at`).
fn looks(chain: &Effects, at: Duration) -> Vec<Look> {
    let resolved = resolve(&chain.rows);
    let value = match resolved.duration.is_zero() {
        true => 1.0,
        false => (at.as_secs_f64() / resolved.duration.as_secs_f64()).min(1.0),
    };
    resolved
        .entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            RowKind::Draw(effect) => {
                effect.look(entry.progress(value, resolved.duration), entry, VIEWPORT)
            }
            RowKind::Then | RowKind::Timing => None,
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn near_point<T: Into<f32> + Copy + std::fmt::Debug + Default + PartialEq>(
    a: Point<T>,
    b: Point<T>,
) -> bool {
    near(a.x.into(), b.x.into()) && near(a.y.into(), b.y.into())
}

fn same(a: &Look, b: &Look) -> bool {
    match (a, b) {
        (Look::Opacity(a), Look::Opacity(b)) => near(*a, *b),
        (Look::Translate(a), Look::Translate(b)) => near_point(*a, *b),
        (Look::Slide(a), Look::Slide(b)) => near_point(*a, *b),
        (
            Look::Scale {
                scale: a,
                alignment: x,
            },
            Look::Scale {
                scale: b,
                alignment: y,
            },
        ) => near(*a, *b) && x == y,
        (Look::Tint(a), Look::Tint(b)) => {
            near(a.h, b.h) && near(a.s, b.s) && near(a.l, b.l) && near(a.a, b.a)
        }
        _ => false,
    }
}

fn opacity(o: f32) -> Look {
    Look::Opacity(o)
}

fn scale(scale: f32) -> Look {
    Look::Scale {
        scale,
        alignment: point(0.5, 0.5),
    }
}

fn translate(x: f32, y: f32) -> Look {
    Look::Translate(point(px(x), px(y)))
}

fn blue() -> Hsla {
    gpui::blue()
}

#[test]
fn flutter_animate_effect_tests() {
    // (Flutter test, chain, time pumped, looks of its drawing rows)
    let rows: Vec<(&str, Effects, u64, Vec<Look>)> = vec![
        (
            "core_test: curved tween w/ 1000s duration (500 ms)",
            Effects::new()
                .fade(0.25, 0.75)
                .duration(ms(1000))
                .curve(Curves::EASE_OUT),
            500,
            vec![opacity(0.25 + Curves::EASE_OUT.transform(0.5) * 0.5)],
        ),
        (
            "core_test: curved tween w/ 1000s duration (1000 ms)",
            Effects::new()
                .fade(0.25, 0.75)
                .duration(ms(1000))
                .curve(Curves::EASE_OUT),
            1000,
            vec![opacity(0.75)],
        ),
        (
            "core_test: linear tween w/ 500ms duration (250 ms)",
            Effects::new().fade(0.25, 0.75).duration(ms(500)),
            250,
            vec![opacity(0.5)],
        ),
        (
            "core_test: linear tween w/ 500ms duration (500 ms)",
            Effects::new().fade(0.25, 0.75).duration(ms(500)),
            500,
            vec![opacity(0.75)],
        ),
        (
            "core_test: delayed tween (500 ms, not started)",
            Effects::new()
                .fade(None, None)
                .delay(ms(1000))
                .duration(ms(1000)),
            500,
            vec![opacity(0.)],
        ),
        (
            "core_test: delayed tween (1500 ms, half-way)",
            Effects::new()
                .fade(None, None)
                .delay(ms(1000))
                .duration(ms(1000)),
            1500,
            vec![opacity(0.5)],
        ),
        (
            "then_test: ThenEffect: core (250 ms)",
            Effects::new()
                .fade_in()
                .duration(ms(500))
                .then()
                .scale(0.5, None),
            250,
            vec![opacity(0.5), scale(0.5)],
        ),
        (
            "then_test: ThenEffect: core (750 ms)",
            Effects::new()
                .fade_in()
                .duration(ms(500))
                .then()
                .scale(0.5, None),
            750,
            vec![opacity(1.), scale(0.75)],
        ),
        (
            "fade_test: FadeEffect: core",
            Effects::new().fade(None, None).duration(ms(1000)),
            500,
            vec![opacity(0.5)],
        ),
        (
            "slide_test: SlideEffect: slide",
            Effects::new()
                .slide(point(0., 0.), point(1., 1.))
                .duration(ms(1000)),
            500,
            vec![Look::Slide(point(0.5, 0.5))],
        ),
        (
            "slide_test: SlideEffect: slideX",
            Effects::new().slide_x(None, 1.).duration(ms(1000)),
            500,
            vec![Look::Slide(point(0.5, 0.))],
        ),
        (
            "slide_test: SlideEffect: slideY",
            Effects::new().slide_y(None, 1.).duration(ms(1000)),
            500,
            vec![Look::Slide(point(0., 0.5))],
        ),
        (
            "move_test: MoveEffect: move",
            Effects::new()
                .move_(None, point(px(100.), px(100.)))
                .duration(ms(1000)),
            500,
            vec![translate(50., 50.)],
        ),
        (
            "move_test: MoveEffect: moveX",
            Effects::new().move_x(None, px(100.)).duration(ms(1000)),
            500,
            vec![translate(50., 0.)],
        ),
        (
            "move_test: MoveEffect: moveY",
            Effects::new().move_y(None, px(100.)).duration(ms(1000)),
            500,
            vec![translate(0., 50.)],
        ),
        (
            "scale_test: ScaleEffect: scaleXY",
            Effects::new().scale(None, 2.).duration(ms(1000)),
            500,
            vec![scale(1.5)],
        ),
        (
            "tint_test: TintEffect: tint",
            Effects::new().tint(blue(), None, None).duration(ms(1000)),
            500,
            vec![Look::Tint(blue().opacity(0.5))],
        ),
        (
            "tint_test: TintEffect: untint",
            Effects::new().untint(blue(), None, None).duration(ms(1000)),
            500,
            vec![Look::Tint(blue().opacity(0.5))],
        ),
        (
            "shake_test: ShakeEffect: shake (translation only)",
            Effects::new()
                .shake(1., point(px(10.), px(10.)))
                .duration(ms(1000)),
            250,
            vec![translate(10., 10.)],
        ),
        (
            "shake_test: ShakeEffect: shakeX",
            Effects::new().shake_x(1., px(10.)).duration(ms(1000)),
            250,
            vec![translate(10., 0.)],
        ),
        (
            "shake_test: ShakeEffect: shakeY",
            Effects::new().shake_y(1., px(10.)).duration(ms(1000)),
            250,
            vec![translate(0., 10.)],
        ),
        (
            "effect_test: Effect: inherit duration",
            Effects::new()
                .effect()
                .duration(ms(1000))
                .move_x(None, px(100.)),
            500,
            vec![translate(50., 0.)],
        ),
    ];
    for (name, chain, at, expected) in rows {
        let actual = looks(&chain, ms(at));
        assert!(
            actual.len() == expected.len() && actual.iter().zip(&expected).all(|(a, b)| same(a, b)),
            "{name}: {actual:?} != {expected:?}"
        );
    }
}

#[test]
fn a_tint_wraps_innermost_so_it_follows_the_moves() {
    // (chain, the looks from innermost to outermost)
    let rows = [
        (
            "move then tint",
            Effects::new().move_x(px(30.), px(30.)).tint(blue(), 1., 1.),
            vec![Look::Tint(blue()), translate(30., 0.)],
        ),
        (
            "tint, scale, fade: the tint stays innermost, the rest in order",
            Effects::new()
                .tint(blue(), 1., 1.)
                .scale(0.5, 0.5)
                .fade(0.5, 0.5),
            vec![Look::Tint(blue()), scale(0.5), opacity(0.5)],
        ),
    ];
    for (name, chain, expected) in rows {
        let resolved = resolve(&chain.rows);
        let looks: Vec<Look> = animate::wrapping_order(&resolved, 1.0, VIEWPORT)
            .into_iter()
            .filter_map(|(entry, effect, progress)| effect.look(progress, entry, VIEWPORT))
            .collect();
        assert!(
            looks.len() == expected.len() && looks.iter().zip(&expected).all(|(a, b)| same(a, b)),
            "{name}: {looks:?}"
        );
    }
}

#[test]
fn a_row_of_no_length_is_a_step() {
    // A 100 ms chain whose fade has no length and starts at 50 ms.
    let chain = Effects::new()
        .custom(None, None, |child, _, _| child)
        .duration(ms(100))
        .fade_in()
        .delay(ms(50))
        .duration(ms(0));
    // (time, the fade's opacity)
    let rows = [(0, 0.), (49, 0.), (50, 1.), (100, 1.)];
    for (at, expected) in rows {
        let looks = looks(&chain, ms(at));
        assert!(same(&looks[0], &opacity(expected)), "at {at} ms: {looks:?}");
    }
}

#[test]
fn then_effect_doc_example_timing() {
    // ThenEffect's doc comment: fadeIn(delay: 300, duration: 500) ends at 800; then; slide(400) starts at 800, ends
    // at 1200; then(delay: 300) sets the baseline to 1500; blur(delay: -150) starts at 1350; tint inherits 1350;
    // shake(delay: 0) starts at 1500. Blur is not ported: a fade takes its row.
    let chain = Effects::new()
        .fade_in()
        .delay(ms(300))
        .duration(ms(500))
        .then()
        .slide(None, None)
        .duration(ms(400))
        .then()
        .delay(ms(300))
        .fade(None, None)
        .early(ms(150))
        .tint(None, None, None)
        .shake(None, None)
        .delay(ms(0));
    let resolved = resolve(&chain.rows);
    let starts: Vec<u64> = resolved
        .entries
        .iter()
        .filter(|entry| matches!(entry.kind, RowKind::Draw(_)))
        .map(|entry| entry.delay.as_millis() as u64)
        .collect();
    assert_eq!(starts, [300, 800, 1350, 1350, 1500]);
    // `then` rows do not count to the length; the last row ends at 1500 + 400.
    assert_eq!(resolved.duration, ms(1900));
}

/// The looks of a chain folded into one opacity, offset and scale.
fn composite(chain: &Effects, at: u64) -> (f32, Point<Pixels>, f32) {
    looks(chain, ms(at)).into_iter().fold(
        (1., Point::default(), 1.),
        |(o, t, s), look| match look {
            Look::Opacity(x) => (o * x, t, s),
            Look::Translate(x) => (o, t + x, s),
            Look::Scale { scale, .. } => (o, t, s * scale),
            Look::Slide(_) | Look::Tint(_) => (o, t, s),
        },
    )
}

#[test]
fn reanimated_preset_rows() {
    use Preset::*;
    const MIN: f32 = ScaleEffect::MIN_SCALE;
    // (preset, ms, opacity, x, y, scale), from each preset's `initialValues` and `animations` (window 800 x 600).
    let rows: Vec<(LayoutAnimation, u64, f32, f32, f32, f32)> = vec![
        (FadeIn.into(), 0, 0., 0., 0., 1.),
        (FadeIn.into(), 150, 0.5, 0., 0., 1.),
        (FadeIn.into(), 300, 1., 0., 0., 1.),
        (FadeInRight.into(), 0, 0., 25., 0., 1.),
        (FadeInRight.into(), 300, 1., 0., 0., 1.),
        (FadeOutDown.into(), 300, 0., 0., 25., 1.),
        (SlideInLeft.into(), 0, 1., -800., 0., 1.),
        (SlideInLeft.into(), 300, 1., 0., 0., 1.),
        (SlideOutUp.into(), 300, 1., 0., -600., 1.),
        (ZoomIn.into(), 0, 1., 0., 0., MIN),
        (ZoomInRight.into(), 300, 1., 0., 0., 1.),
        (ZoomOutUp.into(), 300, 1., 0., -600., MIN),
        // BounceIn's keyframes: 1.2 at 55%, 0.9 at 70%, 1.1 at 85%, 1 at the end of 600 ms.
        (BounceIn.into(), 0, 1., 0., 0., MIN),
        (BounceIn.into(), 330, 1., 0., 0., 1.2),
        (BounceIn.into(), 420, 1., 0., 0., 0.9),
        (BounceIn.into(), 510, 1., 0., 0., 1.1),
        (BounceIn.into(), 600, 1., 0., 0., 1.),
        (BounceInDown.into(), 0, 1., 0., 600., 1.),
        (BounceInDown.into(), 330, 1., 0., -20., 1.),
        (BounceInDown.into(), 420, 1., 0., 10., 1.),
        (BounceInDown.into(), 600, 1., 0., 0., 1.),
        (BounceOutLeft.into(), 90, 1., 10., 0., 1.),
        (BounceOutLeft.into(), 600, 1., -800., 0., 1.),
        (BounceOut.into(), 270, 1., 0., 0., 1.2),
        (BounceOut.into(), 600, 1., 0., 0., MIN),
        // Modifiers: delay and duration, the default easing in-out quad half-way.
        (FadeIn.duration(ms(500)).delay(ms(100)), 100, 0., 0., 0., 1.),
        (
            FadeIn.duration(ms(500)).delay(ms(100)),
            350,
            0.5,
            0.,
            0.,
            1.,
        ),
        (
            FadeIn.duration(ms(400)).easing(Curves::LINEAR),
            100,
            0.25,
            0.,
            0.,
            1.,
        ),
        (BounceIn.duration(ms(1000)), 550, 1., 0., 0., 1.2),
        (
            FadeIn.with_initial_values(Values {
                opacity: Some(0.5),
                ..Values::default()
            }),
            0,
            0.5,
            0.,
            0.,
            1.,
        ),
    ];
    for (animation, at, o, x, y, s) in rows {
        let name = format!("{:?} at {at} ms", animation.preset);
        let (opacity, offset, scale) = composite(&animation.into(), at);
        assert!(
            near(opacity, o) && near_point(offset, point(px(x), px(y))) && near(scale, s),
            "{name}: ({opacity}, {offset:?}, {scale})"
        );
    }
}

#[test]
fn springify_runs_on_a_spring() {
    use Preset::*;
    let gentle = SpringCurve::new(Spring::GENTLE);
    let rows = resolve(&Effects::from(FadeIn.springify()).rows);
    assert_eq!(rows.duration, gentle.duration(), "the row lasts the spring");
    assert!(gentle.duration() > ms(100));
    assert_eq!(gentle.transform(1.), 1.);
    // `springify` clears an earlier duration; a later one is the spring's (perceptual) duration.
    assert_eq!(FadeIn.duration(ms(500)).springify().base.duration, None);
    let timed = FadeIn.springify().duration(ms(500)).damping_ratio(0.5);
    assert_eq!(
        timed.spring().form,
        SpringForm::Duration {
            duration: ms(500),
            damping_ratio: 0.5
        }
    );
    let physical = FadeIn.springify().stiffness(100.).damping(10.).mass(1.);
    assert_eq!(
        physical.spring().form,
        SpringForm::Physical {
            stiffness: 100.,
            damping: 10.
        }
    );
    assert_eq!(physical.spring().mass, 1.);
    // `dampingRatio` without a duration is damping for the default stiffness: `c = 2ζ√(km)`.
    let ratio = FadeIn.springify().damping_ratio(0.5).spring();
    let mut checked = false;
    if let SpringForm::Physical { stiffness, damping } = ratio.form {
        checked = (damping - 2. * 0.5 * (stiffness * ratio.mass).sqrt()).abs() < 1e-3;
    }
    assert!(
        checked,
        "a ratio with no duration stays physical, with c = 2ζ√(km)"
    );
}

#[test]
fn in_out_quad_table() {
    for (t, expected) in [(0., 0.), (0.25, 0.125), (0.5, 0.5), (0.75, 0.875), (1., 1.)] {
        assert!(near(in_out_quad(t), expected), "in_out_quad({t})");
    }
}

fn items(keys: &[(&'static str, Life)]) -> Vec<Item> {
    keys.iter()
        .map(|(key, life)| Item {
            key: (*key).into(),
            build: Rc::new(|_, _| div().into_any_element()),
            life: *life,
        })
        .collect()
}

fn next(keys: &[&'static str]) -> Vec<(gpui::ElementId, presence::Builder)> {
    keys.iter()
        .map(|key| {
            let build: presence::Builder = Rc::new(|_, _| div().into_any_element());
            ((*key).into(), build)
        })
        .collect()
}

fn shown(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match &item.life {
            Life::Present { generation } => format!("{} in{generation}", item.key),
            Life::Exiting { generation } => format!("{} out{generation}", item.key),
            Life::Exited { generation } => format!("{} exited{generation}", item.key),
        })
        .collect()
}

#[test]
fn presence_merge_table() {
    let present = |generation| Life::Present { generation };
    let exiting = Life::Exiting { generation: 0 };
    let exited = Life::Exited { generation: 0 };
    // (case, children before, keys listed now, has an exiting chain, children now)
    type Row = (
        &'static str,
        Vec<Item>,
        &'static [&'static str],
        bool,
        &'static [&'static str],
    );
    let rows: Vec<Row> = vec![
        (
            "first frame enters all",
            items(&[]),
            &["a", "b"],
            true,
            &["a in0", "b in0"],
        ),
        (
            "a removed child exits in place",
            items(&[("a", present(0)), ("b", present(0))]),
            &["a"],
            true,
            &["a in0", "b out0"],
        ),
        (
            "an exiting first child stays first",
            items(&[("a", present(0)), ("b", present(0))]),
            &["b"],
            true,
            &["a out0", "b in0"],
        ),
        (
            "without an exiting chain it goes at once",
            items(&[("a", present(0)), ("b", present(0))]),
            &["a"],
            false,
            &["a in0"],
        ),
        (
            "a finished exit is dropped",
            items(&[("a", present(0)), ("b", exited)]),
            &["a"],
            true,
            &["a in0"],
        ),
        (
            "an unfinished exit stays",
            items(&[("a", present(0)), ("b", exiting)]),
            &["a"],
            true,
            &["a in0", "b out0"],
        ),
        (
            "coming back while exiting enters again",
            items(&[("a", present(0)), ("b", exiting)]),
            &["a", "b"],
            true,
            &["a in0", "b in1"],
        ),
        (
            "coming back after the exit completed enters again",
            items(&[("a", present(0)), ("b", exited)]),
            &["a", "b"],
            true,
            &["a in0", "b in1"],
        ),
        (
            "a new child and an exit keep their places",
            items(&[("a", present(0)), ("b", present(0)), ("c", present(0))]),
            &["a", "d", "c"],
            true,
            &["a in0", "b out0", "d in0", "c in0"],
        ),
    ];
    for (case, before, now, exits, expected) in rows {
        assert_eq!(shown(&merge(before, next(now), exits)), expected, "{case}");
    }
}

#[test]
fn presence_exit_completed_table() {
    // (life, the exit generation that completed, next life)
    let rows = [
        (
            Life::Exiting { generation: 1 },
            1,
            Life::Exited { generation: 1 },
        ),
        (
            Life::Exiting { generation: 2 },
            1,
            Life::Exiting { generation: 2 },
        ),
        (
            Life::Present { generation: 2 },
            1,
            Life::Present { generation: 2 },
        ),
        (
            Life::Exited { generation: 1 },
            1,
            Life::Exited { generation: 1 },
        ),
    ];
    for (life, completed, next) in rows {
        assert_eq!(
            life.exit_completed(completed),
            next,
            "{life:?} after exit {completed}"
        );
    }
}

/// A view drawing whatever its closure builds.
type Draw = Box<dyn Fn(&mut Window, &mut Context<Host>) -> AnyElement>;
struct Host(Draw);

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.0)(window, cx)
    }
}

fn open(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut Context<Host>) -> AnyElement + 'static,
) -> WindowHandle<Host> {
    let window = cx.open_window(size(px(800.), px(600.)), |_, _| Host(Box::new(render)));
    cx.run_until_parked();
    window
}

/// Delivers the next frame after `step`, returning how many frame callbacks were waiting.
fn frame(window: &WindowHandle<Host>, cx: &mut TestAppContext, step: u64) -> usize {
    cx.executor().advance_clock(ms(step));
    let callbacks = window
        .update(cx, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap_or(0);
    cx.run_until_parked();
    callbacks
}

/// Gate 7's no-idle-frames rule: once the chains rest (within a few frames), the window gets no more frames.
fn settle(window: &WindowHandle<Host>, cx: &mut TestAppContext) {
    let mut moving = 0;
    while frame(window, cx, 16) > 0 {
        moving += 1;
        assert!(moving < 5, "never settled");
    }
    for _ in 0..3 {
        assert_eq!(frame(window, cx, 1000), 0, "idle frame requested");
    }
}

type Log = Rc<RefCell<Vec<f32>>>;

/// A chain whose custom row logs its value each frame, from 0 to 40 over 1 s (custom_test's chain).
fn logged(log: &Log) -> Effects {
    let log = log.clone();
    Effects::new()
        .custom(None, 40., move |child, value, _| {
            log.borrow_mut().push(value);
            child
        })
        .duration(ms(1000))
}

fn last(log: &Log) -> f32 {
    log.borrow().last().copied().unwrap_or(f32::NAN)
}

#[gpui::test]
fn custom_effect_core_then_no_idle_frames(cx: &mut TestAppContext) {
    // custom_test: CustomEffect: core — 20 half-way, 40 at the end; then the window gets no frames.
    let log = Log::default();
    let chain = logged(&log);
    let window = open(cx, move |_, _| {
        div()
            .animate("custom")
            .add_effects(chain.clone())
            .into_any_element()
    });
    assert!(frame(&window, cx, 500) > 0);
    assert!(near(last(&log), 20.), "half-way: {}", last(&log));
    assert!(frame(&window, cx, 500) > 0);
    assert!(near(last(&log), 40.), "end: {}", last(&log));
    settle(&window, cx);
}

#[gpui::test]
fn delayed_animate_waits_without_frames(cx: &mut TestAppContext) {
    // core_test: delayed animate — not started at 500 ms, half-way at 1500 ms.
    let log = Log::default();
    let chain = logged(&log);
    let window = open(cx, move |_, _| {
        div()
            .animate("delayed")
            .animate_delay(ms(1000))
            .add_effects(chain.clone())
            .into_any_element()
    });
    assert_eq!(frame(&window, cx, 500), 0, "no frames while waiting");
    assert_eq!(last(&log), 0.);
    frame(&window, cx, 500);
    frame(&window, cx, 500);
    assert!(near(last(&log), 20.), "half-way: {}", last(&log));
}

#[gpui::test]
fn reduced_motion_jumps_to_the_end(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let log = Log::default();
    let completed = Rc::new(std::cell::Cell::new(0));
    let chain = logged(&log);
    let done = completed.clone();
    let window = open(cx, move |_, _| {
        let done = done.clone();
        div()
            .animate("reduced")
            .add_effects(chain.clone())
            .on_complete(move |_, _, _| done.set(done.get() + 1))
            .into_any_element()
    });
    assert_eq!(last(&log), 40.);
    assert_eq!(completed.get(), 1);
    assert_eq!(frame(&window, cx, 16), 0);
}

#[gpui::test]
fn animate_list_staggers_by_interval(cx: &mut TestAppContext) {
    // animate_list_test: AnimateList: core, with an interval of 100 ms: each child starts 100 ms after the one before.
    let log = Log::default();
    let chain = logged(&log);
    let window = open(cx, move |_, _| {
        div()
            .children(
                AnimateList::new("list", [div(), div(), div()])
                    .interval(ms(100))
                    .add_effects(chain.clone()),
            )
            .into_any_element()
    });
    for step in [100, 100, 300] {
        frame(&window, cx, step);
    }
    let values = log.borrow();
    let frame_values = &values[values.len() - 3..];
    for (value, expected) in frame_values.iter().zip([20., 16., 12.]) {
        assert!(near(*value, expected), "{frame_values:?}");
    }
}

#[gpui::test]
fn presence_keeps_an_exiting_child_until_its_chain_ends(cx: &mut TestAppContext) {
    let keys: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(vec!["a"]));
    let builds = Rc::new(std::cell::Cell::new(0));
    let entering = Log::default();
    let exiting = Log::default();
    let (shown, built, enter_log, exit_log) = (
        keys.clone(),
        builds.clone(),
        entering.clone(),
        exiting.clone(),
    );
    let window = open(cx, move |_, _| {
        let (enter_log, exit_log) = (enter_log.clone(), exit_log.clone());
        let children: Vec<_> = shown
            .borrow()
            .iter()
            .map(|key| {
                let built = built.clone();
                let build: presence::Builder = Rc::new(move |_, _| {
                    built.set(built.get() + 1);
                    div().into_any_element()
                });
                ((*key).into(), build)
            })
            .collect();
        Presence::new("presence", div())
            .entering(Effects::new().custom(None, None, move |child, v, _| {
                enter_log.borrow_mut().push(v);
                child
            }))
            .exiting(Effects::new().custom(None, None, move |child, v, _| {
                exit_log.borrow_mut().push(v);
                child
            }))
            .children(children)
            .into_any_element()
    });
    assert_eq!(last(&entering), 0.);
    frame(&window, cx, 300);
    assert_eq!(last(&entering), 1., "entered in the default 300 ms");
    settle(&window, cx);

    keys.borrow_mut().clear();
    window.update(cx, |_, _, cx| cx.notify()).ok();
    cx.run_until_parked();
    assert_eq!(last(&exiting), 0., "exit starts");
    frame(&window, cx, 300);
    assert_eq!(last(&exiting), 1., "exit ends");
    settle(&window, cx);
    let builds_at_end = builds.get();
    window.update(cx, |_, _, cx| cx.notify()).ok();
    cx.run_until_parked();
    assert_eq!(builds.get(), builds_at_end, "the child is gone");
}
