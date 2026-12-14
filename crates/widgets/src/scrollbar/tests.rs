//! The scrollbar's geometry and show rules as tables, and its track, thumb and modes on GPUI's test platform.

use std::time::Duration;

use gpui::{
    Context, Modifiers, MouseButton, Render, ScrollHandle, TestAppContext, TouchPhase,
    VisualTestContext, point, px, size,
};

use super::*;
use crate::{
    button::tests::touch,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// gpui-kit's `full_track_thumb_does_not_reset_the_scroll_offset` and
/// `thumb_geometry_maps_content_viewport_to_padded_track`.
#[test]
fn thumb_geometry_maps_content_to_the_track() {
    let full = ThumbGeometry::new(px(20.), px(40.), px(40.), px(500.), px(0.), px(4.), px(64.));
    assert_eq!(
        full.offset(px(50.), px(8.)),
        px(0.),
        "a thumb filling the track does not move"
    );

    let geometry = ThumbGeometry::new(px(20.), px(96.), px(80.), px(160.), px(0.), px(0.), px(0.));
    assert_eq!(
        (geometry.length, geometry.travel, geometry.extent),
        (px(48.), px(48.), px(80.))
    );
    assert_eq!(geometry.offset(px(68.), px(0.)), px(-80.));

    let barely = ThumbGeometry::new(px(20.), px(96.), px(80.), px(85.), px(0.), px(0.), px(0.));
    assert_eq!(barely.extent, px(5.));
    assert_eq!(barely.offset(px(20.) + barely.travel, px(0.)), px(-5.));
}

/// The least thumb length wins over the content ratio; nothing to scroll means no bar.
#[test]
fn bar_geometry_keeps_the_least_thumb_and_needs_overflow() {
    let viewport = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));
    // (name, content height, thumb length)
    let rows = [
        ("long content: the least thumb", 10_000., Some(px(48.))),
        ("twice the viewport: half the track", 200., Some(px(50.))),
        ("no overflow: no bar", 100., None),
    ];
    for (name, content, length) in rows {
        let geometry = bar_geometry(
            Axis::Vertical,
            viewport,
            size(px(100.), px(content)),
            px(16.),
            false,
            px(48.),
            px(0.),
        );
        assert_eq!(geometry.map(|geometry| geometry.length), length, "{name}");
    }
}

/// A track click pages toward it by 90 % of the viewport, clamped to the content.
#[test]
fn a_track_click_pages_toward_it() {
    // (name, offset, thumb start, click, page result)
    let rows = [
        ("below the thumb", 0., 0., 80., -90.),
        ("above the thumb", -200., 40., 10., -110.),
        ("clamped at the end", -350., 70., 99., -400.),
        ("clamped at the start", -50., 10., 2., 0.),
    ];
    for (name, offset, start, click, to) in rows {
        assert_eq!(
            page_toward(px(offset), px(start), px(click), px(100.), px(400.)),
            px(to),
            "{name}"
        );
    }
}

/// Pointer type → mode, and when each mode shows.
#[test]
fn modes_by_pointer_and_visibility() {
    assert_eq!(ScrollbarMode::for_pointer(true), ScrollbarMode::Scrolling);
    assert_eq!(ScrollbarMode::for_pointer(false), ScrollbarMode::Always);
    let now = Instant::now() + Duration::from_secs(10);
    let idle = Duration::from_secs(2);
    let recent = Some(now - Duration::from_secs(1));
    let old = Some(now - Duration::from_secs(3));
    // (name, mode, hovered, dragging, last scroll, visible)
    let rows = [
        ("always", ScrollbarMode::Always, false, false, None, true),
        (
            "scrolling, idle",
            ScrollbarMode::Scrolling,
            false,
            false,
            old,
            false,
        ),
        (
            "scrolling, just scrolled",
            ScrollbarMode::Scrolling,
            false,
            false,
            recent,
            true,
        ),
        (
            "scrolling, hovered only",
            ScrollbarMode::Scrolling,
            true,
            false,
            None,
            false,
        ),
        (
            "scrolling, dragged",
            ScrollbarMode::Scrolling,
            false,
            true,
            old,
            true,
        ),
        (
            "hover, hovered",
            ScrollbarMode::Hover,
            true,
            false,
            None,
            true,
        ),
        (
            "hover, away",
            ScrollbarMode::Hover,
            false,
            false,
            None,
            false,
        ),
    ];
    for (name, mode, hovered, dragging, last, visible) in rows {
        assert_eq!(
            wants_visible(mode, hovered, dragging, last, idle, now),
            visible,
            "{name}"
        );
    }
}

