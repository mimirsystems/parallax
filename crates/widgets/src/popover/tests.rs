//! gpui-base's popover tests, one per source test (named after it), plus WAI-ARIA keyboard rows (Escape returns
//! focus to the trigger), touch, the open/close motion under both reduce-motion settings, and the accessibility tree.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, Context, Render, TestAppContext, VisualTestContext,
    accesskit::{Action, ActionRequest, Role as A11yRole, TreeId},
    point, px,
};

use super::*;
use crate::{
    Button,
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Long enough for the theme's open or close motion to finish.
const SETTLE: Duration = Duration::from_millis(400);

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Lets a running open or close motion finish, then draws.
fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    draw(cx);
    draw(cx);
}

/// Popover state lives in element state, which is collected as soon as it
/// stops being rendered. A registration that outlived it would leave the
/// application believing a popup is open for the rest of the session.
#[gpui::test]
fn a_state_dropped_while_open_closes_the_deferred_context(cx: &mut TestAppContext) {
    let state = cx.update(|cx| {
        init_with_theme(cx);
        let state = cx.new(|cx| PopoverState::new(false, cx));
        state.update(cx, |state, cx| state.set_open(true, cx));
        assert!(GlobalState::is_in_deferred_context(cx));
        state
    });

    cx.update(|_| drop(state));
    cx.update(|cx| assert!(!GlobalState::is_in_deferred_context(cx)));
}

#[gpui::test]
fn open_state_registers_and_unregisters_deferred_context(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init_with_theme(cx);
        let state = cx.new(|cx| PopoverState::new(false, cx));

        state.update(cx, |state, cx| state.set_open(true, cx));
        assert!(state.read(cx).is_open());
        assert!(GlobalState::is_in_deferred_context(cx));

        state.update(cx, |state, cx| state.set_open(false, cx));
        assert!(!state.read(cx).is_open());
        assert!(!GlobalState::is_in_deferred_context(cx));
    });
}

/// A popover that is open from its first frame is in the deferred context too, not just one opened later.
#[gpui::test]
fn a_default_open_state_registers_the_deferred_context(cx: &mut TestAppContext) {
    let state = cx.update(|cx| {
        init_with_theme(cx);
        let state = cx.new(|cx| PopoverState::new(true, cx));
        assert!(state.read(cx).is_open());
        assert!(GlobalState::is_in_deferred_context(cx));
        state
    });
    cx.update(|_| drop(state));
    cx.update(|cx| assert!(!GlobalState::is_in_deferred_context(cx)));
}

struct PopoverHarness {
    changes: Rc<RefCell<Vec<bool>>>,
    default_open: bool,
}

impl Render for PopoverHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes.clone();
        Popover::new("base-popover")
            .default_open(self.default_open)
            .trigger_with(|_, _, _| div().child("Open").into_any_element())
            .content(|_, _, _| {
                div()
                    .debug_selector(|| "base-popover-content".into())
                    .size(px(40.))
            })
            .on_open_change(move |open, _, _| changes.borrow_mut().push(*open))
    }
}

fn popover_harness(
    cx: &mut TestAppContext,
    default_open: bool,
) -> (&mut VisualTestContext, Rc<RefCell<Vec<bool>>>) {
    cx.update(init_with_theme);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let changes = changes.clone();
        move |_, _| PopoverHarness {
            changes,
            default_open,
        }
    });
    draw(cx);
    (cx, changes)
}

#[gpui::test]
fn unstyled_popover_owns_pointer_open_and_outside_dismiss(cx: &mut TestAppContext) {
    let (cx, changes) = popover_harness(cx, false);
    cx.update(|window, cx| assert!(window.focused(cx).is_none(), "nothing has focus yet"));

    cx.simulate_click(point(px(20.), px(10.)), Default::default());
    draw(cx);
    assert!(cx.debug_bounds("base-popover-content").is_some());
    cx.update(|window, cx| assert!(window.focused(cx).is_some(), "the popover takes focus"));

    cx.simulate_click(point(px(300.), px(300.)), Default::default());
    settle(cx);
    assert!(cx.debug_bounds("base-popover-content").is_none());
    assert_eq!(&*changes.borrow(), &[true, false]);
    // Nothing had focus when the popover opened, so nothing has it now, not the closed
    // popover's own handle.
    cx.update(|window, cx| assert!(window.focused(cx).is_none()));
}

