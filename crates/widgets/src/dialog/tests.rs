//! gpui-base's dialog, alert dialog and sheet tests (named after the source test), plus Flutter `BottomSheet`'s
//! drag rule as a table, and WAI-ARIA dialog rows: initial focus, Tab trapped, Escape, focus returning, the modal
//! flag; keyboard, mouse, touch and screen reader on GPUI's test platform.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, Bounds, Context, FocusHandle, Modifiers, Point, Render, TestAppContext,
    TouchEvent, TouchId, VisualTestContext, accesskit::Role as A11yRole, point, px, size,
};

use super::*;
use crate::{
    Button,
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
};

mod fixes;

type Configure = Rc<dyn Fn(Dialog) -> Dialog>;

/// An empty detent list means "no detents", so the default content detent keeps the 9/16 cap. (Before, the empty
/// list skipped the cap and only the later filter treated it as absent.)
#[test]
fn an_empty_detent_list_keeps_the_default_cap() {
    let natural = px(700.);
    let max = px(800.);
    let none = detent_heights(None, None, natural, max, false);
    let empty = detent_heights(Some(&[]), None, natural, max, false);
    assert_eq!(empty, none, "an empty list is no detents");
    assert_eq!(
        none,
        vec![max * _defaultScrollControlDisabledMaxHeightRatio]
    );
}

/// App content: an "Open" button that opens the configured dialog, and a background control.
struct Content {
    opener: FocusHandle,
    configure: Configure,
}

impl Render for Content {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let configure = self.configure.clone();
        div()
            .size_full()
            .child(
                Button::new("open")
                    .debug_selector(|| "open".into())
                    .track_focus(&self.opener)
                    .child("Open")
                    .on_click(move |_, window, cx| {
                        let configure = configure.clone();
                        Modals::open(window, cx, move |dialog, _, _| configure(dialog))
                            .expect("the window's root is a Root");
                    }),
            )
            .child(Button::new("background").child("Background"))
    }
}

type Events = Rc<RefCell<Vec<CloseReason>>>;

fn harness(
    cx: &mut TestAppContext,
    configure: impl Fn(Dialog, Events) -> Dialog + 'static,
) -> (&mut VisualTestContext, FocusHandle, Events) {
    cx.update(init_with_theme);
    let opener = cx.update(|cx| cx.focus_handle());
    let events: Events = Rc::default();
    let configure: Configure = {
        let events = events.clone();
        Rc::new(move |dialog| configure(dialog, events.clone()))
    };
    let (_, cx) = cx.add_window_view({
        let opener = opener.clone();
        move |window, cx| {
            let content = cx.new(|_| Content { opener, configure });
            Root::new(content, window, cx)
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    draw(cx);
    (cx, opener, events)
}

/// A dialog whose close reasons are recorded, with two controls.
fn recorded(dialog: Dialog, events: Events) -> Dialog {
    dialog
        .title("Discard draft?")
        .description("The draft is lost.")
        .accessibility_id("discard")
        .on_close(move |reason, _, _| events.borrow_mut().push(reason))
        .child(
            Button::new("first")
                .accessibility_label("First")
                .child("First"),
        )
        .footer(
            Button::new("second")
                .accessibility_label("Second")
                .child("Second"),
        )
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Lets motion finish, a frame at a time (a spring advances at most one long frame per frame); a fit-content sheet
/// measures its content over its first frames.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..30 {
        cx.executor().advance_clock(Duration::from_millis(50));
        draw(cx);
    }
}

fn open(cx: &mut VisualTestContext) {
    let at = bounds(cx, "open").center();
    cx.simulate_click(at, Modifiers::default());
    settle(cx);
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).expect(selector)
}

fn shown(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("dialog-0").is_some()
}

/// gpui-base `a_dialog_takes_an_accessible_name`, plus its description, id and the modal flag.
#[gpui::test]
fn a_dialog_takes_an_accessible_name(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, recorded);
    cx.simulate_a11y_activation();
    open(cx);
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let (_, dialog) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::Dialog)
        .expect("a dialog node");
    assert_eq!(dialog.label(), Some("Discard draft?"));
    assert_eq!(dialog.description(), Some("The draft is lost."));
    assert_eq!(dialog.author_id(), Some("discard"));
    assert!(dialog.is_modal(), "content behind is inert");
}

