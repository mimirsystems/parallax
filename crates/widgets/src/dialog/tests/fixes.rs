//! Rows for the completeness round (docs/widgets-dialog.md, Parity): each closed gap has a row that failed before.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    BackGestureEvent, BackGestureSource, Context, Modifiers, Render, ScrollDelta, ScrollEvent,
    ScrollHandle, TestAppContext, WindowInsets,
    accesskit::{Action, Role as A11yRole},
    point, px, size,
};
use parallax_motion::Timing;

use super::*;
use crate::{
    test_support::init_with_theme,
    toggle_control::tests::{act, nodes},
};

/// The window's dialog stack.
fn modals(cx: &mut VisualTestContext) -> Entity<Modals> {
    cx.update(|window, cx| Modals::entity(window, cx).expect("a root"))
}

/// gpui-kit component dialog.rs's layout: a body taller than the window scrolls between a fixed header and footer.
#[gpui::test]
fn long_content_scrolls_between_a_fixed_header_and_footer(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, |dialog, events| {
        (0..60).fold(recorded(dialog, events), |dialog, line| {
            dialog.child(format!("Line {line}"))
        })
    });
    open(cx);
    let (surface, body) = (bounds(cx, "dialog-0"), bounds(cx, "dialog-body-0"));
    let margin = cx.update(|_, cx| cx.theme().size.overlay_margin);
    assert!(
        surface.bottom() <= px(600.) - margin,
        "the surface fits: {surface:?}"
    );
    assert!(
        body.bottom() < surface.bottom(),
        "the footer stays below the body"
    );
    let footer = bounds(cx, "dialog-close-0");
    assert!(footer.top() >= surface.top(), "the header stays on screen");
    cx.simulate_event(ScrollEvent {
        position: body.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        ..Default::default()
    });
    draw(cx);
    let modals = modals(cx);
    let moved = cx.update(|_, cx| modals.read(cx).layers[0].body.offset().y);
    assert!(moved < px(0.), "the body scrolled ({moved:?})");
}

/// gpui-kit component `Dialog::width` (448 px default) and `Sheet::size` (350 px); Flutter's 9/16 bottom sheet.
#[gpui::test]
fn dialogs_and_sheets_take_their_sizes(cx: &mut TestAppContext) {
    type Configure = fn(Dialog) -> Dialog;
    // (name, configure, expected width, expected height or none to check the 9/16 cap)
    let rows: [(&str, Configure, Option<Pixels>, Option<Pixels>); 5] = [
        ("dialog: the theme's width", |d| d, Some(px(448.)), None),
        (
            "dialog: its own width",
            |d| d.width(px(300.)),
            Some(px(300.)),
            None,
        ),
        (
            "side sheet: the theme's size",
            |d| d.sheet(Placement::Right),
            Some(px(350.)),
            Some(px(600.)),
        ),
        (
            "side sheet: its own size",
            |d| d.sheet(Placement::Left).size(px(200.)),
            Some(px(200.)),
            Some(px(600.)),
        ),
        (
            "bottom sheet: its own height",
            |d| d.sheet(Placement::Bottom).size(px(250.)),
            Some(px(640.)),
            Some(px(250.)),
        ),
    ];
    for (name, configure, width, height) in rows {
        let (cx, _, _) = harness(cx, move |dialog, events| {
            configure(recorded(dialog, events))
        });
        open(cx);
        let surface = bounds(cx, "dialog-0");
        if let Some(width) = width {
            assert_eq!(surface.size.width, width, "{name}");
        }
        if let Some(height) = height {
            assert!(
                (surface.size.height - height).abs() < px(1.),
                "{name}: {surface:?}"
            );
        }
    }
    // An unsized bottom sheet with tall content stops at 9/16 of the window.
    let (cx, _, _) = harness(cx, |dialog, events| {
        (0..60).fold(recorded(dialog, events).sheet(Placement::Bottom), |d, l| {
            d.child(format!("Line {l}"))
        })
    });
    open(cx);
    let height = bounds(cx, "dialog-0").size.height;
    assert!(height <= px(600. * 9. / 16.) + px(1.), "{height:?}");
}

