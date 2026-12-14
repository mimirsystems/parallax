//! The scroll view on GPUI's test platform: pulls by touch, trackpad and wheel, the keyboard's scroll and refresh
//! keys, the screen reader's "Refresh" button, reduce motion and the styling contract.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    Context, Modifiers, Render, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase,
    VisualTestContext,
    accesskit::{Action, Role as A11yRole},
    point, px,
};
use parallax_motion::{Curves, ReduceMotion, Timing};

use super::*;
use crate::{
    button::tests::press,
    test_support::{init_with_theme, redraw_with_sheet},
    theme_lists::RefreshStyle,
    toggle_control::tests::{act, nodes},
};

type Build = fn(ScrollView) -> ScrollView;

/// A 300 × 400 window with a scroll view of thirty 40 px rows whose refresh takes 500 ms.
struct Harness {
    refreshes: Rc<Cell<usize>>,
    build: Build,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let refreshes = self.refreshes.clone();
        let view = ScrollView::new("feed")
            .accessibility_label("Feed")
            .size_full()
            .on_refresh(move |_, cx| {
                refreshes.set(refreshes.get() + 1);
                let timer = cx.background_executor().timer(Duration::from_millis(500));
                cx.background_spawn(timer)
            })
            .children((0..30usize).map(|row| {
                div()
                    .id(("row", row))
                    .debug_selector(move || format!("row-{row}"))
                    .h(px(40.))
                    .child(format!("Row {row}"))
            }));
        div().size(px(300.)).h(px(400.)).child((self.build)(view))
    }
}

fn open(
    cx: &mut TestAppContext,
    style: RefreshStyle,
    build: Build,
) -> (&mut VisualTestContext, Rc<Cell<usize>>) {
    cx.update(|cx| {
        init_with_theme(cx);
        let mut theme = cx.theme().clone();
        theme.lists.refresh = style;
        theme.set(cx);
    });
    let refreshes = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let refreshes = refreshes.clone();
        move |_, _| Harness { refreshes, build }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, refreshes)
}