/// gpui-base `close_trigger_activates_once_and_respects_cancel_veto`: `on_cancel` can keep the dialog open, and
/// Escape and the scrim ask the same decision.
#[gpui::test]
fn close_trigger_activates_once_and_respects_cancel_veto(cx: &mut TestAppContext) {
    let attempts = Rc::new(std::cell::Cell::new(0));
    let counted = attempts.clone();
    let (cx, _, events) = harness(cx, move |dialog, events| {
        let attempts = counted.clone();
        recorded(dialog, events).on_cancel(move |_, _| {
            attempts.set(attempts.get() + 1);
            attempts.get() > 1
        })
    });
    open(cx);
    cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
    settle(cx);
    assert_eq!(attempts.get(), 1);
    assert!(shown(cx), "on_cancel can veto the scrim press");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(attempts.get(), 2);
    assert!(!shown(cx), "Escape uses the same decision");
    assert_eq!(*events.borrow(), [CloseReason::Cancel]);
}

/// gpui-base `trigger_opens_shared_handle_and_reports_reason`: each way out reports its reason once.
#[gpui::test]
fn each_way_out_reports_its_reason(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, recorded);
    // (how it closes, reason)
    let rows: [(&str, CloseReason); 3] = [
        ("escape", CloseReason::Cancel),
        ("enter", CloseReason::Confirm),
        ("scrim", CloseReason::ScrimPress),
    ];
    for (way, reason) in rows {
        events.borrow_mut().clear();
        open(cx);
        // Focus sits on the dialog's first control; Enter there would click it, so confirm from the container.
        match way {
            "scrim" => cx.simulate_click(point(px(5.), px(5.)), Modifiers::default()),
            "enter" => cx.dispatch_action(Confirm { secondary: false }),
            key => cx.simulate_keystrokes(key),
        }
        settle(cx);
        assert!(!shown(cx), "{way} closes");
        assert_eq!(*events.borrow(), [reason], "{way}");
    }
}

/// gpui-base `the_backdrop_fills_the_host`: the scrim covers the window.
#[gpui::test]
fn the_backdrop_fills_the_host(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, recorded);
    open(cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    assert_eq!(bounds(cx, "scrim-0").size, viewport);
}

/// gpui-base `pressing_the_popup_does_not_dismiss`.
#[gpui::test]
fn pressing_the_popup_does_not_dismiss(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, recorded);
    open(cx);
    let surface = bounds(cx, "dialog-0");
    cx.simulate_click(surface.origin + point(px(4.), px(4.)), Modifiers::default());
    settle(cx);
    assert!(shown(cx), "a press on the surface keeps the dialog open");
    cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
    settle(cx);
    assert!(!shown(cx), "a press on the scrim still dismisses");
}

/// gpui-base `the_popup_is_centered_by_default`.
#[gpui::test]
fn the_popup_is_centered_by_default(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, recorded);
    open(cx);
    let center = bounds(cx, "dialog-0").center();
    let off = (center - point(px(400.), px(300.))).map(|d| d.abs());
    assert!(
        off.x < px(1.) && off.y < px(1.),
        "{center:?} (layout rounds to the pixel)"
    );
}

/// gpui-base alert_dialog.rs `backdrop_is_not_closable_by_default`, and the alert role.
#[gpui::test]
fn backdrop_is_not_closable_by_default(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, |dialog, events| recorded(dialog, events).alert());
    cx.simulate_a11y_activation();
    open(cx);
    cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
    settle(cx);
    assert!(shown(cx), "the scrim does not close an alert dialog");
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::AlertDialog),
        "an alert dialog node"
    );
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(!shown(cx), "Escape still closes it");
    assert_eq!(*events.borrow(), [CloseReason::Cancel]);
}