/// A 100 × 100 scroll view of 500 px content with a scrollbar.
struct Harness {
    handle: ScrollHandle,
    mode: ScrollbarMode,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size(px(100.))
            .child(
                div()
                    .id("scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.handle)
                    .child(div().w_full().h(px(500.))),
            )
            .child(Scrollbar::new("bar", &self.handle).mode(self.mode))
    }
}

fn open(
    cx: &mut TestAppContext,
    mode: ScrollbarMode,
    rtl: bool,
) -> (&mut VisualTestContext, ScrollHandle) {
    cx.update(init_with_theme);
    if rtl {
        cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    }
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| Harness { handle, mode }
    });
    draw(cx);
    draw(cx);
    (cx, handle)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn frames(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms / 16 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        draw(cx);
    }
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::default());
    draw(cx);
}

/// A track click pages; the vertical bar is on the left in right-to-left layouts.
#[gpui::test]
fn the_track_pages_on_its_side(cx: &mut TestAppContext) {
    // (name, rtl, click x, offset after)
    let rows = [
        ("ltr: the right edge", false, 95., -90.),
        ("ltr: not the left edge", false, 5., 0.),
        ("rtl: the left edge", true, 5., -90.),
        ("rtl: not the right edge", true, 95., 0.),
    ];
    for (name, rtl, x, after) in rows {
        let (cx, handle) = open(cx, ScrollbarMode::Always, rtl);
        click(cx, x, 80.);
        assert_eq!(handle.offset().y, px(after), "{name}");
    }
}

/// Dragging the thumb, by mouse and by finger, moves the content by the thumb's travel (48 px thumb, 52 px travel,
/// 400 px to scroll: half the travel is half the content).
#[gpui::test]
fn dragging_the_thumb_scrolls(cx: &mut TestAppContext) {
    for by_touch in [false, true] {
        let (cx, handle) = open(cx, ScrollbarMode::Always, false);
        let (from, to) = (point(px(95.), px(10.)), point(px(95.), px(36.)));
        match by_touch {
            false => {
                cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
                draw(cx);
                cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
                cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
            }
            true => {
                touch(cx, TouchPhase::Started, from);
                draw(cx);
                touch(cx, TouchPhase::Moved, to);
                touch(cx, TouchPhase::Ended, to);
            }
        }
        draw(cx);
        assert_eq!(handle.offset().y, px(-200.), "by touch {by_touch}");
    }
}

/// A finger on the track pages toward the press, as a mouse click does; only the thumb starts a drag.
#[gpui::test]
fn a_touch_on_the_track_pages(cx: &mut TestAppContext) {
    let (cx, handle) = open(cx, ScrollbarMode::Always, false);
    let at = point(px(95.), px(80.));
    touch(cx, TouchPhase::Started, at);
    touch(cx, TouchPhase::Ended, at);
    draw(cx);
    assert_eq!(handle.offset().y, px(-90.), "a track touch pages");
}

/// An auto-hiding bar ignores the pointer until the content scrolls, then fades after the idle time.
#[gpui::test]
fn a_scrolling_bar_shows_after_a_scroll_then_hides(cx: &mut TestAppContext) {
    let (cx, handle) = open(cx, ScrollbarMode::Scrolling, false);
    click(cx, 95., 80.);
    assert_eq!(
        handle.offset().y,
        px(0.),
        "hidden: the click goes to the content"
    );
    handle.set_offset(point(px(0.), px(-10.)));
    draw(cx);
    frames(cx, 400);
    click(cx, 95., 90.);
    assert_eq!(
        handle.offset().y,
        px(-100.),
        "shown after a scroll: the track pages"
    );
    frames(cx, 3_000);
    click(cx, 95., 90.);
    assert_eq!(
        handle.offset().y,
        px(-100.),
        "hidden again after the idle time"
    );
}

/// Screen readers never see the bar: the scroll view's node is the scrollable one.
#[gpui::test]
fn the_bar_is_hidden_from_screen_readers(cx: &mut TestAppContext) {
    let (cx, _) = open(cx, ScrollbarMode::Always, false);
    cx.simulate_a11y_activation();
    draw(cx);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let roles: Vec<_> = update.nodes.iter().map(|(_, node)| node.role()).collect();
    assert!(!roles.contains(&gpui::Role::ScrollBar), "{roles:?}");
}

/// The fade-out is the bar's `hide` transition: a 2 s one still shows (and takes clicks) 1 s into the fade.
#[gpui::test]
fn a_hide_motion_override_takes_effect(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| SlowHide { handle }
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-10.)));
    draw(cx);
    frames(cx, 3_000);
    click(cx, 95., 90.);
    assert_eq!(
        handle.offset().y,
        px(-100.),
        "still fading 1 s after the idle time"
    );
}