/// gpui-kit `window_safe_insets`, Flutter's `viewInsets`: what the system covers moves dialogs and sheets.
#[test]
fn hosts_keep_clear_of_the_safe_area_and_the_keyboard() {
    let viewport = size(px(400.), px(800.));
    let edges = |top: f32, bottom: f32| Edges {
        top: px(top),
        right: px(0.),
        bottom: px(bottom),
        left: px(0.),
    };
    let visible = |top: f32, bottom: f32| {
        Bounds::from_corners(point(px(0.), px(top)), point(px(400.), px(800. - bottom)))
    };
    // (name, visible top and bottom insets, safe area, edge, host insets (top, bottom), surface padding bottom)
    let rows = [
        (
            "dialog, nothing covered",
            (0., 0.),
            (0., 0.),
            None,
            (0., 0.),
            0.,
        ),
        (
            "dialog above the keyboard",
            (40., 300.),
            (40., 34.),
            None,
            (40., 300.),
            0.,
        ),
        (
            "bottom sheet under the gesture bar, padded",
            (40., 34.),
            (40., 34.),
            Some(Placement::Bottom),
            (40., 0.),
            34.,
        ),
        (
            "bottom sheet on the keyboard",
            (40., 300.),
            (40., 34.),
            Some(Placement::Bottom),
            (40., 300.),
            0.,
        ),
        (
            "top sheet under the notch, padded at the top only",
            (40., 34.),
            (40., 34.),
            Some(Placement::Top),
            (0., 34.),
            0.,
        ),
    ];
    for (name, (top, bottom), (safe_top, safe_bottom), edge, (host_top, host_bottom), pad) in rows {
        let (host, padding) = host_insets(
            viewport,
            visible(top, bottom),
            edges(safe_top, safe_bottom),
            edge,
        );
        assert_eq!(
            (host.top, host.bottom),
            (px(host_top), px(host_bottom)),
            "{name}"
        );
        assert_eq!(padding.bottom, px(pad), "{name}");
    }
}

/// The keyboard on the test platform: a dialog centres in the space above it, a bottom sheet sits on it.
#[gpui::test]
fn the_keyboard_lifts_dialogs_and_sheets(cx: &mut TestAppContext) {
    for sheet in [false, true] {
        let (cx, _, _) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events);
            if sheet {
                dialog.sheet(Placement::Bottom)
            } else {
                dialog
            }
        });
        open(cx);
        cx.simulate_insets_change(WindowInsets {
            ime: Edges {
                bottom: px(250.),
                ..Edges::default()
            },
            ..WindowInsets::default()
        });
        settle(cx);
        let surface = bounds(cx, "dialog-0");
        if sheet {
            assert!(
                (surface.bottom() - px(350.)).abs() < px(1.),
                "on the keyboard: {surface:?}"
            );
        } else {
            let off = (surface.center().y - px(175.)).abs();
            assert!(off < px(1.), "centred above the keyboard: {surface:?}");
        }
    }
}

/// Content behind the scrim: a page whose scroll offset the test reads. (Not an `on_scroll` count: patch 0111's
/// scroll chaining stops the event at the container that moved, before its own wheel listeners hear it.)
struct Behind {
    scroll: ScrollHandle,
}

impl Render for Behind {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("behind")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(div().h(px(2000.)))
    }
}

/// gpui-kit's occluding layer, React Aria `usePreventScroll`: the wheel over the scrim does not scroll the page.
#[gpui::test]
fn the_scrim_blocks_scrolling_behind(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let scroll = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let scroll = scroll.clone();
        move |window, cx| {
            let content = cx.new(|_| Behind { scroll });
            Root::new(content, window, cx)
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    draw(cx);
    let wheel = |cx: &mut VisualTestContext| {
        cx.simulate_event(ScrollEvent {
            position: point(px(5.), px(5.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-50.))),
            ..Default::default()
        });
        draw(cx);
    };
    wheel(cx);
    let scrolled = scroll.offset().y;
    assert!(scrolled < px(0.), "the page scrolls without a dialog");
    cx.update(|window, cx| {
        Modals::open(window, cx, |dialog, _, _| dialog.title("Modal")).expect("a root")
    });
    settle(cx);
    wheel(cx);
    assert_eq!(scroll.offset().y, scrolled, "the scrim takes the wheel");
}

/// gpui-kit component `!closing && on_ok`: a second Enter during the exit runs neither `on_ok` nor `on_close`.
#[gpui::test]
fn a_closing_dialog_does_not_answer_again(cx: &mut TestAppContext) {
    let oks = Rc::new(Cell::new(0));
    let (cx, _, events) = harness(cx, recorded);
    open(cx);
    let modals = modals(cx);
    let closed = cx.update(|_, cx| {
        let resolved = modals.read(cx).layers[0].resolved.borrow().clone();
        resolved.expect("rendered").on_close
    });
    let ok: Decision = {
        let oks = oks.clone();
        Rc::new(move |_, _| {
            oks.set(oks.get() + 1);
            true
        })
    };
    // Two confirms in one frame, as a double Enter or click before the exit draws.
    for _ in 0..2 {
        cx.update(|window, cx| {
            Modals::request_close(
                &modals.downgrade(),
                0,
                CloseReason::Confirm,
                &ok,
                &closed,
                window,
                cx,
            );
        });
    }
    settle(cx);
    assert_eq!(oks.get(), 1, "on_ok ran once");
    assert_eq!(
        *events.borrow(),
        [CloseReason::Confirm],
        "on_close ran once"
    );
}