/// Touch: a tap on the trigger opens the popover, a tap outside closes it (GPUI's touch-to-mouse).
#[gpui::test]
fn a_tap_opens_and_a_tap_outside_dismisses(cx: &mut TestAppContext) {
    let (cx, changes) = popover_harness(cx, false);

    tap(cx, point(px(20.), px(10.)));
    assert!(cx.debug_bounds("base-popover-content").is_some());

    tap(cx, point(px(300.), px(300.)));
    settle(cx);
    assert!(cx.debug_bounds("base-popover-content").is_none());
    assert_eq!(&*changes.borrow(), &[true, false]);
}

/// Open and close run the theme's motion: the content fades out before it goes. Under reduced motion
/// (`MotionKind::Motion` → `Reduced::Jump`) it goes in the frame it closes.
#[gpui::test]
fn closing_animates_unless_motion_is_reduced(cx: &mut TestAppContext) {
    // (OS reduce motion, content still drawn the frame after closing)
    for (reduce_motion, lingers) in [(false, true), (true, false)] {
        let (cx, _) = popover_harness(cx, false);
        cx.update(|_, cx| cx.set_reduce_motion(reduce_motion));

        cx.simulate_click(point(px(20.), px(10.)), Default::default());
        settle(cx);
        cx.simulate_click(point(px(300.), px(300.)), Default::default());
        draw(cx);
        assert_eq!(
            cx.debug_bounds("base-popover-content").is_some(),
            lingers,
            "reduce motion {reduce_motion}"
        );
        settle(cx);
        assert!(cx.debug_bounds("base-popover-content").is_none());
    }
}

struct NestedPopoverHarness;

impl Render for NestedPopoverHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // In a block, so the outer trigger is its own size and not the whole window: a popup opens beside its trigger.
        div().child(
            Popover::new("outer-popover")
                .trigger_with(|_, _, _| div().size(px(40.)).child("Open").into_any_element())
                .content(|_, _, _| {
                    div()
                        .debug_selector(|| "outer-popover-content".into())
                        .size(px(40.))
                        .child(
                            Popover::new("inner-popover")
                                .trigger_with(|_, _, _| {
                                    div()
                                        .debug_selector(|| "inner-popover-trigger".into())
                                        .size(px(20.))
                                        .into_any_element()
                                })
                                .content(|_, _, _| {
                                    div()
                                        .debug_selector(|| "inner-popover-content".into())
                                        .size(px(120.))
                                }),
                        )
                }),
        )
    }
}

/// A popup opened from inside a popover, such as a select's menu, is drawn
/// outside the popover's bounds. A press in it is not a press outside the
/// popover; a press outside both closes both.
#[gpui::test]
fn a_press_in_a_nested_popup_keeps_the_popover_open(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|_, _| NestedPopoverHarness);
    draw(cx);

    cx.simulate_click(point(px(20.), px(10.)), Default::default());
    draw(cx);
    let outer = cx
        .debug_bounds("outer-popover-content")
        .expect("the outer popover opens");

    let inner_trigger = cx
        .debug_bounds("inner-popover-trigger")
        .expect("the outer popover holds the inner trigger");
    cx.simulate_click(inner_trigger.center(), Default::default());
    draw(cx);
    let inner = cx
        .debug_bounds("inner-popover-content")
        .expect("the inner popover opens");

    let in_inner_only = point(inner.right() - px(2.), inner.top() + px(2.));
    assert!(
        !outer.contains(&in_inner_only),
        "the press must land outside the outer popover's bounds"
    );
    cx.simulate_click(in_inner_only, Default::default());
    draw(cx);
    assert!(cx.debug_bounds("inner-popover-content").is_some());
    assert!(
        cx.debug_bounds("outer-popover-content").is_some(),
        "a press in the nested popup must not dismiss the popover"
    );

    cx.simulate_click(point(px(300.), px(300.)), Default::default());
    settle(cx);
    assert!(cx.debug_bounds("inner-popover-content").is_none());
    assert!(
        cx.debug_bounds("outer-popover-content").is_none(),
        "a press outside both closes both"
    );
}

#[gpui::test]
fn default_open_renders_content_without_activation(cx: &mut TestAppContext) {
    let (cx, _) = popover_harness(cx, true);
    draw(cx);
    assert!(cx.debug_bounds("base-popover-content").is_some());
}