struct SlowHide {
    handle: ScrollHandle,
}

impl Render for SlowHide {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let slow =
            parallax_motion::Timing::new(Duration::from_secs(2), parallax_motion::Curves::LINEAR);
        div()
            .relative()
            .size(px(100.))
            .child(
                div()
                    .id("scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.handle)
                    .child(div().w_full().h(px(500.))),
            )
            .child(
                Scrollbar::new("bar", &self.handle)
                    .mode(ScrollbarMode::Scrolling)
                    .motion(move |motion| motion.hide(slow.clone())),
            )
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.scrollbar` takes effect, and the app's own row
/// beats it. (name, the app's row, the thumb's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    struct Sheeted {
        handle: ScrollHandle,
        own: bool,
    }
    impl Render for Sheeted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .size(px(100.))
                .child(
                    div()
                        .id("scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.handle)
                        .child(div().w_full().h(px(500.))),
                )
                .child(
                    Scrollbar::new("bar", &self.handle)
                        .mode(ScrollbarMode::Always)
                        .when(self.own, |bar| {
                            bar.part(ScrollbarPart::Thumb, |s| s.w(px(12.)))
                        }),
                )
        }
    }
    let rows = [
        ("the sheet's row", false, px(8.)),
        ("the app's row beats it", true, px(12.)),
    ];
    for (name, own, width) in rows {
        cx.update(init_with_theme);
        let handle = ScrollHandle::new();
        let (_, cx) = cx.add_window_view(move |_, _| Sheeted { handle, own });
        draw(cx);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            scrollbar: s.scrollbar.part(ScrollbarPart::Thumb, |s| s.w(px(8.))),
            ..s
        });
        let thumb = cx.debug_bounds("scrollbar-thumb").expect("the thumb");
        assert_eq!(thumb.size.width, width, "{name}");
    }
}

/// G28: a click on an arrow scrolls one line toward its end, clamped. (name, offset, toward start, extent, offset after)
#[test]
fn an_arrow_click_scrolls_a_line() {
    let rows = [
        ("down from the top", 0., false, 400., -40.),
        ("up from the top stays", 0., true, 400., 0.),
        ("up from 100", -100., true, 400., -60.),
        ("down clamps at the end", -380., false, 400., -400.),
        ("up clamps at the start", -20., true, 400., 0.),
    ];
    for (name, offset, toward_start, extent, after) in rows {
        let got = line_toward(px(offset), toward_start, px(extent));
        assert_eq!(got, px(after), "{name}");
    }
}

/// G28: the arrow parts. The default look has no arrows; with `parts.scrollbar_arrows` they show while the pointer is
/// over the view, take their part style, and a click scrolls a line. (name, arrow size, hovered, start arrow height)
#[gpui::test]
fn arrows_show_on_hover_and_take_their_part_style(cx: &mut TestAppContext) {
    struct Arrowed(ScrollHandle);
    impl Render for Arrowed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .size(px(100.))
                .child(
                    div()
                        .id("scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.0)
                        .child(div().w_full().h(px(500.))),
                )
                .child(
                    Scrollbar::new("bar", &self.0)
                        .mode(ScrollbarMode::Always)
                        .part(ScrollbarPart::ArrowStart, |s| s.w(px(10.))),
                )
        }
    }
    let rows = [
        ("default: none", 0., true, None),
        ("size, not hovered", 16., false, None),
        (
            "size, hovered; the app's width wins",
            16.,
            true,
            Some((16., 10.)),
        ),
    ];
    for (name, arrow, hovered, drawn) in rows {
        cx.update(init_with_theme);
        cx.update(|cx| {
            let mut theme = cx.theme().clone();
            theme.parts.scrollbar_arrows.size = px(arrow);
            theme.set(cx);
        });
        let handle = ScrollHandle::new();
        let (_, cx) = cx.add_window_view({
            let handle = handle.clone();
            move |_, _| Arrowed(handle)
        });
        draw(cx);
        if hovered {
            cx.simulate_mouse_move(point(px(50.), px(50.)), None, Modifiers::default());
        }
        draw(cx);
        draw(cx);
        let start = cx
            .debug_bounds("scrollbar-arrow-true")
            .map(|b| (f32::from(b.size.height), f32::from(b.size.width)));
        assert_eq!(start, drawn, "{name}");
        if drawn.is_some() {
            click(cx, 95., 92.);
            assert_eq!(
                handle.offset().y,
                px(-40.),
                "{name}: the end arrow scrolls a line"
            );
        }
    }
}