fn back(cx: &mut VisualTestContext, phase: BackGesturePhase) -> bool {
    cx.update(|window, cx| {
        window
            .dispatch_event(
                gpui::InputEvent::to_platform_input(BackGestureEvent::new(
                    phase,
                    BackGestureEvent::key_press_position(window.viewport_size()),
                    0.,
                    BackGestureSource::Key,
                )),
                cx,
            )
            .default_prevented
    })
}

/// Flutter's `ModalRoute` popped by back, `PopScope` as `on_cancel`: Android's back (key or predictive gesture),
/// a Back key and the mouse's back button close the top dialog; the window tells the platform it handles back only
/// while one is open (patch 0100).
#[gpui::test]
fn platform_back_closes_the_top_dialog(cx: &mut TestAppContext) {
    // (way, alert)
    let rows = [
        ("gesture", false),
        ("gesture", true),
        ("key", false),
        ("mouse", false),
    ];
    for (way, alert) in rows {
        let (cx, opener, events) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events);
            if alert { dialog.alert() } else { dialog }
        });
        let handles =
            |cx: &mut VisualTestContext| cx.update(|window, _| window.framework_handles_back());
        assert!(!handles(cx), "{way}: no claim before");
        cx.update(|window, cx| opener.focus(window, cx));
        open(cx);
        assert!(handles(cx), "{way}: claimed while open");
        match way {
            "gesture" => {
                assert!(
                    back(cx, BackGesturePhase::Started),
                    "{way}: the dialog claims it"
                );
                back(cx, BackGesturePhase::Committed);
            }
            "key" => cx.dispatch_action(navigator::Back),
            _ => cx.simulate_mouse_down(
                point(px(5.), px(5.)),
                MouseButton::Navigate(NavigationDirection::Back),
                Modifiers::default(),
            ),
        }
        settle(cx);
        assert!(!shown(cx), "{way} alert {alert}: closed");
        assert_eq!(*events.borrow(), [CloseReason::Back], "{way}");
        assert!(!handles(cx), "{way}: released after");
    }
}

/// gpui-base `close_on_backdrop_press`, Flutter `barrierDismissible`: the scrim press is the app's choice.
#[gpui::test]
fn close_on_scrim_press_overrides_the_kind(cx: &mut TestAppContext) {
    // (alert, close_on_scrim_press, closes)
    for (alert, value, closes) in [(false, false, false), (true, true, true)] {
        let (cx, _, _) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events).close_on_scrim_press(value);
            if alert { dialog.alert() } else { dialog }
        });
        open(cx);
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
        settle(cx);
        assert_eq!(!shown(cx), closes, "alert {alert}, {value}");
    }
}

/// gpui-kit component `close_button` (on for a dialog), Radix `Dialog.Close`: it closes as Cancel; an alert has none.
#[gpui::test]
fn the_close_button_closes_as_cancel(cx: &mut TestAppContext) {
    for (alert, has) in [(false, true), (true, false)] {
        let (cx, _, events) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events);
            if alert { dialog.alert() } else { dialog }
        });
        open(cx);
        let close = cx.debug_bounds("dialog-close-0");
        assert_eq!(close.is_some(), has, "alert {alert}");
        if let Some(close) = close {
            cx.simulate_click(close.center(), Modifiers::default());
            settle(cx);
            assert!(!shown(cx));
            assert_eq!(*events.borrow(), [CloseReason::Cancel]);
        }
    }
}

/// Flutter `AlertDialog`'s `OverflowBar`: footer buttons that do not fit a narrow window wrap onto another row.
#[gpui::test]
fn footer_buttons_wrap_on_a_narrow_window(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, |dialog, _| {
        dialog
            .title("Narrow")
            .footer(
                Button::new("a")
                    .debug_selector(|| "a".into())
                    .child("A long first action"),
            )
            .footer(
                Button::new("b")
                    .debug_selector(|| "b".into())
                    .child("A long second action"),
            )
    });
    cx.simulate_resize(size(px(260.), px(600.)));
    open(cx);
    let (a, b) = (bounds(cx, "a"), bounds(cx, "b"));
    let surface = bounds(cx, "dialog-0");
    assert!(b.top() >= a.bottom(), "the second wraps below: {a:?} {b:?}");
    assert!(b.right() <= surface.right(), "inside the surface");
}

/// gpui-kit component root.rs `close_all_dialogs`: every layer closes, focus returns to the first opener.
#[gpui::test]
fn close_all_closes_every_layer(cx: &mut TestAppContext) {
    let (cx, opener, events) = harness(cx, recorded);
    cx.update(|window, cx| opener.focus(window, cx));
    open(cx);
    cx.update(|window, cx| {
        Modals::open(window, cx, |dialog, _, _| dialog.title("Second")).expect("a root")
    });
    settle(cx);
    cx.update(|window, cx| Modals::close_all(window, cx).expect("a root"));
    settle(cx);
    let modals = modals(cx);
    assert_eq!(cx.update(|_, cx| modals.read(cx).open_count()), 0);
    assert!(cx.debug_bounds("dialog-1").is_none() && !shown(cx));
    cx.update(|window, _| assert!(opener.is_focused(window), "focus returns to the opener"));
    assert!(
        events.borrow().is_empty(),
        "the app closed them: no on_close"
    );
}