/// An alert with no footer gets a default OK, so a pointer alone can close it (Escape/Enter are not reachable on
/// touch).
#[gpui::test]
fn a_footerless_alert_closes_by_pointer(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, |dialog, events| {
        dialog
            .alert()
            .title("Delete post?")
            .description("This can't be undone.")
            .on_close(move |reason, _, _| events.borrow_mut().push(reason))
    });
    cx.simulate_a11y_activation();
    open(cx);
    let ok = cx
        .debug_bounds("dialog-alert-ok-0")
        .expect("the default OK")
        .center();
    cx.simulate_click(ok, Modifiers::default());
    settle(cx);
    assert!(!shown(cx), "OK closes the alert");
    assert_eq!(*events.borrow(), [CloseReason::Cancel]);
}

/// WAI-ARIA dialog (modal): focus moves to the first control, Tab and Shift-Tab stay inside, closing gives focus
/// back to the opener. gpui-base sheet.rs `escape_uses_the_same_close_order_and_registers_focus_trap`.
#[gpui::test]
fn focus_moves_in_stays_in_and_returns(cx: &mut TestAppContext) {
    let (cx, opener, _) = harness(cx, recorded);
    cx.update(|window, cx| {
        opener.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    crate::button::tests::press(cx, "enter");
    settle(cx);
    assert!(shown(cx), "Enter on the opener opens it");
    assert!(cx.update(|window, cx| crate::focus_trap::active_focus_trap(window, cx).is_some()));
    let focus_label = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let update = cx.a11y_tree_updates().pop().expect("a tree update");
        update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .and_then(|(_, node)| node.label().map(str::to_owned))
    };
    cx.simulate_a11y_activation();
    assert_eq!(focus_label(cx).as_deref(), Some("First"), "first control");
    // The close button comes last (Radix's `Dialog.Close`), so focus opens on the content.
    let rows = [
        ("tab", "Second"),
        ("tab", "Close"),
        ("tab", "First"),
        ("shift-tab", "Close"),
    ];
    for (keys, expected) in rows {
        cx.simulate_keystrokes(keys);
        assert_eq!(focus_label(cx).as_deref(), Some(expected), "{keys}");
    }
    cx.simulate_keystrokes("escape");
    settle(cx);
    cx.update(|window, _| assert!(opener.is_focused(window), "focus returns to the opener"));
}

/// Touch: a tap opens it, a tap on the scrim closes it.
#[gpui::test]
fn taps_open_and_dismiss(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, recorded);
    let at = bounds(cx, "open").center();
    tap(cx, at);
    settle(cx);
    assert!(shown(cx));
    tap(cx, point(px(5.), px(5.)));
    settle(cx);
    assert!(!shown(cx));
    assert_eq!(*events.borrow(), [CloseReason::ScrimPress]);
}

