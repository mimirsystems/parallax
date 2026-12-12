//! gpui-base's tooltip tests (named after the source test), with gpui-base's `disabled_provider_…` row replaced by
//! the pointer rule (a tap never shows a tooltip, a long press does), plus keyboard focus, Escape and the
//! accessibility tree, on GPUI's test platform.

use std::{cell::Cell, time::Duration};

use gpui::{
    AppContext as _, Context, FocusHandle, Modifiers, Point, Render, TestAppContext, TouchEvent,
    TouchId, VisualTestContext, accesskit::Role as A11yRole, point, px, size,
};

use super::*;
use crate::{
    Button,
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Two triggers: "a" (a plain element, placement from the harness) and "b" (a focusable button, below).
struct Content {
    placement: std::rc::Rc<Cell<Placement>>,
    b: FocusHandle,
}

impl Render for Content {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(100.))
            .pt(px(200.))
            .pl(px(200.))
            .child(
                Tooltip::new("tip-a", "Alpha")
                    .placement(self.placement.get())
                    .trigger(div().id("a").debug_selector(|| "a".into()).size(px(40.))),
            )
            .child(
                Tooltip::new("tip-b", "Beta")
                    .accessibility_id("tip-b")
                    .placement(Placement::Bottom)
                    .trigger(
                        Button::new("b")
                            .debug_selector(|| "b".into())
                            .track_focus(&self.b)
                            .accessibility_label("Bold")
                            .child("B"),
                    ),
            )
            .child(Button::new("c").child("C"))
    }
}

fn harness(
    cx: &mut TestAppContext,
) -> (
    &mut VisualTestContext,
    std::rc::Rc<Cell<Placement>>,
    FocusHandle,
) {
    cx.update(init_with_theme);
    let placement = std::rc::Rc::new(Cell::new(Placement::Top));
    let b = cx.update(|cx| cx.focus_handle());
    let (_, cx) = cx.add_window_view({
        let (placement, b) = (placement.clone(), b.clone());
        move |window, cx| {
            let content = cx.new(|_| Content { placement, b });
            Root::new(content, window, cx)
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    // Focus events reach an active window only.
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (cx, placement, b)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    draw(cx);
}

fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
    cx.debug_bounds(selector).expect(selector).center()
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    draw(cx);
}

fn shown(cx: &mut VisualTestContext) -> Option<SharedString> {
    cx.update(|window, cx| {
        Root::read(window, cx)
            .ok()
            .and_then(|root| root.plugin::<TooltipLayer>())
            .and_then(|layer| layer.read(cx).shown_text(cx))
    })
}

/// gpui-base `request_offset_reaches_popup_layout_and_preserves_edge_placement`: the tooltip sits the theme's
/// overlay offset from its trigger on the side asked for.
#[gpui::test]
fn request_offset_reaches_popup_layout_and_preserves_edge_placement(cx: &mut TestAppContext) {
    let (cx, placement, _) = harness(cx);
    let offset = cx.update(|_, cx| cx.theme().size.overlay_offset);
    for side in [
        Placement::Top,
        Placement::Bottom,
        Placement::Left,
        Placement::Right,
    ] {
        placement.set(side);
        hover(cx, point(px(5.), px(5.)));
        wait(cx, 1000);
        let a = cx.debug_bounds("a").expect("a");
        hover(cx, a.center());
        wait(cx, 600);
        let tip = cx.debug_bounds("tooltip").expect("shown");
        let gap = match side {
            Placement::Top => a.top() - tip.bottom(),
            Placement::Bottom => tip.top() - a.bottom(),
            Placement::Left => a.left() - tip.right(),
            Placement::Right => tip.left() - a.right(),
        };
        assert_eq!(gap, offset, "{side:?}");
    }
}

/// gpui-base `show_delay_follows_defaults_and_request_override`: the theme's show delay.
#[gpui::test]
fn show_delay_follows_the_theme(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx);
    let delay = cx.update(|_, cx| cx.theme().motion.tooltip_show_delay);
    let a = center(cx, "a");
    hover(cx, a);
    wait(cx, delay.as_millis() as u64 - 1);
    assert_eq!(shown(cx), None, "not before the delay");
    wait(cx, 1);
    assert_eq!(shown(cx).as_deref(), Some("Alpha"));
}

/// gpui-base `provider_owns_grace_switch_and_dismiss`: leaving keeps the tooltip for the grace period, a trigger
/// entered meanwhile switches at once, Escape and a press hide it.
#[gpui::test]
fn provider_owns_grace_switch_and_dismiss(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx);
    let (a, b) = (center(cx, "a"), center(cx, "b"));
    hover(cx, a);
    wait(cx, 500);
    assert_eq!(shown(cx).as_deref(), Some("Alpha"));
    hover(cx, point(px(5.), px(5.)));
    wait(cx, 100);
    assert_eq!(
        shown(cx).as_deref(),
        Some("Alpha"),
        "lingers in the grace period"
    );
    hover(cx, b);
    assert_eq!(shown(cx).as_deref(), Some("Beta"), "switches at once");
    hover(cx, point(px(5.), px(5.)));
    wait(cx, 300);
    assert_eq!(shown(cx), None, "gone after the grace period");

    hover(cx, a);
    wait(cx, 500);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(shown(cx), None, "Escape hides it");

    hover(cx, b);
    wait(cx, 500);
    cx.simulate_click(b, Modifiers::default());
    draw(cx);
    wait(cx, 600);
    assert_eq!(shown(cx), None, "a press hides it until the pointer leaves");
}