/// component sheet.rs: a sheet's border and rounded corners only on the edge facing the content.
#[test]
fn sheets_round_and_border_only_their_inner_edge() {
    // (edge, the side that gets the border)
    let rows = [
        (Placement::Bottom, "top"),
        (Placement::Top, "bottom"),
        (Placement::Left, "right"),
        (Placement::Right, "left"),
    ];
    for (edge, side) in rows {
        let mut surface = (sheet_row(edge).inner)(div().id("s"), px(1.), px(8.));
        let style = gpui::Styled::style(&mut surface).clone();
        let widths = style.border_widths;
        let set = [
            ("top", widths.top.is_some()),
            ("right", widths.right.is_some()),
            ("bottom", widths.bottom.is_some()),
            ("left", widths.left.is_some()),
        ];
        for (name, has) in set {
            assert_eq!(has, name == side, "{edge:?}: border on the {name}");
        }
        let radii = style.corner_radii;
        let rounded = [
            radii.top_left.is_some(),
            radii.top_right.is_some(),
            radii.bottom_right.is_some(),
            radii.bottom_left.is_some(),
        ];
        assert_eq!(
            rounded.iter().filter(|r| **r).count(),
            2,
            "{edge:?}: two corners"
        );
    }
}

/// gorhom's `enablePanDownToClose={false}`, Flutter `enableDrag: false`: no grabber, a drag does not close it.
#[gpui::test]
fn drag_to_close_can_be_turned_off(cx: &mut TestAppContext) {
    for (alert, value, closes) in [(false, false, false), (true, true, true)] {
        let (cx, _, _) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events)
                .sheet(Placement::Bottom)
                .drag_to_close(value);
            if alert { dialog.alert() } else { dialog }
        });
        open(cx);
        assert_eq!(
            cx.debug_bounds("sheet-handle-0").is_some(),
            value,
            "the grabber"
        );
        let start = bounds(cx, "dialog-0").origin + point(px(100.), px(10.));
        drag(cx, start, px(400.), 10);
        assert_eq!(!shown(cx), closes, "alert {alert}, {value}");
    }
}

/// A finger dragged from `start` down by `distance` in `steps` 16 ms apart, then lifted.
fn drag(cx: &mut VisualTestContext, start: Point<Pixels>, distance: Pixels, steps: usize) {
    touch(cx, TouchPhase::Started, start, Duration::ZERO);
    for step in 1..=steps {
        let at = start + point(px(0.), distance * (step as f32 / steps as f32));
        touch(cx, TouchPhase::Moved, at, Duration::from_millis(16));
    }
    touch(
        cx,
        TouchPhase::Ended,
        start + point(px(0.), distance),
        Duration::from_millis(16),
    );
    settle(cx);
}

/// Flutter `BottomSheet` (`enableDrag`): a drag on the sheet's title, not only its grabber, moves and closes it.
#[gpui::test]
fn a_bottom_sheet_drags_from_anywhere_on_it(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, |dialog, events| {
        recorded(dialog, events).sheet(Placement::Bottom)
    });
    open(cx);
    let surface = bounds(cx, "dialog-0");
    let title = surface.origin + point(px(40.), surface.size.height * 0.25);
    drag(cx, title, surface.size.height * 0.8, 10);
    assert!(!shown(cx));
    assert_eq!(*events.borrow(), [CloseReason::Drag]);
}