/// A dialog opened from a dialog is the modal one; closing it leaves the first open, modal again.
#[gpui::test]
fn only_the_topmost_dialog_is_modal(cx: &mut TestAppContext) {
    let (cx, _, _) = harness(cx, recorded);
    cx.simulate_a11y_activation();
    open(cx);
    cx.update(|window, cx| {
        Modals::open(window, cx, |dialog, _, _| dialog.title("Second").alert()).expect("a root")
    });
    settle(cx);
    let modal = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let update = cx.a11y_tree_updates().pop().expect("a tree update");
        update
            .nodes
            .iter()
            .filter(|(_, node)| node.is_modal())
            .map(|(_, node)| node.label().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(modal(cx), ["Second"]);
    cx.update(|window, cx| Modals::close(window, cx).expect("a root"));
    settle(cx);
    assert_eq!(modal(cx), ["Discard draft?"]);
}

#[gpui::test]
fn reduced_motion_closes_in_one_frame(cx: &mut TestAppContext) {
    for (reduce_motion, lingers) in [(false, true), (true, false)] {
        let (cx, _, _) = harness(cx, recorded);
        cx.update(|_, cx| cx.set_reduce_motion(reduce_motion));
        open(cx);
        cx.simulate_keystrokes("escape");
        draw(cx);
        draw(cx);
        assert_eq!(shown(cx), lingers, "reduce motion {reduce_motion}");
        settle(cx);
        assert!(!shown(cx));
    }
}

/// Sheets sit along their edge; start and end swap in right-to-left layout (component `physical_placement`).
#[gpui::test]
fn sheets_sit_along_their_edge(cx: &mut TestAppContext) {
    // (edge, right-to-left, which side of the surface touches the window)
    let rows: [(Placement, bool, &str); 6] = [
        (Placement::Bottom, false, "bottom"),
        (Placement::Top, false, "top"),
        (Placement::Left, false, "left"),
        (Placement::Right, false, "right"),
        (Placement::Left, true, "right"),
        (Placement::Right, true, "left"),
    ];
    for (edge, rtl, side) in rows {
        let (cx, _, _) = harness(cx, move |dialog, events| {
            recorded(dialog, events).sheet(edge)
        });
        cx.update(|_, cx| {
            let direction = if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            direction.set_global(cx);
        });
        open(cx);
        let surface = bounds(cx, "dialog-0");
        let touches = match side {
            // A top or bottom sheet grows to the theme's 640 px and centres beyond it (Material 3).
            "bottom" => surface.bottom() == px(600.) && surface.size.width == px(640.),
            "top" => surface.top() == px(0.) && surface.size.width == px(640.),
            "left" => surface.left() == px(0.) && surface.size.height == px(600.),
            _ => surface.right() == px(800.) && surface.size.height == px(600.),
        };
        assert!(touches, "{edge:?} rtl {rtl}: {surface:?} on the {side}");
    }
}

/// gpui-base sheet.rs `overlay_close_requests_then_notifies` and `non_closable_overlay_does_not_request_close`.
#[gpui::test]
fn a_sheet_closes_from_its_scrim_unless_it_is_an_alert(cx: &mut TestAppContext) {
    for (alert, closes) in [(false, true), (true, false)] {
        let (cx, _, events) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events).sheet(Placement::Right);
            if alert { dialog.alert() } else { dialog }
        });
        open(cx);
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
        settle(cx);
        assert_eq!(!shown(cx), closes, "alert {alert}");
        let expected: &[CloseReason] = if closes {
            &[CloseReason::ScrimPress]
        } else {
            &[]
        };
        assert_eq!(*events.borrow(), expected);
    }
}

fn touch(cx: &mut VisualTestContext, phase: TouchPhase, position: Point<Pixels>, after: Duration) {
    cx.executor().advance_clock(after);
    cx.simulate_event(TouchEvent::new(TouchId(3), phase, position));
    draw(cx);
}

/// A bottom sheet dragged by its handle, rows named after Flutter's bottom_sheet_test.dart: a short slow drag springs
/// back, past half closes, a quick flick closes. The handle's hit area is the touch-target minimum (Flutter's
/// "Drag handle interactive area size at minimum possible size").
#[gpui::test]
fn a_bottom_sheet_follows_a_drag(cx: &mut TestAppContext) {
    // (name, distance as a fraction of the sheet's height, steps, time per step, a flick)
    let rows = [
        (
            "ModalBottomSheet does not jump when drag gesture ends",
            0.2,
            10,
            50,
            false,
        ),
        (
            "Verify that dragging past the bottom dismisses a persistent BottomSheet",
            0.7,
            10,
            50,
            false,
        ),
        (
            "Verify that a downwards fling dismisses a persistent BottomSheet",
            0.15,
            3,
            8,
            true,
        ),
    ];
    for (name, fraction, steps, step_ms, flick_closes) in rows {
        let (cx, _, events) = harness(cx, |dialog, events| {
            recorded(dialog, events).sheet(Placement::Bottom)
        });
        open(cx);
        let height = bounds(cx, "dialog-0").size.height;
        let handle = bounds(cx, "sheet-handle-0");
        let target = cx.update(|_, cx| cx.theme().size.min_touch_target);
        assert_eq!(handle.size.height, target, "{name}: the handle's hit area");
        let start = handle.center();
        touch(cx, TouchPhase::Started, start, Duration::ZERO);
        let distance = height * fraction;
        for step in 1..=steps {
            let at = start + point(px(0.), distance * (step as f32 / steps as f32));
            touch(cx, TouchPhase::Moved, at, Duration::from_millis(step_ms));
        }
        let moved = bounds(cx, "dialog-0").top() - (px(600.) - height);
        assert!(
            (moved - distance).abs() < px(1.),
            "{name}: the sheet follows the finger ({moved:?} of {distance:?})"
        );
        let end = start + point(px(0.), distance);
        touch(cx, TouchPhase::Ended, end, Duration::from_millis(step_ms));
        settle(cx);
        let closes = flick_closes || fraction > 0.5;
        assert_eq!(!shown(cx), closes, "{name}");
        let expected: &[CloseReason] = if closes { &[CloseReason::Drag] } else { &[] };
        assert_eq!(*events.borrow(), expected, "{name}");
        if !closes {
            let bottom = bounds(cx, "dialog-0").bottom();
            // Layout rounds to the half pixel.
            assert!(
                (bottom - px(600.)).abs() < px(1.),
                "{name}: back in place ({bottom:?})"
            );
        }
    }
}

