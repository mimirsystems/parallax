//! Presses and scrolls over a view on Windows and Wayland, where the window hears them and the view's element passes on what the
//! policy grants (hear.rs). Around the view is a page that logs what it hears.

use parallax::gpui::{
    DragAxes, Entity, Modifiers, MouseButton, NativeViewPointerInput, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px,
};

use super::fake::*;

#[parallax::gpui::test]
fn a_press_goes_where_the_policy_says(cx: &mut TestAppContext) {
    let shared = NativeViewPointerInput::SharedWithPage {
        drags_kept_by_view: DragAxes::default(),
    };
    /// In a view at 0, pressed at 10, 10 and released outside it: it keeps what it was given until the release.
    const VIEW: [&str; 2] = ["down (10px, 10px)", "up (10px, 300px)"];
    // (policy, the view uses what it hears, the view hears the press, the page around it too)
    let rows = [
        (NativeViewPointerInput::PageOnly, false, false, true),
        (NativeViewPointerInput::PageOnly, true, false, true),
        (shared, false, true, true),
        (shared, true, true, false),
        (NativeViewPointerInput::ViewOnly, false, true, false),
        (NativeViewPointerInput::ViewOnly, true, true, false),
    ];
    for (policy, uses, view, page) in rows {
        let log = match uses {
            true => press::<USES_INPUT>(policy, cx),
            false => press::<CONTROL>(policy, cx),
        };
        let name = if uses { "uses1" } else { "control1" };
        let mut expected = Vec::new();
        if view {
            expected.push(format!("{name} {}", VIEW[0]));
        }
        if page {
            expected.push("page down".to_owned());
        }
        if view {
            expected.push(format!("{name} {}", VIEW[1]));
        }
        assert_eq!(log, expected, "{policy:?}, the view uses input: {uses}");
    }
}

/// A wheel's one step, a scroll by itself. Nothing here can scroll, the view has not said that it could, and the page
/// only listens.
#[parallax::gpui::test]
fn a_scroll_goes_where_the_policy_says(cx: &mut TestAppContext) {
    let shared = NativeViewPointerInput::SharedWithPage {
        drags_kept_by_view: DragAxes::default(),
    };
    let (plain, ctrl) = (Modifiers::none(), Modifiers::control());
    const VIEW: &str = "scroll (10px, 10px)";
    const PAGE: &str = "page scroll";
    // (name, policy, the keys held, the view uses what it hears, who hears it in order)
    #[rustfmt::skip]
    let rows = [
        ("the page's", NativeViewPointerInput::PageOnly, plain, true, [PAGE].as_slice()),
        ("the page's, to zoom it", NativeViewPointerInput::PageOnly, ctrl, true, &[PAGE]),
        ("the view's", NativeViewPointerInput::ViewOnly, plain, true, &[VIEW]),
        ("the view's, though it does nothing by it", NativeViewPointerInput::ViewOnly, plain, false, &[VIEW]),
        ("with Ctrl, what is under the pointer zooms", shared, ctrl, true, &[VIEW]),
        ("the view has no zoom: the page hears it too, each once", shared, ctrl, false, &[VIEW, PAGE]),
    ];
    for (name, policy, modifiers, uses, heard) in rows {
        let (log, kind) = match uses {
            true => (scroll::<USES_INPUT>(policy, modifiers, cx), "uses1"),
            false => (scroll::<CONTROL>(policy, modifiers, cx), "control1"),
        };
        let heard: Vec<_> = heard
            .iter()
            .map(|who| match *who {
                VIEW => format!("{kind} {VIEW}"),
                page => page.to_owned(),
            })
            .collect();
        assert_eq!(log, heard, "{name}");
    }
}