/// `_SnappingSimulation._getSnapSize` (draggable_scrollable_sheet_test.dart's snapping cases) and the close rule
/// below the smallest detent.
#[test]
fn a_released_sheet_settles_by_flutters_snap_rule() {
    let snaps = [px(200.), px(400.), px(800.)];
    // (name, height, downward velocity, closable, settles)
    let rows = [
        (
            "Does not snap away from initial child on build",
            px(200.),
            0.,
            true,
            SheetSettle::Detent(0),
        ),
        (
            "Snaps to the nearest size at rest (below the middle)",
            px(290.),
            0.,
            true,
            SheetSettle::Detent(0),
        ),
        (
            "Snaps to the nearest size at rest (above the middle)",
            px(310.),
            0.,
            true,
            SheetSettle::Detent(1),
        ),
        (
            "Fling up snaps to the next size",
            px(250.),
            -500.,
            true,
            SheetSettle::Detent(1),
        ),
        (
            "Fling down snaps to the previous size",
            px(780.),
            500.,
            true,
            SheetSettle::Detent(1),
        ),
        (
            "A slow move counts as rest",
            px(390.),
            10.,
            true,
            SheetSettle::Detent(1),
        ),
        (
            "Above the largest stays at the largest",
            px(900.),
            0.,
            true,
            SheetSettle::Detent(2),
        ),
        (
            "Below the smallest, past half, springs back",
            px(150.),
            100.,
            true,
            SheetSettle::Detent(0),
        ),
        (
            "Below the smallest, under half, closes",
            px(90.),
            100.,
            true,
            SheetSettle::Close,
        ),
        (
            "Below the smallest, a fast fling closes",
            px(190.),
            701.,
            true,
            SheetSettle::Close,
        ),
        (
            "Below the smallest, a fling at the threshold does not count (BottomSheet)",
            px(190.),
            700.,
            true,
            SheetSettle::Detent(0),
        ),
        (
            "Below the smallest, a fling up under half still closes (BottomSheet)",
            px(60.),
            -2000.,
            true,
            SheetSettle::Close,
        ),
        (
            "Below the smallest, a fling up past half opens (BottomSheet)",
            px(140.),
            -2000.,
            true,
            SheetSettle::Detent(0),
        ),
        (
            "Not closable: springs back",
            px(10.),
            2000.,
            false,
            SheetSettle::Detent(0),
        ),
    ];
    for (name, height, velocity, closable, settles) in rows {
        assert_eq!(
            sheet_settle(height, velocity, &snaps, closable),
            settles,
            "{name}"
        );
    }
}

/// Detents as data: fractions, heights and the content's own height, capped by the visible height.
#[test]
fn detent_heights_resolve_against_the_visible_height() {
    let max = px(800.);
    // (name, detents, size, content height, keyboard fills, heights)
    type Row = (
        &'static str,
        Option<Vec<Detent>>,
        Option<Pixels>,
        Pixels,
        bool,
        Vec<Pixels>,
    );
    let rows: [Row; 6] = [
        (
            "default: content",
            None,
            None,
            px(300.),
            false,
            vec![px(300.)],
        ),
        (
            "default: content capped at 9/16",
            None,
            None,
            px(700.),
            false,
            vec![px(450.)],
        ),
        (
            "size: one detent",
            None,
            Some(px(250.)),
            px(700.),
            false,
            vec![px(250.)],
        ),
        (
            "medium and large, sorted",
            Some(vec![Detent::LARGE, Detent::MEDIUM]),
            None,
            px(0.),
            false,
            vec![px(400.), px(800.)],
        ),
        (
            "fit content and a fixed height, capped at the visible height",
            Some(vec![Detent::FitContent, Detent::Height(px(900.))]),
            None,
            px(120.),
            false,
            vec![px(120.), px(800.)],
        ),
        (
            "fill parent while the keyboard shows",
            Some(vec![Detent::MEDIUM]),
            None,
            px(0.),
            true,
            vec![px(800.)],
        ),
    ];
    for (name, detents, size, natural, fills, heights) in rows {
        assert_eq!(
            detent_heights(detents.as_deref(), size, natural, max, fills),
            heights,
            "{name}"
        );
    }
}

/// UIKit's `largestUndimmedDetentIdentifier`, gorhom's backdrop `appearsOnIndex`.
#[test]
fn the_scrim_dims_above_the_largest_undimmed_detent() {
    let snaps = [px(200.), px(400.), px(800.)];
    // (name, height, largest undimmed, dim)
    let rows = [
        ("modal: always dimmed", px(200.), None, 1.),
        ("at the undimmed detent", px(200.), Some(0), 0.),
        ("halfway to the next", px(300.), Some(0), 0.5),
        ("at the next", px(400.), Some(0), 1.),
        ("undimmed at the largest: never dims", px(800.), Some(2), 0.),
    ];
    for (name, height, undimmed, expected) in rows {
        assert_eq!(dim(height, &snaps, undimmed), expected, "{name}");
    }
}

