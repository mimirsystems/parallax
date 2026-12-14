//! Lists on GPUI's test platform: the accessibility tree, activation by pointer, touch and keyboard, swipe actions
//! by touch (and against a vertical scroll), the context menu the actions also make, and the styling contract.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    Context, Modifiers, Render, TestAppContext, TouchPhase, VisualTestContext,
    accesskit::{Action, ActionData, Node, Role as A11yRole},
    point, px,
};
use parallax_motion::{Curves, Timing};

use super::*;
use crate::{
    ScrollView,
    button::tests::{press, tap, touch},
    test_support::{init_with_theme, redraw_with_sheet},
    toggle_control::tests::act,
};

type Build = fn(ListRow) -> ListRow;

#[derive(Default)]
struct Counters {
    opened: Cell<usize>,
    deleted: Cell<usize>,
    archived: Cell<usize>,
}

/// A 300 px wide inset-grouped list in a scroll view: a "Network" section (a clickable value row with a chevron, a
/// switch row, a static row, a disabled row) and a "Mail" section with one swipeable row, styled by `build`.
struct Harness {
    counters: Rc<Counters>,
    build: Build,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let c = self.counters.clone();
        let (open, delete, archive) = (c.clone(), c.clone(), c.clone());
        let list = List::new("settings")
            .accessibility_label("Settings")
            .list_style(ListStyle::InsetGrouped)
            .section(
                ListSection::new("network")
                    .header("Network")
                    .footer("Nearby networks join on their own.")
                    .row((self.build)(
                        ListRow::new("bluetooth")
                            .title("Bluetooth")
                            .accessory(Accessory::Value("On".into()))
                            .accessory(Accessory::Chevron)
                            .on_click(move |_, _, _| open.opened.set(open.opened.get() + 1)),
                    ))
                    .row(
                        ListRow::new("wifi")
                            .title("Wi-Fi")
                            .accessory(Accessory::Switch(true))
                            .on_click(|_, _, _| {}),
                    )
                    .row(
                        ListRow::new("model")
                            .title("Model")
                            .subtitle("Parallax One"),
                    )
                    .row(
                        ListRow::new("vpn")
                            .title("VPN")
                            .disabled(true)
                            .on_click(|_, _, _| {}),
                    ),
            )
            .section(
                ListSection::new("mail").header("Mail").row(
                    ListRow::new("message").title("Message").trailing_actions([
                        SwipeAction::new("Delete", move |_, _| {
                            delete.deleted.set(delete.deleted.get() + 1)
                        })
                        .destructive(),
                        SwipeAction::new("Archive", move |_, _| {
                            archive.archived.set(archive.archived.get() + 1)
                        }),
                    ]),
                ),
            );
        div()
            .size(px(300.))
            .h(px(600.))
            .child(ScrollView::new("scroll").size_full().child(list))
    }
}

fn open(cx: &mut TestAppContext, build: Build) -> (&mut VisualTestContext, Rc<Counters>) {
    cx.update(init_with_theme);
    let counters = Rc::new(Counters::default());
    let (_, cx) = cx.add_window_view({
        let counters = counters.clone();
        move |_, _| Harness { counters, build }
    });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, counters)
}

