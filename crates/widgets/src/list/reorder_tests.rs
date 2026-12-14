//! Reordering a list section's rows on GPUI's test platform: a mouse and a finger dragging the grip, Alt+Up and
//! Alt+Down, the screen reader's move actions, and the landing motion.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Context, Modifiers, MouseButton, Render, TestAppContext, TouchPhase, VisualTestContext,
    accesskit::{Action, ActionData, Node},
    point, px,
};
use parallax_motion::{Curves, Timing};

use super::*;
use crate::{
    button::tests::{press, touch},
    test_support::init_with_theme,
    toggle_control::tests::act,
};

type Moves = Rc<RefCell<Vec<(usize, usize)>>>;
type Build = fn(ListRow) -> ListRow;

/// A 300 px wide section of four rows (A–D) the app reorders as told.
struct Harness {
    names: Vec<&'static str>,
    moves: Moves,
    build: Build,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moves = self.moves.clone();
        let view = cx.entity().downgrade();
        let section = ListSection::new("letters")
            .rows(
                self.names
                    .iter()
                    .map(|name| (self.build)(ListRow::new(*name).title(*name))),
            )
            .on_reorder(move |from, to, _, cx| {
                moves.borrow_mut().push((from, to));
                view.update(cx, |harness, cx| {
                    let name = harness.names.remove(from);
                    harness.names.insert(to, name);
                    cx.notify();
                })
                .ok();
            });
        div().w(px(300.)).child(List::new("list").section(section))
    }
}

fn open(cx: &mut TestAppContext, build: Build) -> (&mut VisualTestContext, Moves) {
    cx.update(init_with_theme);
    let moves: Moves = Rc::default();
    let (_, cx) = cx.add_window_view({
        let moves = moves.clone();
        move |_, _| Harness {
            names: vec!["A", "B", "C", "D"],
            moves,
            build,
        }
    });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, moves)
}

fn frames(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms / 16 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

pub(crate) fn find(cx: &mut VisualTestContext, label: &str) -> Node {
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    update
        .nodes
        .into_iter()
        .map(|(_, node)| node)
        .find(|node| node.label() == Some(label))
        .expect("a row with the label")
}

/// A row's grip (its trailing end, inside the focus ring) and its height, in window px.
pub(crate) fn grip(cx: &mut VisualTestContext, label: &str) -> (gpui::Point<gpui::Pixels>, f32) {
    let bounds = find(cx, label).bounds().expect("bounds");
    let scale = cx.update(|window, _| window.scale_factor()) as f64;
    let y = ((bounds.y0 + bounds.y1) / 2. / scale) as f32;
    let x = (bounds.x1 / scale) as f32 - 20.;
    (
        point(px(x), px(y)),
        ((bounds.y1 - bounds.y0) / scale) as f32,
    )
}

/// Mouse and finger drags of the grip: two rows down, one up, and a drag that ends where it started.
#[gpui::test]
fn dragging_the_grip_moves_a_row(cx: &mut TestAppContext) {
    // (name, row, rows to move by, by touch, reported move)
    let rows = [
        ("mouse: A two down", "A", 2., false, vec![(0, 2)]),
        ("mouse: D one up", "D", -1., false, vec![(3, 2)]),
        ("mouse: back where it was", "B", 0.2, false, vec![]),
        ("touch: A two down", "A", 2., true, vec![(0, 2)]),
    ];
    for (name, row, by, by_touch, moved) in rows {
        let (cx, moves) = open(cx, |row| row);
        let (from, height) = grip(cx, row);
        let to = from + point(px(0.), px(height * by));
        match by_touch {
            false => {
                cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
                for step in 1..=6 {
                    let at = from + (to - from) * (step as f32 / 6.);
                    cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default());
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                }
                cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
            }
            true => {
                touch(cx, TouchPhase::Started, from);
                for step in 1..=6 {
                    let at = from + (to - from) * (step as f32 / 6.);
                    touch(cx, TouchPhase::Moved, at);
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                }
                touch(cx, TouchPhase::Ended, to);
            }
        }
        frames(cx, 500);
        assert_eq!(*moves.borrow(), moved, "{name}");
    }
}

/// The keyboard (Alt+Down, Alt+Up on the focused row; none past the ends) and the screen reader's actions.
#[gpui::test]
fn keys_and_screen_readers_move_a_row(cx: &mut TestAppContext) {
    let (cx, moves) = open(cx, |row| row);
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "alt-down");
    press(cx, "alt-down");
    press(cx, "alt-up");
    let actions: Vec<i32> = find(cx, "D")
        .custom_actions()
        .iter()
        .map(|action| action.id)
        .collect();
    assert_eq!(actions, [1000], "the last row only moves up");
    act(
        cx,
        "C",
        Action::CustomAction,
        Some(ActionData::CustomAction(1001)),
    );
    assert_eq!(*moves.borrow(), [(0, 1), (1, 2), (2, 1), (2, 3)]);
}

/// The landing is the row's `reorder` transition: a 2 s one still moves after 800 ms, the theme's has landed.
#[gpui::test]
fn a_reorder_motion_override_takes_effect(cx: &mut TestAppContext) {
    for (slow, moving) in [(false, false), (true, true)] {
        let build: Build = match slow {
            true => {
                |row| row.motion(|m| m.reorder(Timing::new(Duration::from_secs(2), Curves::LINEAR)))
            }
            false => |row| row,
        };
        let (cx, _) = open(cx, build);
        let (from, height) = grip(cx, "A");
        let to = from + point(px(0.), px(height * 1.3));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        frames(cx, 800);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(frames > 0, moving, "slow landing {slow}");
    }
}