#[test]
fn tooltip_priority_exceeds_popup_layer() {
    const { assert!(TOOLTIP_PRIORITY > crate::POPUP_PRIORITY) };
    const { assert!(crate::POPUP_PRIORITY > crate::DIALOG_PRIORITY) };
}

fn touch(cx: &mut VisualTestContext, phase: TouchPhase, at: Point<Pixels>) {
    cx.simulate_event(TouchEvent::new(TouchId(5), phase, at));
    draw(cx);
}

/// Replaces gpui-base `disabled_provider_ignores_delayed_and_immediate_requests` (tooltips off on iOS and Android):
/// the pointer decides. A tap never shows one, however long the finger rests after; a long press shows it at once
/// and it stays `tooltip_touch_duration` after the lift.
#[gpui::test]
fn touch_shows_a_tooltip_only_on_long_press(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx);
    let a = center(cx, "a");
    tap(cx, a);
    wait(cx, 2000);
    assert_eq!(shown(cx), None, "a tap");

    touch(cx, TouchPhase::Started, a);
    wait(cx, 600);
    assert_eq!(shown(cx).as_deref(), Some("Alpha"), "a long press");
    touch(cx, TouchPhase::Ended, a);
    let stays = cx.update(|_, cx| cx.theme().motion.tooltip_touch_duration);
    wait(cx, stays.as_millis() as u64 - 100);
    assert_eq!(shown(cx).as_deref(), Some("Alpha"), "stays after the lift");
    wait(cx, 200);
    assert_eq!(shown(cx), None);
}

/// A covering surface takes the long press: the tooltip under it does not show through (window-level long-press
/// listeners otherwise see every press inside their bounds).
#[gpui::test]
fn a_covering_surface_takes_the_long_press(cx: &mut TestAppContext) {
    struct Covered;
    impl Render for Covered {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let at = point(px(100.), px(100.));
            div()
                .size_full()
                .child(
                    div()
                        .absolute()
                        .left(at.x)
                        .top(at.y)
                        .w(px(40.))
                        .h(px(40.))
                        .child(
                            Tooltip::new("tip", "Alpha")
                                .trigger(div().id("a").debug_selector(|| "a".into()).size(px(40.))),
                        ),
                )
                .child(
                    div()
                        .id("cover")
                        .occlude()
                        .absolute()
                        .left(at.x)
                        .top(at.y)
                        .w(px(40.))
                        .h(px(40.)),
                )
        }
    }

    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(|_| Covered);
        Root::new(content, window, cx)
    });
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let at = point(px(120.), px(120.));
    touch(cx, TouchPhase::Started, at);
    wait(cx, 600);
    assert_eq!(shown(cx), None, "the cover takes the long press");
    touch(cx, TouchPhase::Ended, at);
}