/// The finger on a bottom sheet, one row per (state, input): DraggableScrollableSheet's hand-off with its scroll.
#[test]
fn sheet_touch_transitions() {
    let now = Instant::now();
    let (finger, other) = (TouchId(1), TouchId(2));
    let at = |y: f32| point(px(10.), px(y));
    let down = |in_body| SheetInput::Down {
        touch: finger,
        at: at(100.),
        now,
        on_sheet: true,
        in_body,
    };
    let moved = |touch, y: f32, body_at_top, sheet_full| SheetInput::Move {
        touch,
        at: at(y),
        now,
        slop: px(18.),
        body_at_top,
        sheet_full,
        reveal: 0.5,
    };
    let pending = |in_body| SheetTouch::Pending {
        touch: finger,
        start: at(100.),
        since: now,
        at: at(100.),
        in_body,
    };
    // A drag remembers where it began: the finger's start (or where the scroll handed over) and the reveal then.
    let dragging_from = |from: f32, y: f32, in_body| SheetTouch::Dragging {
        touch: finger,
        at: at(y),
        in_body,
        drag: Drag {
            start_y: px(from),
            start_reveal: 0.5,
        },
    };
    let dragging = |y: f32, in_body| dragging_from(100., y, in_body);
    let scrolling = |y: f32| SheetTouch::Scrolling {
        touch: finger,
        at: at(y),
    };
    let start = |from: f32, to: f32, pin_body| SheetAction::Start {
        from: px(from),
        since: now,
        to: px(to),
        pin_body,
    };
    // (name, state, input, next state, action)
    let rows = [
        (
            "down on the sheet",
            SheetTouch::Idle,
            down(false),
            pending(false),
            SheetAction::None,
        ),
        (
            "down on a control: not the sheet's",
            SheetTouch::Idle,
            SheetInput::Down {
                touch: finger,
                at: at(100.),
                now,
                on_sheet: false,
                in_body: false,
            },
            SheetTouch::Idle,
            SheetAction::None,
        ),
        (
            "a move in the slop",
            pending(false),
            moved(finger, 110., true, false),
            SheetTouch::Pending {
                touch: finger,
                start: at(100.),
                since: now,
                at: at(110.),
                in_body: false,
            },
            SheetAction::None,
        ),
        (
            "past the slop on the header: drags",
            pending(false),
            moved(finger, 130., false, true),
            dragging(130., false),
            start(100., 130., false),
        ),
        (
            "sideways: not the sheet's",
            pending(false),
            SheetInput::Move {
                touch: finger,
                at: point(px(60.), px(105.)),
                now,
                slop: px(18.),
                body_at_top: true,
                sheet_full: true,
                reveal: 0.5,
            },
            SheetTouch::Idle,
            SheetAction::None,
        ),
        (
            "body at its top, down: drags",
            pending(true),
            moved(finger, 130., true, true),
            dragging(130., true),
            start(100., 130., true),
        ),
        (
            "body scrolled, down: scrolls",
            pending(true),
            moved(finger, 130., false, true),
            scrolling(130.),
            SheetAction::None,
        ),
        (
            "body, up, sheet not full: grows first",
            pending(true),
            moved(finger, 70., false, false),
            dragging(70., true),
            start(100., 70., true),
        ),
        (
            "body, up, sheet full: scrolls",
            pending(true),
            moved(finger, 70., true, true),
            scrolling(70.),
            SheetAction::None,
        ),
        (
            "dragging follows",
            dragging(130., false),
            moved(finger, 150., true, false),
            dragging(150., false),
            SheetAction::Follow {
                to: px(150.),
                pin_body: false,
            },
        ),
        (
            "dragging the body up when full: hands to the scroll",
            dragging(130., true),
            moved(finger, 120., true, true),
            scrolling(120.),
            SheetAction::End,
        ),
        (
            "scrolling reaches the top, moving down: hands to the sheet",
            scrolling(130.),
            moved(finger, 140., true, true),
            dragging_from(130., 140., true),
            start(130., 140., true),
        ),
        (
            "scrolling, not at the top",
            scrolling(130.),
            moved(finger, 140., false, true),
            scrolling(140.),
            SheetAction::None,
        ),
        (
            "lifted while dragging: settles",
            dragging(130., false),
            SheetInput::Up { touch: finger },
            SheetTouch::Idle,
            SheetAction::End,
        ),
        (
            "lifted while pending",
            pending(false),
            SheetInput::Up { touch: finger },
            SheetTouch::Idle,
            SheetAction::None,
        ),
        (
            "lifted while scrolling",
            scrolling(130.),
            SheetInput::Up { touch: finger },
            SheetTouch::Idle,
            SheetAction::None,
        ),
        (
            "another finger moves: ignored",
            dragging(130., false),
            moved(other, 300., true, false),
            dragging(130., false),
            SheetAction::None,
        ),
        (
            "another finger lifts: ignored",
            dragging(130., false),
            SheetInput::Up { touch: other },
            dragging(130., false),
            SheetAction::None,
        ),
        (
            "a second finger down: ignored",
            pending(false),
            down(false),
            pending(false),
            SheetAction::None,
        ),
        (
            "a move with no finger",
            SheetTouch::Idle,
            moved(finger, 130., true, true),
            SheetTouch::Idle,
            SheetAction::None,
        ),
    ];
    for (name, state, input, next, action) in rows {
        assert_eq!(state.next(input), (next, action), "{name}");
    }
}

fn sheet_with_detents(dialog: Dialog, events: Events) -> Dialog {
    recorded(dialog, events)
        .sheet(Placement::Bottom)
        .detents([Detent::MEDIUM, Detent::LARGE])
}

fn detent(cx: &mut VisualTestContext) -> Option<usize> {
    let modals = modals(cx);
    cx.update(|_, cx| modals.read(cx).detent())
}