/// A trigger that keeps "open" and "selected" apart, the way a downstream
/// sidebar row does.
#[derive(IntoElement)]
struct RecordingTrigger {
    calls: Rc<RefCell<Vec<(&'static str, bool)>>>,
    selected: bool,
    open: bool,
}

impl Selectable for RecordingTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.calls.borrow_mut().push(("selected", selected));
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    fn open(mut self, open: bool) -> Self {
        self.calls.borrow_mut().push(("open", open));
        self.open = open;
        self
    }

    fn is_open(&self) -> bool {
        self.open
    }
}

impl RenderOnce for RecordingTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().size(px(40.)).child("Open")
    }
}

struct RecordingTriggerHarness {
    calls: Rc<RefCell<Vec<(&'static str, bool)>>>,
}

impl Render for RecordingTriggerHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Popover::new("recording-popover")
            .trigger(RecordingTrigger {
                calls: self.calls.clone(),
                selected: false,
                open: false,
            })
            .content(|_, _, _| div().size(px(40.)))
    }
}

#[gpui::test]
fn an_open_popover_tells_its_trigger_it_is_open_not_selected(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let calls = calls.clone();
        move |_, _| RecordingTriggerHarness { calls }
    });
    draw(cx);
    calls.borrow_mut().clear();

    cx.simulate_click(point(px(20.), px(10.)), Default::default());
    draw(cx);

    let calls = calls.borrow();
    assert!(calls.contains(&("open", true)), "got {calls:?}");
    assert!(
        !calls.iter().any(|(name, _)| *name == "selected"),
        "opening must not touch the trigger's own selection, got {calls:?}"
    );
}

struct KeyboardPopoverHarness {
    trigger_focus: FocusHandle,
}

impl Render for KeyboardPopoverHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Popover::new("keyboard-popover")
            .accessibility_label("Filters")
            .accessibility_id("filters-popover")
            .trigger(
                Button::new("keyboard-trigger")
                    .track_focus(&self.trigger_focus)
                    .accessibility_label("Open filters")
                    .child("Open"),
            )
            .content(|_, _, _| {
                div()
                    .debug_selector(|| "keyboard-popover-content".into())
                    .size(px(40.))
            })
    }
}

fn keyboard_harness(cx: &mut TestAppContext) -> (&mut VisualTestContext, FocusHandle) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(|_, cx| KeyboardPopoverHarness {
        trigger_focus: cx.focus_handle(),
    });
    draw(cx);
    let trigger = cx.update(|window, cx| {
        let focus = view.read(cx).trigger_focus.clone();
        focus.focus(window, cx);
        focus
    });
    draw(cx);
    (cx, trigger)
}

/// WAI-ARIA (disclosure / dialog patterns): Enter and Space on the trigger open the popover and move focus into
/// it; Escape closes it and gives focus back to the trigger.
#[gpui::test]
fn keyboard_activation_opens_the_popover(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (cx, trigger) = keyboard_harness(cx);
        cx.simulate_keystrokes(key);
        draw(cx);
        assert!(
            cx.debug_bounds("keyboard-popover-content").is_some(),
            "{key}"
        );
        cx.update(|window, cx| {
            assert!(
                !trigger.is_focused(window),
                "{key}: focus moves into the popover"
            );
            assert!(window.focused(cx).is_some(), "{key}");
        });

        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(
            cx.debug_bounds("keyboard-popover-content").is_none(),
            "{key}"
        );
        cx.update(|window, _| assert!(trigger.is_focused(window), "{key}: focus returns"));
    }
}

/// Screen readers: the trigger reads as expanded while the popover is open, and the popover as a labelled dialog.
#[gpui::test]
fn the_accessibility_tree_shows_the_dialog_and_the_expanded_trigger(cx: &mut TestAppContext) {
    let (cx, _) = keyboard_harness(cx);
    cx.simulate_a11y_activation();
    draw(cx);
    let tree = |cx: &mut VisualTestContext| {
        let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
        let trigger = nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Open filters"))
            .map(|(_, node)| node.is_expanded());
        let dialog = nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::Dialog)
            .map(|(_, node)| node.label().map(str::to_owned));
        (trigger, dialog)
    };
    assert_eq!(tree(cx), (Some(Some(false)), None), "closed");

    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        tree(cx),
        (Some(Some(true)), Some(Some("Filters".into()))),
        "open"
    );

    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(tree(cx), (Some(Some(false)), None), "closed again");
}

/// The trigger's and dialog's nodes: (trigger offers Click, trigger expanded, dialog's accessibility id).
type TriggerAndDialog = (Option<(bool, Option<bool>)>, Option<Option<String>>);