/// A mouse drags the handle the same way.
#[gpui::test]
fn a_mouse_drags_a_bottom_sheet_closed(cx: &mut TestAppContext) {
    let (cx, _, events) = harness(cx, |dialog, events| {
        recorded(dialog, events).sheet(Placement::Bottom)
    });
    open(cx);
    let height = bounds(cx, "dialog-0").size.height;
    let start = bounds(cx, "sheet-handle-0").center();
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, Modifiers::default());
    draw(cx);
    for step in 1..=10 {
        cx.executor().advance_clock(Duration::from_millis(50));
        let at = start + point(px(0.), height * 0.08 * step as f32);
        cx.simulate_mouse_move(at, Some(gpui::MouseButton::Left), Modifiers::default());
        draw(cx);
    }
    let end = start + point(px(0.), height * 0.8);
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, Modifiers::default());
    settle(cx);
    assert!(!shown(cx));
    assert_eq!(*events.borrow(), [CloseReason::Drag]);
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.dialog` for every presentation and one for the
/// dialog's presentation take effect, another presentation's row does not, and the app's own row beats the sheet.
/// (name, sheet, the app's row, the surface's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    type Sheet = fn(crate::ThemeStyles) -> crate::ThemeStyles;
    fn every(s: crate::ThemeStyles) -> crate::ThemeStyles {
        crate::ThemeStyles {
            dialog: s
                .dialog
                .all(|s| s.part(DialogPart::Surface, |s| s.w(px(300.)))),
            ..s
        }
    }
    let rows: [(&str, Sheet, bool, f32); 4] = [
        ("a row for every presentation", every, false, 300.),
        (
            "a row for a centred dialog",
            |s| {
                let s = every(s);
                crate::ThemeStyles {
                    dialog: s.dialog.variant(Presentation::Center, |s| {
                        s.part(DialogPart::Surface, |s| s.w(px(340.)))
                    }),
                    ..s
                }
            },
            false,
            340.,
        ),
        (
            "a sheet's row leaves a centred dialog",
            |s| {
                let s = every(s);
                crate::ThemeStyles {
                    dialog: s
                        .dialog
                        .variant(Presentation::Sheet(Placement::Bottom), |s| {
                            s.part(DialogPart::Surface, |s| s.w(px(340.)))
                        }),
                    ..s
                }
            },
            false,
            300.,
        ),
        ("the app's row beats the sheet", every, true, 360.),
    ];
    for (name, sheet, own, width) in rows {
        let (cx, _, _) = harness(cx, move |dialog, events| {
            let dialog = recorded(dialog, events);
            match own {
                true => dialog.part(DialogPart::Surface, |s| s.w(px(360.))),
                false => dialog,
            }
        });
        redraw_with_sheet(cx, sheet);
        open(cx);
        assert_eq!(bounds(cx, "dialog-0").size.width, px(width), "{name}");
    }
}