/// gorhom `index` / `snapToIndex` / `onChange`, UIKit's detents: opens at the start detent, snaps on request, and a
/// drag or fling moves between detents; the height follows.
#[gpui::test]
fn a_sheet_rests_at_detents(cx: &mut TestAppContext) {
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = heard.clone();
    let (cx, _, _) = harness(cx, move |dialog, events| {
        let log = log.clone();
        sheet_with_detents(dialog, events)
            .on_detent_change(move |index, _, _| log.borrow_mut().push(index))
    });
    open(cx);
    assert_eq!(detent(cx), Some(0));
    let height = |cx: &mut VisualTestContext| bounds(cx, "dialog-0").size.height;
    assert!(
        (height(cx) - px(300.)).abs() < px(1.),
        "medium: half of 600"
    );
    cx.update(|window, cx| Modals::snap_to(window, cx, 1).expect("a root"));
    settle(cx);
    assert_eq!(detent(cx), Some(1));
    let large = height(cx);
    assert!((large - px(600.)).abs() < px(1.), "large: {large:?}");
    // A slow drag down to near the middle settles at medium; footer and header stay on screen.
    let top = bounds(cx, "dialog-0").origin + point(px(50.), px(10.));
    drag(cx, top, px(280.), 20);
    assert_eq!(detent(cx), Some(0));
    assert!((height(cx) - px(300.)).abs() < px(1.), "back at medium");
    assert_eq!(*heard.borrow(), [0, 1, 0], "on_detent_change heard each");
}

/// UIKit's grabber is adjustable: a screen reader's Increment and Decrement move between detents.
#[gpui::test]
fn the_grabber_steps_between_detents(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, sheet_with_detents);
    cx.simulate_a11y_activation();
    open(cx);
    let (_, grabber) = nodes(cx)
        .into_iter()
        .find(|(_, node)| node.label() == Some(Text::SheetGrabber.english()))
        .expect("a grabber node");
    assert_eq!(grabber.role(), A11yRole::Slider);
    for (action, expected) in [
        (Action::Increment, 1),
        (Action::Increment, 1),
        (Action::Decrement, 0),
    ] {
        act(cx, Text::SheetGrabber.english(), action, None);
        settle(cx);
        assert_eq!(detent(cx), Some(expected), "{action:?}");
    }
}

/// UIKit's `largestUndimmedDetentIdentifier`: at an undimmed detent the content behind takes presses and the sheet
/// is not modal; above it the scrim is back.
#[gpui::test]
fn below_the_undimmed_detent_the_content_behind_takes_input(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, |dialog, events| {
        sheet_with_detents(dialog, events).largest_undimmed_detent(0)
    });
    open(cx);
    cx.simulate_click(point(px(790.), px(250.)), Modifiers::default());
    settle(cx);
    assert!(shown(cx), "a press behind does not close it");
    assert!(events.borrow().is_empty());
    let modals = modals(cx);
    let scrim_opacity = cx.update(|_, cx| {
        let layer = &modals.read(cx).layers[0];
        let resolved = layer.resolved.borrow().clone().expect("rendered");
        dim(
            resolved.extent * layer.reveal.value(),
            &resolved.snaps,
            Some(0),
        )
    });
    assert_eq!(scrim_opacity, 0., "undimmed");
    cx.update(|window, cx| Modals::snap_to(window, cx, 1).expect("a root"));
    settle(cx);
    cx.simulate_click(point(px(790.), px(250.)), Modifiers::default());
    settle(cx);
    assert!(!shown(cx), "dimmed: the scrim closes it");
}

/// gorhom `keyboardBehavior="extend"`: the keyboard raises the sheet to its largest detent; hidden, it returns.
#[gpui::test]
fn the_keyboard_extends_a_sheet(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, |dialog, events| {
        sheet_with_detents(dialog, events).keyboard_behavior(KeyboardBehavior::Extend)
    });
    open(cx);
    let keyboard = |cx: &mut VisualTestContext, bottom: f32| {
        cx.simulate_insets_change(WindowInsets {
            ime: Edges {
                bottom: px(bottom),
                ..Edges::default()
            },
            ..WindowInsets::default()
        });
        settle(cx);
        bounds(cx, "dialog-0")
    };
    let up = keyboard(cx, 200.);
    assert!(
        (up.size.height - px(400.)).abs() < px(1.),
        "all the room above the keyboard: {up:?}"
    );
    assert!((up.bottom() - px(400.)).abs() < px(1.), "on the keyboard");
    let down = keyboard(cx, 0.);
    assert!(
        (down.size.height - px(300.)).abs() < px(1.),
        "back at medium: {down:?}"
    );
}