fn trigger_and_dialog(cx: &mut VisualTestContext) -> (gpui::accesskit::NodeId, TriggerAndDialog) {
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    let trigger = nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Open filters"))
        .expect("the trigger's node");
    let dialog = nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::Dialog)
        .map(|(_, node)| node.author_id().map(str::to_owned));
    let state = (
        trigger.1.supports_action(Action::Click),
        trigger.1.is_expanded(),
    );
    (trigger.0, (Some(state), dialog))
}

/// Screen readers activate the trigger with Click (AT-SPI, UIA, Android, VoiceOver all send it): the trigger's node
/// offers it, and each Click toggles the popover. Rows: (state before, after one Click).
#[gpui::test]
fn a_screen_reader_click_on_the_trigger_toggles_the_popover(cx: &mut TestAppContext) {
    let (cx, _) = keyboard_harness(cx);
    cx.simulate_a11y_activation();
    draw(cx);
    let (trigger, closed) = trigger_and_dialog(cx);
    assert_eq!(closed, (Some((true, Some(false))), None), "closed");

    let open = (
        Some((true, Some(true))),
        Some(Some("filters-popover".into())),
    );
    for (name, expected) in [("opens", open), ("closes", closed)] {
        cx.simulate_a11y_action(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: trigger,
            data: None,
        });
        settle(cx);
        assert_eq!(trigger_and_dialog(cx).1, expected, "{name}");
    }
}

/// A popover whose 50 × 30 content may or may not draw the theme's surface.
struct AppearanceHarness {
    appearance: bool,
}

impl Render for AppearanceHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(
            Popover::new("appearance-popover")
                .appearance(self.appearance)
                .default_open(true)
                .trigger_with(|_, _, _| div().size(px(40.)).into_any_element())
                .content(|_, _, _| {
                    div()
                        .debug_selector(|| "panel".into())
                        .w(px(50.))
                        .h(px(30.))
                }),
        )
    }
}

/// gpui-kit component `appearance(false)`: no themed surface, so the app's panel is the whole popover.
#[gpui::test]
fn appearance_false_drops_the_themed_surface(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let size = cx.update(|cx| cx.theme().size);
    // (appearance, how far the panel sits below the trigger)
    let rows = [
        (
            true,
            size.overlay_offset + size.border_width + size.overlay_padding,
        ),
        (false, size.overlay_offset),
    ];
    for (appearance, gap) in rows {
        let (_, cx) = cx.add_window_view(move |_, _| AppearanceHarness { appearance });
        settle(cx);
        let panel = cx.debug_bounds("panel").expect("the popover opens");
        assert_eq!(panel.top(), px(40.) + gap, "appearance {appearance}");
    }
}

/// An open popover built by `build`, over a 40 px trigger and a 50 × 30 panel.
struct StyledPopover {
    build: fn(Popover) -> Popover,
}

impl Render for StyledPopover {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child((self.build)(
            Popover::new("styled-popover")
                .default_open(true)
                .trigger_with(|_, _, _| div().size(px(40.)).into_any_element())
                .content(|_, _, _| {
                    div()
                        .debug_selector(|| "panel".into())
                        .w(px(50.))
                        .h(px(30.))
                }),
        ))
    }
}

/// The styling contract (docs/widgets-styling.md): a root style (the box around the trigger), a part style and a
/// part × state style each move the panel. (name, build, panel top past the theme's offset and border)
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let size = cx.update(|cx| cx.theme().size);
    type Build = fn(Popover) -> Popover;
    let rows: [(&str, Build, gpui::Pixels); 4] = [
        ("theme look", |p| p, px(40.) + size.overlay_padding),
        (
            "root style",
            |p| p.pb(px(20.)),
            px(60.) + size.overlay_padding,
        ),
        (
            "part style",
            |p| p.part(PopoverPart::Surface, |s| s.pt(px(30.))),
            px(70.),
        ),
        (
            "part in the open state",
            |p| p.part_state(PopoverPart::Surface, State::Open, |s| s.pt(px(5.))),
            px(45.),
        ),
    ];
    for (name, build, top) in rows {
        let (_, cx) = cx.add_window_view(move |_, _| StyledPopover { build });
        settle(cx);
        let panel = cx.debug_bounds("panel").expect("the popover opens");
        assert_eq!(
            panel.top(),
            top + size.overlay_offset + size.border_width,
            "{name}"
        );
    }
}