/// WAI-ARIA tooltip: keyboard focus shows it after the delay, focus leaving hides it; a click's focus does not.
#[gpui::test]
fn keyboard_focus_shows_the_tooltip(cx: &mut TestAppContext) {
    let (cx, _, b_focus) = harness(cx);
    let b = center(cx, "b");
    cx.simulate_click(b, Modifiers::default());
    hover(cx, point(px(5.), px(5.)));
    wait(cx, 1000);
    assert_eq!(shown(cx), None, "a click's focus");
    cx.update(|window, _| assert!(b_focus.is_focused(window)));

    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    cx.simulate_keystrokes("tab");
    draw(cx);
    cx.update(|window, _| assert!(b_focus.is_focused(window), "tabbed back"));
    wait(cx, 500);
    assert_eq!(shown(cx).as_deref(), Some("Beta"), "keyboard focus");
    cx.simulate_keystrokes("tab");
    draw(cx);
    wait(cx, 400);
    assert_eq!(shown(cx), None, "focus left");
}

/// Screen readers: the trigger is described by the tooltip's text; the tooltip itself is a `Tooltip` node.
#[gpui::test]
fn the_trigger_is_described_by_its_tooltip(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx);
    cx.simulate_a11y_activation();
    let b = center(cx, "b");
    hover(cx, b);
    wait(cx, 500);
    draw(cx);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let bold = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Bold"))
        .map(|(_, node)| node.description().map(str::to_owned))
        .expect("the trigger");
    assert_eq!(bold.as_deref(), Some("Beta"));
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::Tooltip
                && node.label() == Some("Beta")
                && node.author_id() == Some("tip-b")),
        "the tooltip node"
    );
}

type Build = fn(Tooltip) -> Tooltip;

/// One 40 px trigger at (`left`, 200) with a tooltip below it, built by `build`; `mounted: false` removes it.
struct Single {
    text: &'static str,
    mounted: bool,
    left: f32,
    build: Build,
}

impl Render for Single {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // A flex row, so the box around the trigger hugs it.
        div()
            .size_full()
            .flex()
            .items_start()
            .pt(px(200.))
            .pl(px(self.left))
            .when(self.mounted, |this| {
                this.child(
                    (self.build)(Tooltip::new("tip", self.text).placement(Placement::Bottom))
                        .trigger(div().id("t").debug_selector(|| "t".into()).size(px(40.))),
                )
            })
    }
}