/// docs/widgets-styling.md: a root style, a part style, a part × state style and a motion override take effect.
#[gpui::test]
fn root_part_state_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    // Root: GPUI `Styled` on the dialog sets the surface's width.
    let (cx, _, _) = harness(cx, |dialog, events| recorded(dialog, events).w(px(320.)));
    open(cx);
    assert_eq!(bounds(cx, "dialog-0").size.width, px(320.), "root style");

    // A part: the footer's top margin. A part in a state: `Open` while it is open.
    let (cx, _, _) = harness(cx, |dialog, events| {
        recorded(dialog, events)
            .part(DialogPart::Body, |s| s.min_h(px(150.)))
            .part_state(DialogPart::Surface, State::Open, |s| s.w(px(380.)))
            .part_state(DialogPart::Surface, State::Pressed, |s| s.w(px(100.)))
    });
    open(cx);
    assert!(
        bounds(cx, "dialog-body-0").size.height >= px(150.),
        "part style"
    );
    assert_eq!(
        bounds(cx, "dialog-0").size.width,
        px(380.),
        "part × state: Open on, Pressed off"
    );

    // Motion: a slow enter keeps the dialog fading after the theme's 150 ms would have finished.
    let (cx, _, _) = harness(cx, |dialog, events| {
        recorded(dialog, events).motion(|m| {
            m.enter(Timing::new(
                Duration::from_secs(10),
                parallax_motion::Curves::LINEAR,
            ))
        })
    });
    let at = bounds(cx, "open").center();
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    draw(cx);
    let modals = modals(cx);
    let reveal = cx.update(|_, cx| modals.read(cx).layers[0].reveal.value());
    assert!(reveal < 0.5, "still entering ({reveal})");
}

/// UIKit's `prefersScrollingExpandsWhenScrolledToEdge` through the body's real scroll path (review correct-a #1): a
/// finger dragging a medium sheet's long body up grows it to large before the body scrolls. The body's own scroll
/// listener (the sheet's hand-off) hears the scroll its Div takes (patch 0111 chains after it).
#[gpui::test]
fn a_body_drag_grows_a_medium_sheet_before_the_body_scrolls(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, |dialog, events| {
        (0..80).fold(sheet_with_detents(dialog, events), |dialog, line| {
            dialog.child(format!("Line {line}"))
        })
    });
    open(cx);
    assert_eq!(detent(cx), Some(0), "opens at medium");
    let at = bounds(cx, "dialog-body-0").center();
    let steps = [(TouchPhase::Started, 0.)]
        .into_iter()
        .chain([(TouchPhase::Moved, -40.); 4])
        .chain([(TouchPhase::Ended, 0.)]);
    for (touch_phase, dy) in steps {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            touch_phase,
            source: ScrollSource::Touch,
            ..Default::default()
        });
        draw(cx);
    }
    settle(cx);
    let modals = modals(cx);
    let offset = cx.update(|_, cx| modals.read(cx).layers[0].body.offset().y);
    assert_eq!(
        (detent(cx), offset),
        (Some(1), px(0.)),
        "the sheet grew, the body stayed"
    );
}

/// UIKit's `largestUndimmedDetentIdentifier` while a finger drags (review correct-a #6): across the undimmed detent
/// the sheet turns modal (scrim, focus trap, `aria-modal`, background hidden) exactly once each way, and focus stays
/// where it was.
#[gpui::test]
fn dragging_across_the_undimmed_detent_switches_modal_once_each_way(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, |dialog, events| {
        sheet_with_detents(dialog, events).largest_undimmed_detent(0)
    });
    cx.simulate_a11y_activation();
    open(cx);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
    let before = focused(cx);
    assert!(before.is_some(), "the sheet took focus");
    let mut modal = false;
    let mut seen = vec![modal];
    let mut tallest = px(0.);
    let start = bounds(cx, "dialog-0").origin + point(px(50.), px(10.));
    // Up 200 px (past medium's 300 px towards large), then down 250 px (below medium), 10 steps each.
    let path = (1..=10)
        .map(|step| px(-20.) * step as f32)
        .chain((1..=10).map(|step| px(-200.) + px(25.) * step as f32));
    touch(cx, TouchPhase::Started, start, Duration::ZERO);
    for dy in path {
        touch(
            cx,
            TouchPhase::Moved,
            start + point(px(0.), dy),
            Duration::from_millis(16),
        );
        if let Some((_, dialog)) = nodes(cx)
            .into_iter()
            .find(|(_, node)| node.role() == A11yRole::Dialog)
        {
            modal = dialog.is_modal();
        }
        tallest = tallest.max(bounds(cx, "dialog-0").size.height);
        let trapped =
            cx.update(|window, cx| crate::focus_trap::active_focus_trap(window, cx).is_some());
        assert_eq!(trapped, modal, "the focus trap follows modal at {dy:?}");
        if seen.last() != Some(&modal) {
            seen.push(modal);
        }
        assert_eq!(focused(cx), before, "focus stays at {dy:?}");
    }
    assert_eq!(seen, [false, true, false], "modal once each way");
    assert!(
        tallest > px(450.),
        "the sheet followed the finger ({tallest:?})"
    );
}
