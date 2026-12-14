//! Segmented control: radio group keyboard (APG), clicks and taps, the thumb dragged across segments by mouse and
//! finger (iOS), the accessibility tree and the styling contract.

use std::{cell::RefCell, rc::Rc, time::Duration};

use a11y_table::Tree;
use gpui::{
    Context, Modifiers, MouseButton, Render, TestAppContext, TouchPhase, VisualTestContext,
    accesskit::{Action, Role as AxRole},
    point, px,
};

use super::*;

/// How a test row builds the widget.
type Build = fn(SegmentedControl) -> SegmentedControl;
use crate::{
    button::tests::{press, tap, touch},
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Four segments, the third disabled; the app keeps the selection.
struct Harness {
    selected: Option<usize>,
    build: fn(SegmentedControl) -> SegmentedControl,
    changes: Rc<RefCell<Vec<usize>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let changes = self.changes.clone();
        div().w(px(400.)).flex().flex_col().child((self.build)(
            SegmentedControl::new("s")
                .accessibility_id("s")
                .accessibility_label("View")
                .selected(self.selected)
                .segments(
                    ["Day", "Week", "Month", "Year"]
                        .map(|label| SegmentItem::new(label).disabled(label == "Month")),
                )
                .on_change(move |ix, _, cx| {
                    changes.borrow_mut().push(ix);
                    view.update(cx, |this, cx| {
                        this.selected = Some(ix);
                        cx.notify();
                    });
                }),
        ))
    }
}

fn open(
    cx: &mut TestAppContext,
    selected: Option<usize>,
    build: fn(SegmentedControl) -> SegmentedControl,
) -> (&mut VisualTestContext, Rc<RefCell<Vec<usize>>>) {
    cx.update(init_with_theme);
    let changes: Rc<RefCell<Vec<usize>>> = Rc::default();
    let (_, cx) = cx.add_window_view({
        let changes = changes.clone();
        move |_, _| Harness {
            selected,
            build,
            changes,
        }
    });
    cx.simulate_a11y_activation();
    settle(cx);
    (cx, changes)
}

/// APG radio group keys: (name, right to left, selected, keys after Tab enters, focused, requests).
#[gpui::test]
fn every_arrow_moves_and_selects(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        bool,
        usize,
        &'static [&'static str],
        &'static str,
        &'static [usize],
    );
    let rows: [Row; 7] = [
        (
            "tab enters on the selected segment",
            false,
            1,
            &[],
            "s-segment-1",
            &[],
        ),
        (
            "right selects the next",
            false,
            0,
            &["right"],
            "s-segment-1",
            &[1],
        ),
        (
            "down selects the next too",
            false,
            0,
            &["down"],
            "s-segment-1",
            &[1],
        ),
        (
            "the disabled segment is skipped",
            false,
            1,
            &["right"],
            "s-segment-3",
            &[3],
        ),
        ("up wraps", false, 0, &["up"], "s-segment-3", &[3]),
        (
            "home and end",
            false,
            1,
            &["end", "home"],
            "s-segment-0",
            &[3, 0],
        ),
        (
            "right to left: left is next",
            true,
            0,
            &["left"],
            "s-segment-1",
            &[1],
        ),
    ];
    for (name, rtl, selected, keys, focused, expected) in rows {
        let (cx, seen) = open(cx, Some(selected), |s| s);
        let direction = if rtl {
            crate::LayoutDirection::Rtl
        } else {
            crate::LayoutDirection::Ltr
        };
        cx.update(|_, cx| direction.set_global(cx));
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
        for key in keys {
            press(cx, key);
        }
        settle(cx);
        assert_eq!(Tree::last(cx).focused(), Some(focused), "{name}");
        assert_eq!(seen.borrow().as_slice(), expected, "{name}");
    }
    cx.update(|cx| crate::LayoutDirection::Ltr.set_global(cx));
}