fn single<'a>(
    cx: &'a mut TestAppContext,
    text: &'static str,
    build: Build,
) -> (Entity<Single>, &'a mut VisualTestContext) {
    cx.update(init_with_theme);
    let single = std::rc::Rc::new(Cell::new(None));
    let (_, cx) = cx.add_window_view({
        let single = single.clone();
        move |window, cx| {
            let content = cx.new(|_| Single {
                text,
                mounted: true,
                left: 200.,
                build,
            });
            single.set(Some(content.clone()));
            Root::new(content, window, cx)
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    draw(cx);
    (single.take().expect("built"), cx)
}

/// Hovers the trigger until its tooltip shows.
fn show_single(cx: &mut VisualTestContext) {
    let at = center(cx, "t");
    hover(cx, at);
    wait(cx, 600);
}

/// gpui-kit component `long_text_wraps_within_max_width`: a long tooltip is `size.tooltip_max_width` wide and wraps
/// onto several lines, so the window clamp can keep it inside; a part style changes the width.
#[gpui::test]
fn long_text_wraps_within_max_width(cx: &mut TestAppContext) {
    const LONG: &str =
        "Band AD_WBGT_20240621T00-20240621T23 - WBGT [time=477499] with a few more words";
    let tip = |cx: &mut TestAppContext, text, build| {
        let (_, cx) = single(cx, text, build);
        show_single(cx);
        cx.debug_bounds("tooltip").expect("shown").size
    };
    let line = tip(cx, "tip", |t| t);
    let long = tip(cx, LONG, |t| t);
    assert_eq!(long.width, px(200.));
    assert!(long.height > line.height * 2., "{long:?} vs {line:?}");
    let narrow = tip(cx, LONG, |t| {
        t.part(TooltipPart::Surface, |s| s.max_w(px(120.)))
    });
    assert_eq!(narrow.width, px(120.), "a part style wins over the theme");
}

/// gpui-kit component's "surviving trigger" rule: a trigger removed while its tooltip shows takes the tooltip with it
/// (it used to stay up for good, waiting for a leave that never came).
#[gpui::test]
fn a_tooltip_goes_with_its_removed_trigger(cx: &mut TestAppContext) {
    let (view, cx) = single(cx, "Alpha", |t| t);
    show_single(cx);
    assert_eq!(shown(cx).as_deref(), Some("Alpha"));
    view.update(cx, |single, cx| {
        single.mounted = false;
        cx.notify();
    });
    draw(cx);
    draw(cx);
    assert_eq!(shown(cx), None);
    assert!(cx.debug_bounds("tooltip").is_none());
}

/// The tooltip follows its trigger's bounds each frame (it used to stay where the trigger was when it showed).
#[gpui::test]
fn a_tooltip_follows_its_moving_trigger(cx: &mut TestAppContext) {
    let (view, cx) = single(cx, "Alpha", |t| t);
    show_single(cx);
    for left in [300., 120.] {
        view.update(cx, |single, cx| {
            single.left = left;
            cx.notify();
        });
        draw(cx);
        let (trigger, tip) = (
            cx.debug_bounds("t").expect("t"),
            cx.debug_bounds("tooltip").expect("still shown"),
        );
        // Within the positioner's whole-pixel rounding.
        let off = (tip.center().x - trigger.center().x).abs();
        assert!(off < px(1.), "trigger at {left}: {off:?} off centre");
    }
}

/// WCAG 1.4.13 "hoverable" (Radix's hoverable content): the pointer can move from the trigger onto the tooltip and
/// it stays; leaving the tooltip hides it after the grace period.
#[gpui::test]
fn a_hovered_tooltip_stays(cx: &mut TestAppContext) {
    let (_, cx) = single(cx, "Alpha", |t| t);
    show_single(cx);
    let tip = center(cx, "tooltip");
    hover(cx, tip);
    wait(cx, 1000);
    assert_eq!(shown(cx).as_deref(), Some("Alpha"), "hovered: it stays");
    hover(cx, point(px(5.), px(5.)));
    wait(cx, 400);
    assert_eq!(shown(cx), None, "left: gone after the grace period");
}

/// gpui-kit's `show_delay` per trigger (Flutter's `waitDuration`): (delay, shown at 100 ms, shown at 600 ms).
#[gpui::test]
fn a_trigger_sets_its_own_show_delay(cx: &mut TestAppContext) {
    let rows: [(Build, bool); 2] = [
        (|t| t, false),
        (|t| t.show_delay(Duration::from_millis(50)), true),
    ];
    for (build, early) in rows {
        let (_, cx) = single(cx, "Alpha", build);
        let at = center(cx, "t");
        hover(cx, at);
        wait(cx, 100);
        assert_eq!(shown(cx).is_some(), early);
        wait(cx, 500);
        assert!(shown(cx).is_some());
    }
}

/// The styling contract's root style and motion override: the box around the trigger takes GPUI styles (the trigger
/// and its tooltip move with it), and the fade in runs the app's transition.
#[gpui::test]
fn root_style_and_motion_override_take_effect(cx: &mut TestAppContext) {
    let (_, cx) = single(cx, "Alpha", |t| t.mt(px(50.)));
    show_single(cx);
    let (trigger, tip) = (
        cx.debug_bounds("t").expect("t"),
        cx.debug_bounds("tooltip").expect("shown"),
    );
    assert_eq!(trigger.top(), px(250.));
    assert!(tip.top() > trigger.bottom());

    let rows: [(Build, bool); 2] = [
        (|t| t, false),
        (
            |t| {
                t.motion(|m| {
                    m.open(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (build, animating) in rows {
        let (_, cx) = single(cx, "Alpha", build);
        show_single(cx);
        wait(cx, 300);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        draw(cx);
        let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(frames > 0, animating);
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.tooltip` takes effect, and the app's own row
/// beats it. (name, build, the tooltip's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, gpui::Pixels); 2] = [
        ("the sheet's row", |t| t, px(150.)),
        (
            "the app's row beats it",
            |t| t.part(TooltipPart::Surface, |s| s.w(px(180.))),
            px(180.),
        ),
    ];
    for (name, build, width) in rows {
        let (_, cx) = single(cx, "Alpha", build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            tooltip: s.tooltip.part(TooltipPart::Surface, |s| s.w(px(150.))),
            ..s
        });
        show_single(cx);
        let tip = cx.debug_bounds("tooltip").expect("shown");
        assert_eq!(tip.size.width, width, "{name}");
    }
}