/// A view at 0 under `policy`, with nothing logged yet.
fn view_under<const KIND: usize>(
    policy: NativeViewPointerInput,
    cx: &mut TestAppContext,
) -> (Entity<Page<KIND>>, World, &mut VisualTestContext) {
    let (page, world, cx) = open::<KIND>(&[("a", VISIBLE)], cx);
    page.update(cx, |page, cx| {
        page.pointer_input = Some(policy);
        cx.notify();
    });
    cx.run_until_parked();
    world.take_log();
    (page, world, cx)
}

fn scroll<const KIND: usize>(
    policy: NativeViewPointerInput,
    modifiers: Modifiers,
    cx: &mut TestAppContext,
) -> Vec<String> {
    let (_, world, cx) = view_under::<KIND>(policy, cx);
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-20.))),
        modifiers,
        ..Default::default()
    });
    world.take_log()
}

fn press<const KIND: usize>(
    policy: NativeViewPointerInput,
    cx: &mut TestAppContext,
) -> Vec<String> {
    let (_, world, cx) = view_under::<KIND>(policy, cx);
    let none = Modifiers::none();
    cx.simulate_mouse_down(point(px(10.), px(10.)), MouseButton::Left, none);
    cx.simulate_mouse_up(point(px(10.), px(300.)), MouseButton::Left, none);
    world.take_log()
}

/// A press belongs to the policy that started it: when the view stops hearing the pointer, the press ends at once,
/// before the platform's next event. It is not left dangling for a page that now sees the pointer.
#[parallax::gpui::test]
fn a_press_ends_when_the_view_stops_hearing_the_pointer(cx: &mut TestAppContext) {
    let shared = NativeViewPointerInput::SharedWithPage {
        drags_kept_by_view: DragAxes::default(),
    };
    let (page, world, cx) = view_under::<CONTROL>(shared, cx);
    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    page.update(cx, |page, cx| {
        page.pointer_input = Some(NativeViewPointerInput::PageOnly);
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_mouse_up(
        point(px(10.), px(300.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(
        world.take_log(),
        [
            "control1 down (10px, 10px)",
            "page down",
            "control1 up (10px, 10px)",
        ]
    );
    assert_eq!(world.take_exits(), ["control1 exited (10px, 10px)"]);
}

/// A view that followed a press hears every release, but leaves only once the last button is up: a mouse's capture
/// lasts until its last button, not its first.
#[parallax::gpui::test]
fn a_press_follows_every_button_until_the_last(cx: &mut TestAppContext) {
    let shared = NativeViewPointerInput::SharedWithPage {
        drags_kept_by_view: DragAxes::default(),
    };
    let (_, world, cx) = view_under::<CONTROL>(shared, cx);
    let (inside, outside) = (point(px(10.), px(10.)), point(px(10.), px(300.)));
    cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_down(inside, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    assert_eq!(
        world.take_log(),
        [
            "control1 down (10px, 10px)",
            "page down",
            "control1 down (10px, 10px)",
            "control1 up (10px, 300px)",
        ],
        "one button is still down: no leave yet"
    );
    assert_eq!(world.take_exits(), [] as [&str; 0]);
    cx.simulate_mouse_up(outside, MouseButton::Right, Modifiers::none());
    assert_eq!(world.take_log(), ["control1 up (10px, 300px)"]);
    assert_eq!(world.take_exits(), ["control1 exited (10px, 300px)"]);
}

/// A release for a button the view is not holding changes nothing: the platform may repeat one, and a second leave
/// would reset a state the view is not in.
#[parallax::gpui::test]
fn a_repeated_release_is_heard_once(cx: &mut TestAppContext) {
    let shared = NativeViewPointerInput::SharedWithPage {
        drags_kept_by_view: DragAxes::default(),
    };
    let (_, world, cx) = view_under::<CONTROL>(shared, cx);
    let (inside, outside) = (point(px(10.), px(10.)), point(px(10.), px(300.)));
    cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    assert_eq!(
        world.take_log(),
        [
            "control1 down (10px, 10px)",
            "page down",
            "control1 up (10px, 300px)",
        ]
    );
    assert_eq!(world.take_exits(), ["control1 exited (10px, 300px)"]);
}