/// Right to left mirrors the segments: the first sits at the right (UIKit).
#[gpui::test]
fn right_to_left_mirrors_the_segments(cx: &mut TestAppContext) {
    let (cx, _) = open(cx, Some(0), |s| s);
    cx.update(|_, cx| crate::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    let tree = Tree::last(cx);
    assert!(tree.bounds("s-segment-0").left() > tree.bounds("s-segment-1").left());
    cx.update(|_, cx| crate::LayoutDirection::Ltr.set_global(cx));
}

/// Clicks and taps: (name, finger, segment, requests).
#[gpui::test]
fn a_click_or_tap_selects(cx: &mut TestAppContext) {
    let rows: [(&str, bool, &str, &[usize]); 4] = [
        ("click", false, "s-segment-3", &[3]),
        ("tap", true, "s-segment-1", &[1]),
        (
            "the disabled segment ignores a click",
            false,
            "s-segment-2",
            &[],
        ),
        (
            "the selected segment asks nothing",
            true,
            "s-segment-0",
            &[],
        ),
    ];
    for (name, finger, segment, expected) in rows {
        let (cx, seen) = open(cx, Some(0), |s| s);
        let at = Tree::last(cx).bounds(segment).center();
        match finger {
            true => tap(cx, at),
            false => cx.simulate_click(at, Modifiers::none()),
        }
        settle(cx);
        assert_eq!(seen.borrow().as_slice(), expected, "{name}");
    }
}

/// With nothing selected the track still has the thumb as its first child; a press lands on the segment under it and
/// the thumb appears on that segment, not one further on.
#[gpui::test]
fn a_press_with_no_selection_picks_the_segment_under_it(cx: &mut TestAppContext) {
    let (cx, seen) = open(cx, None, |s| s);
    let at = Tree::last(cx).bounds("s-segment-1").center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    assert_eq!(seen.borrow().as_slice(), &[1]);
    let thumb = cx.debug_bounds("segmented-thumb").expect("a thumb");
    let segment = Tree::last(cx).bounds("s-segment-1");
    assert!(
        (thumb.center().x - segment.center().x).abs() < px(1.),
        "the thumb lands on the picked segment"
    );
}

/// iOS's drag: the thumb follows the press across segments and the segment under it when it lifts is selected; a
/// disabled segment is passed over. (name, finger, path of segments, requests)
#[gpui::test]
fn a_drag_across_segments_moves_the_thumb_and_selects_where_it_lifts(cx: &mut TestAppContext) {
    let rows: [(&str, bool, &[&str], &[usize]); 4] = [
        (
            "mouse",
            false,
            &["s-segment-0", "s-segment-1", "s-segment-3"],
            &[3],
        ),
        (
            "finger",
            true,
            &["s-segment-0", "s-segment-1", "s-segment-3"],
            &[3],
        ),
        (
            "back where it started: nothing new",
            false,
            &["s-segment-0", "s-segment-1", "s-segment-0"],
            &[],
        ),
        (
            "lifting on the disabled segment keeps the last",
            true,
            &["s-segment-0", "s-segment-1", "s-segment-2"],
            &[1],
        ),
    ];
    for (name, finger, path, expected) in rows {
        let (cx, seen) = open(cx, Some(0), |s| s);
        let tree = Tree::last(cx);
        let points: Vec<_> = path.iter().map(|id| tree.bounds(id).center()).collect();
        let (first, last) = (points[0], points[points.len() - 1]);
        match finger {
            true => {
                touch(cx, TouchPhase::Started, first);
                for at in &points[1..] {
                    // Two moves per segment, so the drag passes the slop before reaching it.
                    touch(cx, TouchPhase::Moved, point((first.x + at.x) / 2., at.y));
                    touch(cx, TouchPhase::Moved, *at);
                    settle(cx);
                }
                touch(cx, TouchPhase::Ended, last);
            }
            false => {
                cx.simulate_mouse_down(first, MouseButton::Left, Modifiers::none());
                for at in &points[1..] {
                    cx.simulate_mouse_move(*at, Some(MouseButton::Left), Modifiers::none());
                    settle(cx);
                }
                // While pressed, the thumb sits under the segment the pointer is over.
                let thumb = cx.debug_bounds("segmented-thumb").expect("a thumb");
                let over = Tree::last(cx).bounds(path[path.len() - 1]);
                if !path[path.len() - 1].ends_with('2') {
                    assert!(
                        (thumb.center().x - over.center().x).abs() < px(1.),
                        "{name}: thumb follows"
                    );
                }
                cx.simulate_mouse_up(last, MouseButton::Left, Modifiers::none());
            }
        }
        settle(cx);
        assert_eq!(seen.borrow().as_slice(), expected, "{name}");
    }
}

/// The drag's state table: (name, state, input, next, selects).
#[test]
fn drag_steps() {
    let enabled = [true, true, false, true];
    let dragging = |from, over| Drag::Dragging { from, over };
    let rows: [(&str, Drag, DragInput, Drag, Option<usize>); 9] = [
        (
            "a press starts",
            Drag::Idle,
            DragInput::Press { over: Some(1) },
            dragging(1, 1),
            None,
        ),
        (
            "a press on a disabled segment does not",
            Drag::Idle,
            DragInput::Press { over: Some(2) },
            Drag::Idle,
            None,
        ),
        (
            "a move follows",
            dragging(0, 0),
            DragInput::Move { over: Some(3) },
            dragging(0, 3),
            None,
        ),
        (
            "a move onto a disabled segment stays",
            dragging(0, 1),
            DragInput::Move { over: Some(2) },
            dragging(0, 1),
            None,
        ),
        (
            "lifting elsewhere selects",
            dragging(0, 3),
            DragInput::Release,
            Drag::Idle,
            Some(3),
        ),
        (
            "lifting where it started is a click",
            dragging(1, 1),
            DragInput::Release,
            Drag::Idle,
            None,
        ),
        (
            "a finger is offered",
            Drag::Idle,
            DragInput::TouchDown,
            Drag::TouchOffered,
            None,
        ),
        (
            "past the slop it drags",
            Drag::TouchOffered,
            DragInput::TouchPastSlop {
                from: Some(0),
                over: Some(1),
            },
            dragging(0, 1),
            None,
        ),
        (
            "a cancel drops it",
            dragging(0, 3),
            DragInput::Cancel,
            Drag::Idle,
            None,
        ),
    ];
    for (name, drag, input, next, selects) in rows {
        assert_eq!(drag_step(drag, input, &enabled), (next, selects), "{name}");
    }
}

/// The radio group in the tree: (id, toggled on, disabled, offers Click).
#[gpui::test]
fn the_tree_is_a_radio_group(cx: &mut TestAppContext) {
    let (cx, _) = open(cx, Some(1), |s| s);
    let tree = Tree::last(cx);
    let group = tree.node("s");
    assert_eq!(group.role(), AxRole::RadioGroup);
    assert_eq!(group.label(), Some("View"));
    assert_eq!(group.size_of_set(), Some(4));
    let rows = [
        ("s-segment-0", false, false, true),
        ("s-segment-1", true, false, false),
        ("s-segment-2", false, true, false),
    ];
    for (id, on, disabled, click) in rows {
        let node = tree.node(id);
        assert_eq!(node.role(), AxRole::RadioButton, "{id}");
        assert_eq!(node.toggled() == Some(gpui::Toggled::True), on, "{id}");
        assert_eq!(node.is_disabled(), disabled, "{id}");
        assert_eq!(node.supports_action(Action::Click), click, "{id}");
    }
}

/// The styling contract: (name, build, node, width).
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, &str, f32); 3] = [
        ("root style", |s| s.w(px(300.)), "s", 300.),
        (
            "part style",
            |s| s.part(SegmentedPart::Segment, |s| s.flex_none().w(px(70.))),
            "s-segment-0",
            70.,
        ),
        (
            "a selected style on the selected segment only",
            |s| {
                s.part(SegmentedPart::Segment, |s| s.flex_none().w(px(70.)))
                    .part_state(SegmentedPart::Segment, State::Selected, |s| s.w(px(90.)))
            },
            "s-segment-1",
            70.,
        ),
    ];
    for (name, build, id, width) in rows {
        let (cx, _) = open(cx, Some(0), build);
        assert_eq!(Tree::last(cx).bounds(id).size.width, px(width), "{name}");
        if name.starts_with("a selected") {
            assert_eq!(
                Tree::last(cx).bounds("s-segment-0").size.width,
                px(90.),
                "{name}"
            );
        }
    }
}