pub(crate) fn frames(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms / 16 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// The window's tree now: GPUI sends the whole tree each frame, so the last update is it.
fn live(cx: &mut VisualTestContext) -> Vec<Node> {
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    update.nodes.into_iter().map(|(_, node)| node).collect()
}

pub(crate) fn find(cx: &mut VisualTestContext, label: &str) -> Option<Node> {
    live(cx)
        .into_iter()
        .find(|node| node.label() == Some(label))
}

pub(crate) fn centre(cx: &mut VisualTestContext, label: &str) -> gpui::Point<gpui::Pixels> {
    let bounds = find(cx, label)
        .and_then(|node| node.bounds())
        .expect("a node with bounds");
    let scale = cx.update(|window, _| window.scale_factor()) as f64;
    point(
        px((bounds.x0 + bounds.x1) as f32 / 2. / scale as f32),
        px((bounds.y0 + bounds.y1) as f32 / 2. / scale as f32),
    )
}

fn size(cx: &mut VisualTestContext, label: &str) -> (f32, f32) {
    let bounds = find(cx, label)
        .and_then(|node| node.bounds())
        .expect("a node with bounds");
    let scale = cx.update(|window, _| window.scale_factor()) as f64;
    (
        ((bounds.x1 - bounds.x0) / scale) as f32,
        ((bounds.y1 - bounds.y0) / scale) as f32,
    )
}

/// A finger from `from` moving by `by` in `steps` frames, then lifting.
fn drag(
    cx: &mut VisualTestContext,
    from: gpui::Point<gpui::Pixels>,
    by: gpui::Point<gpui::Pixels>,
    steps: usize,
) {
    touch(cx, TouchPhase::Started, from);
    for step in 1..=steps {
        let at = from + by * (step as f32 / steps as f32);
        touch(cx, TouchPhase::Moved, at);
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    touch(cx, TouchPhase::Ended, from + by);
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// What screen readers get: a named list, section headings, a clickable row as a button with its value, a switch
/// row as one switch with its state (no value: AT-SPI reads no button's value), a static row as a list item with its
/// subtitle as description, a disabled row.
#[gpui::test]
fn the_accessibility_tree_names_every_row(cx: &mut TestAppContext) {
    let (cx, _) = open(cx, |row| row);
    // (label, role, value, toggled, description, disabled)
    let rows = [
        ("Settings", A11yRole::List, None, None, None, false),
        ("Bluetooth", A11yRole::Button, Some("On"), None, None, false),
        (
            "Wi-Fi",
            A11yRole::Switch,
            None,
            Some(Toggled::True),
            None,
            false,
        ),
        (
            "Model",
            A11yRole::ListItem,
            None,
            None,
            Some("Parallax One"),
            false,
        ),
        ("VPN", A11yRole::Button, None, None, None, true),
        ("Message", A11yRole::Button, None, None, None, false),
    ];
    for (label, role, value, toggled, description, disabled) in rows {
        let node = find(cx, label).expect("a node for each row");
        assert_eq!(node.role(), role, "{label}");
        assert_eq!(node.value(), value, "{label}: value");
        assert_eq!(node.toggled(), toggled, "{label}: toggled");
        assert_eq!(node.description(), description, "{label}: description");
        assert_eq!(node.is_disabled(), disabled, "{label}: disabled");
    }
    let headings = live(cx)
        .into_iter()
        .filter(|node| node.role() == A11yRole::Heading)
        .count();
    assert_eq!(headings, 2, "a heading per section header");
    assert!(
        find(cx, "Delete").is_none(),
        "closed swipe actions are not shown"
    );
}

/// A clickable row: a mouse click, a tap, Enter and a screen reader's Click each open it once; a disabled row
/// ignores them.
#[gpui::test]
fn a_row_activates_by_every_input(cx: &mut TestAppContext) {
    let (cx, counters) = open(cx, |row| row);
    let at = centre(cx, "Bluetooth");
    cx.simulate_click(at, Modifiers::default());
    tap(cx, at);
    press(cx, "enter");
    act(cx, "Bluetooth", Action::Click, None);
    assert_eq!(counters.opened.get(), 4);
    let vpn = centre(cx, "VPN");
    cx.simulate_click(vpn, Modifiers::default());
    assert_eq!(counters.opened.get(), 4);
}

/// Swipes (Swipeable's and Dismissible's widget tests as rows): a drag past half the actions opens them, a short one
/// closes, a full swipe runs the outermost action, a vertical drag scrolls and opens nothing.
#[gpui::test]
fn swipes_open_close_and_run_actions(cx: &mut TestAppContext) {
    // (name, drag by, actions shown after, deleted)
    let rows = [
        (
            "a short swipe closes again",
            point(px(-50.), px(0.)),
            false,
            0,
        ),
        (
            "past half the actions opens them",
            point(px(-120.), px(0.)),
            true,
            0,
        ),
        (
            "a full swipe runs the outermost action",
            point(px(-260.), px(0.)),
            false,
            1,
        ),
        (
            "a vertical drag opens nothing",
            point(px(-10.), px(-80.)),
            false,
            0,
        ),
    ];
    for (name, by, shown, deleted) in rows {
        let (cx, counters) = open(cx, |row| row);
        let from = centre(cx, "Message");
        drag(cx, from, by, 8);
        frames(cx, 1000);
        assert_eq!(
            find(cx, "Archive").is_some(),
            shown,
            "{name}: actions shown"
        );
        assert_eq!(counters.deleted.get(), deleted, "{name}: deleted");
    }
}

/// An open row: tapping an action runs it and closes the row; tapping the row closes it without opening it.
#[gpui::test]
fn an_open_row_runs_an_action_or_closes(cx: &mut TestAppContext) {
    let (cx, counters) = open(cx, |row| row);
    let from = centre(cx, "Message");
    drag(cx, from, point(px(-120.), px(0.)), 8);
    frames(cx, 1000);
    let archive = centre(cx, "Archive");
    tap(cx, archive);
    frames(cx, 500);
    assert_eq!(counters.archived.get(), 1);
    assert!(find(cx, "Archive").is_none(), "closed after the action");
}

/// The keyboard's and screen reader's way to swipe actions: the row's context menu lists them.
#[gpui::test]
fn swipe_actions_are_a_context_menu(cx: &mut TestAppContext) {
    let (cx, counters) = open(cx, |row| row);
    act(cx, "Message", Action::ShowContextMenu, None);
    frames(cx, 500);
    let delete = find(cx, "Delete").expect("the menu lists Delete");
    assert_eq!(delete.role(), A11yRole::MenuItem);
    act(cx, "Archive", Action::Click, None);
    frames(cx, 500);
    assert_eq!(counters.archived.get(), 1);
}

/// Natively, too (patch 0120): the row names its swipe actions as custom actions, and a screen reader's request
/// for one runs it.
#[gpui::test]
fn swipe_actions_are_custom_actions(cx: &mut TestAppContext) {
    let (cx, counters) = open(cx, |row| row);
    let row = find(cx, "Message").expect("the swipeable row");
    let named: Vec<(i32, &str)> = row
        .custom_actions()
        .iter()
        .map(|action| (action.id, &*action.description))
        .collect();
    assert_eq!(named, [(0, "Delete"), (1, "Archive")]);
    act(
        cx,
        "Message",
        Action::CustomAction,
        Some(ActionData::CustomAction(1)),
    );
    assert_eq!((counters.archived.get(), counters.deleted.get()), (1, 0));
}

/// The styling contract: (a) a root style, (b) a part style, (c) a part × state style (only in its state) and (d) a
/// motion override each take effect. Sizes read from the Bluetooth row's node.
#[gpui::test]
fn root_part_and_state_styles_and_motion_take_effect(cx: &mut TestAppContext) {
    // (name, build, the row's (width, height))
    let rows: [(&str, Build, (f32, f32)); 4] = [
        ("root style", |row| row.w(px(200.)), (200., 48.)),
        (
            "part style",
            |row| row.part(ListPart::Row, |s| s.min_h(px(80.))),
            (264., 80.),
        ),
        (
            "a state style outside its state does nothing",
            |row| row.part_state(ListPart::Row, State::Selected, |s| s.min_h(px(90.))),
            (264., 48.),
        ),
        (
            "selected",
            |row| {
                row.selected(true)
                    .part_state(ListPart::Row, State::Selected, |s| s.min_h(px(90.)))
            },
            (264., 90.),
        ),
    ];
    for (name, build, expected) in rows {
        let (cx, _) = open(cx, build);
        assert_eq!(size(cx, "Bluetooth"), expected, "{name}");
    }

    // (d): a 2 s highlight still moves 300 ms after the pointer enters; the theme's 100 ms one has landed.
    for (slow, moving) in [(false, false), (true, true)] {
        let build: Build = match slow {
            true => |row| {
                row.motion(|m| m.highlight(Timing::new(Duration::from_secs(2), Curves::LINEAR)))
            },
            false => |row| row,
        };
        let (cx, _) = open(cx, build);
        let at = centre(cx, "Bluetooth");
        cx.simulate_mouse_move(at, None, Modifiers::default());
        frames(cx, 300);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(frames > 0, moving, "slow highlight {slow}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.list` for every list style takes effect, and the
/// app's own row beats it. (name, build, the row's (width, height))
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, (f32, f32)); 2] = [
        ("the sheet's row", |row| row, (264., 80.)),
        (
            "the app's row beats it",
            |row| row.part(ListPart::Row, |s| s.min_h(px(90.))),
            (264., 90.),
        ),
    ];
    for (name, build, expected) in rows {
        let (cx, _) = open(cx, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            list: s.list.all(|s| s.part(ListPart::Row, |s| s.min_h(px(80.)))),
            ..s
        });
        assert_eq!(size(cx, "Bluetooth"), expected, "{name}");
    }
}

/// G27: the selection pill. The default look draws none; with `parts.pill` the selected row (only) shows a 3 px pill
/// that takes its part style. (name, pill on, selected, app row) → the pill's width
#[gpui::test]
fn the_selected_row_shows_the_pill(cx: &mut TestAppContext) {
    type Row = (&'static str, bool, Build, Option<f32>);
    let rows: [Row; 4] = [
        ("default: none", false, |row| row.selected(true), None),
        ("pill, row not selected", true, |row| row, None),
        (
            "pill on the selected row",
            true,
            |row| row.selected(true),
            Some(3.),
        ),
        (
            "the app's width wins",
            true,
            |row| {
                row.selected(true)
                    .part(ListPart::SelectionPill, |s| s.w(px(6.)))
            },
            Some(6.),
        ),
    ];
    for (name, on, build, width) in rows {
        let (cx, _) = open(cx, build);
        cx.update(|window, cx| {
            let mut theme = cx.theme().clone();
            theme.parts.pill.enabled = on;
            theme.set(cx);
            window.draw(cx).clear(cx);
        });
        let pill = cx
            .debug_bounds("selection-pill")
            .map(|b| f32::from(b.size.width));
        assert_eq!(pill, width, "{name}");
    }
}