/// `PopoverMotion`: closing runs the app's transition. (long close override, content still drawn after the theme's
/// close would have finished)
#[gpui::test]
fn a_motion_override_takes_effect(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    type Build = fn(Popover) -> Popover;
    let rows: [(Build, bool); 2] = [
        (|p| p, false),
        (
            |p| {
                p.motion(|m| {
                    m.close(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (build, lingers) in rows {
        let (_, cx) = cx.add_window_view(move |_, _| StyledPopover { build });
        settle(cx);
        cx.simulate_click(point(px(600.), px(600.)), Default::default());
        settle(cx);
        assert_eq!(cx.debug_bounds("panel").is_some(), lingers);
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.popover` takes effect, and the app's own row
/// beats it. (name, build, panel top past the theme's offset and border)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let size = cx.update(|cx| cx.theme().size);
    type Build = fn(Popover) -> Popover;
    let rows: [(&str, Build, gpui::Pixels); 2] = [
        ("the sheet's row", |p| p, px(70.)),
        (
            "the app's row beats it",
            |p| p.part(PopoverPart::Surface, |s| s.pt(px(5.))),
            px(45.),
        ),
    ];
    for (name, build, top) in rows {
        let (_, cx) = cx.add_window_view(move |_, _| StyledPopover { build });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            popover: s.popover.part(PopoverPart::Surface, |s| s.pt(px(30.))),
            ..s
        });
        settle(cx);
        let panel = cx.debug_bounds("panel").expect("the popover opens");
        assert_eq!(
            panel.top(),
            top + size.overlay_offset + size.border_width,
            "{name}"
        );
    }
}

/// G23: the arrow part. The default look draws none and keeps the gap; with `parts.arrow` it is drawn above the panel,
/// pointing at the trigger, widens the gap by its size, and takes its part style. (name, arrow size, app row on the
/// arrow) → the arrow's (width, height), panel top past the usual gap
#[gpui::test]
fn the_arrow_points_at_the_trigger_and_takes_its_part(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let size = cx.update(|cx| cx.theme().size);
    type Row = (
        &'static str,
        f32,
        fn(Popover) -> Popover,
        Option<(f32, f32)>,
    );
    let rows: [Row; 3] = [
        ("default: none", 0., |p| p, None),
        ("arrow 8", 8., |p| p, Some((16., 8.))),
        (
            "the app's width wins",
            8.,
            |p| p.part(PopoverPart::Arrow, |s| s.w(px(24.))),
            Some((24., 8.)),
        ),
    ];
    for (name, arrow, build, drawn) in rows {
        cx.update(|cx| {
            let mut theme = cx.theme().clone();
            theme.parts.arrow.size = px(arrow);
            theme.set(cx);
        });
        let (_, cx) = cx.add_window_view(move |_, _| StyledPopover { build });
        settle(cx);
        let found = cx
            .debug_bounds("popover-arrow")
            .map(|b| (f32::from(b.size.width), f32::from(b.size.height)));
        assert_eq!(found, drawn, "{name}");
        let panel = cx.debug_bounds("panel").expect("the popover opens");
        assert_eq!(
            panel.top(),
            px(40.) + size.overlay_padding + size.overlay_offset + size.border_width + px(arrow),
            "{name}: the gap grows by the arrow"
        );
        if let Some(bounds) = cx.debug_bounds("popover-arrow") {
            assert!(bounds.bottom() <= panel.top(), "{name}: above the panel");
        }
    }
}

/// G9: a popover that grows from its anchor still opens and shows its content. (origin) → drawn
#[gpui::test]
fn a_popover_grows_from_the_anchor_and_lands_at_full_size(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    for origin in [
        crate::part_tokens::MenuOpen::InPlace,
        crate::part_tokens::MenuOpen::FromAnchor { start_scale: 0.8 },
    ] {
        cx.update(|cx| {
            let mut theme = cx.theme().clone();
            theme.parts.menu_open = origin;
            theme.set(cx);
        });
        let (_, cx) = cx.add_window_view(move |_, _| StyledPopover { build: |p| p });
        draw(cx);
        draw(cx);
        assert!(cx.debug_bounds("panel").is_some(), "{origin:?}: opening");
        settle(cx);
        let panel = cx.debug_bounds("panel").expect("the popover opens");
        assert_eq!(
            panel.size.width,
            px(50.),
            "{origin:?}: layout is not scaled"
        );
    }
}