/// Draws frames for `ms` milliseconds, 16 ms apart, as a display would.
fn frames(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms / 16 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// A pan over the scroll view: its start, each move by `deltas` (positive pulls down), its end, from `source`.
fn pan(cx: &mut VisualTestContext, source: ScrollSource, precise: bool, deltas: &[f32]) {
    let event = |dy: f32, touch_phase| {
        let delta = point(px(0.), px(dy));
        ScrollEvent {
            position: point(px(150.), px(150.)),
            delta: match precise {
                true => ScrollDelta::Pixels(delta),
                false => ScrollDelta::Lines(point(0., dy / 20.)),
            },
            modifiers: Modifiers::default(),
            touch_phase,
            source,
        }
    };
    cx.simulate_event(event(0., TouchPhase::Started));
    for &dy in deltas {
        cx.simulate_event(event(dy, TouchPhase::Moved));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.simulate_event(event(0., TouchPhase::Ended));
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// The refresh button's busy state as screen readers see it.
fn busy(cx: &mut VisualTestContext) -> bool {
    nodes(cx)
        .into_iter()
        .find(|(_, node)| node.label() == Some("Refresh"))
        .is_some_and(|(_, node)| node.is_busy())
}

/// Pulls (RefreshIndicator's and CupertinoSliverRefreshControl's widget tests, as rows): which pull refreshes on each
/// style. The viewport is 396 px (the focus ring's border), so Material fires from 99 px, Cupertino at 100 px.
#[gpui::test]
fn pulls_refresh_by_their_style_rule(cx: &mut TestAppContext) {
    let touch = ScrollSource::Touch;
    let pointer = ScrollSource::Pointer;
    // (name, style, source, precise, pulls, refreshed)
    type Row = (
        &'static str,
        RefreshStyle,
        ScrollSource,
        bool,
        &'static [f32],
        usize,
    );
    let rows: [Row; 7] = [
        (
            "material: a long touch pull refreshes on release",
            RefreshStyle::Material,
            touch,
            true,
            &[40., 40., 40.],
            1,
        ),
        (
            "material: a short pull goes back",
            RefreshStyle::Material,
            touch,
            true,
            &[30., 30.],
            0,
        ),
        (
            "material: pulled then pushed back cancels",
            RefreshStyle::Material,
            touch,
            true,
            &[60., 60., -100.],
            0,
        ),
        (
            "material: a trackpad pull refreshes",
            RefreshStyle::Material,
            pointer,
            true,
            &[60., 60.],
            1,
        ),
        (
            "material: a wheel never pulls",
            RefreshStyle::Material,
            pointer,
            false,
            &[60., 60., 60.],
            0,
        ),
        (
            "cupertino: reaching the trigger refreshes",
            RefreshStyle::Cupertino,
            touch,
            true,
            &[50., 50.],
            1,
        ),
        (
            "cupertino: short of it does not",
            RefreshStyle::Cupertino,
            touch,
            true,
            &[45., 45.],
            0,
        ),
    ];
    for (name, style, source, precise, pulls, refreshed) in rows {
        let (cx, refreshes) = open(cx, style, |view| view);
        pan(cx, source, precise, pulls);
        assert_eq!(refreshes.get(), refreshed, "{name}");
        // The refresh runs 500 ms, then the indicator goes and the view can refresh again.
        frames(cx, 1000);
        assert!(!busy(cx), "{name}: done");
    }
}

/// Cupertino's refresh insets the content while it runs; once the refresh ends and the indicator settles, the content
/// comes back to the top instead of keeping the inset for the rest of the session.
#[gpui::test]
fn a_finished_inset_refresh_puts_the_content_back(cx: &mut TestAppContext) {
    let (cx, _) = open(cx, RefreshStyle::Cupertino, |view| view);
    let row = |cx: &mut VisualTestContext| cx.debug_bounds("row-0").expect("row-0").origin.y;
    let at_rest = row(cx);
    pan(cx, ScrollSource::Touch, true, &[50., 50.]);
    frames(cx, 200);
    assert!(
        row(cx) > at_rest,
        "the inset moves the content down while refreshing"
    );
    frames(cx, 1200);
    assert_eq!(
        row(cx),
        at_rest,
        "the inset is gone once the refresh has settled"
    );
}

/// While the app's refresh runs, the screen reader's refresh button is busy and a second pull starts nothing
/// (`show()` while refreshing); when it ends the button is idle again.
#[gpui::test]
fn a_refresh_runs_until_its_task_ends(cx: &mut TestAppContext) {
    let (cx, refreshes) = open(cx, RefreshStyle::Material, |view| view);
    cx.simulate_a11y_activation();
    pan(cx, ScrollSource::Touch, true, &[60., 60.]);
    frames(cx, 200);
    assert!(busy(cx), "busy while the task runs");
    pan(cx, ScrollSource::Touch, true, &[60., 60.]);
    assert_eq!(refreshes.get(), 1, "a pull while refreshing is ignored");
    frames(cx, 800);
    assert!(!busy(cx), "idle once it ends");
}

/// Keyboard: the scroll view is a Tab stop; arrows, Page Down, End and Home scroll it; F5 and Ctrl+R refresh.
#[gpui::test]
fn keys_scroll_and_refresh(cx: &mut TestAppContext) {
    let (cx, refreshes) = open(cx, RefreshStyle::Material, |view| view);
    cx.update(|window, cx| window.focus_next(cx));
    let top = |cx: &mut VisualTestContext| cx.debug_bounds("row-0").expect("row 0 drawn").top();
    // (key, row 0's top after it); 30 rows × 40 px in a 400 px viewport: 800 px to scroll.
    let rows = [
        (
            "down",
            px(2.) - cx.update(|window, _| window.line_height()) * 3.,
        ),
        ("end", px(2. - 800.)),
        ("home", px(2.)),
    ];
    for (key, expected) in rows {
        press(cx, key);
        assert!(
            (top(cx) - expected).abs() < px(0.5),
            "{key}: row 0 at {:?}",
            top(cx)
        );
    }
    for (key, refreshed) in [("f5", 1), ("ctrl-r", 1)] {
        press(cx, key);
        frames(cx, 1000);
        assert!(refreshes.get() >= refreshed, "{key} refreshes");
    }
    assert_eq!(refreshes.get(), 2);
}

/// Screen reader: a labelled scroll view, and a "Refresh" button whose Click refreshes.
#[gpui::test]
fn screen_readers_get_a_refresh_button(cx: &mut TestAppContext) {
    let (cx, refreshes) = open(cx, RefreshStyle::Material, |view| view);
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let roles: Vec<(Option<String>, A11yRole)> = nodes(cx)
        .into_iter()
        .map(|(_, node)| (node.label().map(str::to_owned), node.role()))
        .collect();
    assert!(roles.contains(&(Some("Feed".into()), A11yRole::ScrollView)));
    assert!(roles.contains(&(Some("Refresh".into()), A11yRole::Button)));
    act(cx, "Refresh", Action::Click, None);
    assert_eq!(refreshes.get(), 1);
}

/// Reduce motion: the indicator jumps to where it rests instead of moving, so the refresh asks for frames only for
/// the running task's spinner, which stands still too.
#[gpui::test]
fn reduce_motion_lands_at_once(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    cx.update(|cx| {
        let mut theme = cx.theme().clone();
        theme.motion.reduce_motion = ReduceMotion::Always;
        theme.set(cx);
    });
    let refreshes = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let refreshes = refreshes.clone();
        move |_, _| Harness {
            refreshes,
            build: |view| view,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press_refresh(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
    assert_eq!(frames, 0, "nothing animates under reduced motion");
}

fn press_refresh(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "f5");
}

/// The styling contract: (a) a root style, (b) a part style, (c) a part × state style (only while busy) and (d) a
/// motion override each take effect.
#[gpui::test]
fn root_part_and_state_styles_and_motion_take_effect(cx: &mut TestAppContext) {
    // (name, build, refresh first, the first row's left edge)
    let rows: [(&str, Build, bool, f32); 4] = [
        ("root style", |view| view.pl(px(10.)), false, 12.),
        (
            "part style",
            |view| view.part(ScrollViewPart::Content, |s| s.pl(px(20.))),
            false,
            22.,
        ),
        (
            "a state style outside its state does nothing",
            |view| view.part_state(ScrollViewPart::Content, State::Busy, |s| s.pl(px(30.))),
            false,
            2.,
        ),
        (
            "busy while refreshing",
            |view| view.part_state(ScrollViewPart::Content, State::Busy, |s| s.pl(px(30.))),
            true,
            32.,
        ),
    ];
    for (name, build, refresh, left) in rows {
        let (cx, _) = open(cx, RefreshStyle::Material, build);
        if refresh {
            press_refresh(cx);
            frames(cx, 100);
        }
        let row = cx.debug_bounds("row-0").expect("row 0 drawn");
        assert_eq!(row.left(), px(left), "{name}");
    }

    // (d): a 2 s snap still moves after 300 ms; the theme's 150 ms one has landed.
    for (slow, moving) in [(false, false), (true, true)] {
        let build: Build = match slow {
            true => {
                |view| view.motion(|m| m.snap(Timing::new(Duration::from_secs(2), Curves::LINEAR)))
            }
            false => |view| view,
        };
        let (cx, _) = open(cx, RefreshStyle::Cupertino, build);
        press_refresh(cx);
        frames(cx, 300);
        let inset = cx.debug_bounds("row-0").expect("row 0 drawn").top();
        assert_eq!(
            inset < px(62.),
            moving,
            "slow snap {slow}: row 0 at {inset:?}"
        );
    }
}

/// Pure: where each key takes the offset (GPUI's offsets go negative downward), clamped to the content.
#[test]
fn key_scroll_moves_and_clamps() {
    let (max, viewport, line) = (px(800.), px(400.), px(20.));
    // (key, offset before, offset after)
    let rows = [
        (KeyScroll::Down, px(0.), px(-60.)),
        (KeyScroll::Up, px(-30.), px(0.)),
        (KeyScroll::PageDown, px(0.), px(-320.)),
        (KeyScroll::PageDown, px(-700.), px(-800.)),
        (KeyScroll::PageUp, px(-100.), px(0.)),
        (KeyScroll::End, px(0.), px(-800.)),
        (KeyScroll::Home, px(-500.), px(0.)),
    ];
    for (key, before, after) in rows {
        assert_eq!(
            key_scroll(key, before, max, viewport, line),
            after,
            "{key:?}"
        );
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.scroll_view` takes effect, and the app's own row
/// beats it. (name, build, the first row's left edge)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |view| view, 22.),
        (
            "the app's row beats it",
            |view| view.part(ScrollViewPart::Content, |s| s.pl(px(30.))),
            32.,
        ),
    ];
    for (name, build, left) in rows {
        let (cx, _) = open(cx, RefreshStyle::Material, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            scroll_view: s
                .scroll_view
                .part(ScrollViewPart::Content, |s| s.pl(px(20.))),
            ..s
        });
        let row = cx.debug_bounds("row-0").expect("row 0 drawn");
        assert_eq!(row.left(), px(left), "{name}");
    }
}