/// `SegmentedMotion`: the thumb runs the app's transition. (name, build, still moving 300 ms after the change)
#[gpui::test]
fn a_motion_override_takes_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, bool); 2] = [
        ("theme", |s| s, false),
        (
            "10 s thumb",
            |s| {
                s.motion(|m| {
                    m.thumb(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (name, build, moving) in rows {
        let (cx, _) = open(cx, Some(0), build);
        let at = Tree::last(cx).bounds("s-segment-3").center();
        cx.simulate_click(at, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let thumb = cx.debug_bounds("segmented-thumb").expect("a thumb");
        let landed =
            (thumb.center().x - Tree::last(cx).bounds("s-segment-3").center().x).abs() < px(1.);
        assert_eq!(!landed, moving, "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.segmented` takes effect, and the app's own row
/// beats it. (name, build, the first segment's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |s| s, 70.),
        (
            "the app's row beats it",
            |s| s.part(SegmentedPart::Segment, |s| s.w(px(80.))),
            80.,
        ),
    ];
    for (name, build, width) in rows {
        let (cx, _) = open(cx, Some(0), build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            segmented: s
                .segmented
                .part(SegmentedPart::Segment, |s| s.flex_none().w(px(70.))),
            ..s
        });
        assert_eq!(
            Tree::last(cx).bounds("s-segment-0").size.width,
            px(width),
            "{name}"
        );
    }
}

/// The label and icon parts (G3): a segment's icon box and label take their part styles, 8 px apart, inside the
/// segment's 8 px padding and 2 px focus ring a side. (name, icon, segment width)
#[gpui::test]
fn label_and_icon_parts_take_their_styles(cx: &mut TestAppContext) {
    struct Icons {
        icon: bool,
    }
    impl Render for Icons {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let item = match self.icon {
                true => SegmentItem::new("A").icon(div()),
                false => SegmentItem::new("A"),
            };
            div().w(px(400.)).child(
                SegmentedControl::new("icons")
                    .accessibility_id("icons")
                    .segments([item])
                    .part(SegmentedPart::Segment, |s| s.flex_none())
                    .part(SegmentedPart::Label, |s| s.w(px(20.)))
                    .part(SegmentedPart::Icon, |s| s.w(px(30.))),
            )
        }
    }
    let rows = [("label alone", false, 40.), ("icon and label", true, 78.)];
    for (name, icon, width) in rows {
        cx.update(init_with_theme);
        let (_, cx) = cx.add_window_view(move |_, _| Icons { icon });
        cx.simulate_a11y_activation();
        settle(cx);
        assert_eq!(
            Tree::last(cx).bounds("icons-segment-0").size.width,
            px(width),
            "{name}"
        );
    }
}
