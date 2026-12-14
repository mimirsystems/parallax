//! The date picker (gpui-base's file has no tests): WAI-ARIA date picker dialog rows (open by Enter, Space, click or
//! tap; keyboard pick closes and returns focus; Escape closes and returns focus), ranges, disabled, and the tree.

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    Context, Entity, FocusHandle, IntoElement, Modifiers, Render, Subscription, TestAppContext,
    VisualTestContext, Window, accesskit::Action as A11yAction, accesskit::Role as A11yRole, div,
};
use jiff::civil::{Time, date};

use super::*;
use crate::{
    CalendarPart, CalendarView, State,
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
};

struct PickerHarness {
    picker: Entity<DatePickerState>,
    disabled: bool,
    events: Rc<RefCell<Vec<Date>>>,
    _subscription: Subscription,
}

impl Render for PickerHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            DatePicker::new("due", &self.picker)
                .label("Due date")
                .disabled(self.disabled),
        )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Lets the popover's open or close motion finish, then draws.
fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    draw(cx);
    draw(cx);
}

fn harness(
    cx: &mut TestAppContext,
    range: bool,
    disabled: bool,
) -> (Entity<PickerHarness>, &mut VisualTestContext) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let picker = cx.new(|cx| {
            let mut state = if range {
                DatePickerState::range(window, cx)
            } else {
                DatePickerState::new(window, cx)
            };
            state.set_date(
                if range {
                    Date::Range(None, None)
                } else {
                    date(2026, 9, 7).into()
                },
                window,
                cx,
            );
            state
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.subscribe(&picker, {
            let events = events.clone();
            move |_, _, event: &DatePickerEvent, _| {
                let DatePickerEvent::Change(date) = event;
                events.borrow_mut().push(date.date());
            }
        });
        PickerHarness {
            picker,
            disabled,
            events,
            _subscription: subscription,
        }
    });
    draw(cx);
    (view, cx)
}

fn picker(view: &Entity<PickerHarness>, cx: &mut VisualTestContext) -> Entity<DatePickerState> {
    view.read_with(cx, |h, _| h.picker.clone())
}

/// A date the bounds refuse refuses the time of day with it: the value changes whole or not at all.
#[gpui::test]
fn a_refused_date_time_keeps_the_old_time(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, false);
    let picker = picker(&view, cx);
    let before = cx.update(|_, cx| picker.read(cx).time_field().read(cx).time(cx));
    cx.update(|window, cx| {
        picker.update(cx, |p, cx| {
            p.set_bounds(
                DateBounds::new(Some(date(2026, 1, 1)), Some(date(2026, 12, 31))),
                cx,
            );
            p.set_date_time(date(2027, 1, 1).at(13, 45, 0, 0), window, cx);
        });
    });
    assert_eq!(
        picker.read_with(cx, |p, _| p.date()),
        Date::from(date(2026, 9, 7)),
        "the refused date stays the old one"
    );
    let after = cx.update(|_, cx| picker.read(cx).time_field().read(cx).time(cx));
    assert_eq!(after, before, "the refused time stays the old one");
}

fn calendar_focus(view: &Entity<PickerHarness>, cx: &mut VisualTestContext) -> FocusHandle {
    let picker = picker(view, cx);
    cx.update(|_, cx| picker.read(cx).calendar().read(cx).focus_handle.clone())
}

fn trigger_center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    cx.debug_bounds("date-picker-trigger")
        .expect("the trigger is drawn")
        .center()
}

/// Moves focus to the trigger, the window's only tab stop, as Tab does (the window has no `Root` binding it).
fn focus_trigger(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
}

/// Every way to open: Enter, Space, a click, a tap. Each opens the dialog with focus on the calendar.
#[gpui::test]
fn every_input_opens_the_calendar(cx: &mut TestAppContext) {
    for input in ["enter", "space", "click", "tap"] {
        let (view, cx) = harness(cx, false, false);
        focus_trigger(cx);
        match input {
            "click" => {
                let at = trigger_center(cx);
                cx.simulate_click(at, Modifiers::default());
            }
            "tap" => {
                let at = trigger_center(cx);
                tap(cx, at);
            }
            key => cx.simulate_keystrokes(key),
        }
        draw(cx);
        let picker = picker(&view, cx);
        assert!(picker.read_with(cx, |p, _| p.is_open()), "{input}");
        let focus = calendar_focus(&view, cx);
        cx.update(|window, _| assert!(focus.is_focused(window), "{input}: the calendar has focus"));
    }
}

/// The dialog keys: arrows move, Enter picks, the picker closes, emits the value and gives focus back to the
/// trigger, which shows the new value.
#[gpui::test]
fn a_keyboard_pick_closes_and_returns_focus(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, false);
    focus_trigger(cx);
    let trigger = cx
        .update(|window, cx| window.focused(cx))
        .expect("the trigger has focus");
    cx.simulate_keystrokes("enter");
    draw(cx);
    cx.simulate_keystrokes("right down enter");
    settle(cx);
    let picker = picker(&view, cx);
    assert!(!picker.read_with(cx, |p, _| p.is_open()));
    let picked = date(2026, 9, 15);
    assert_eq!(picker.read_with(cx, |p, _| p.date()), picked.into());
    assert_eq!(
        view.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![picked.into()]
    );
    cx.update(|window, _| assert!(trigger.is_focused(window), "focus returns to the trigger"));
    assert!(
        cx.debug_bounds("calendar-day-2026-09-15").is_none(),
        "the calendar is gone"
    );
}

/// Escape closes without picking and gives focus back to the trigger; reopening starts on the value again.
#[gpui::test]
fn escape_closes_and_returns_focus(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, false);
    focus_trigger(cx);
    let trigger = cx
        .update(|window, cx| window.focused(cx))
        .expect("the trigger has focus");
    cx.simulate_keystrokes("enter pagedown escape");
    settle(cx);
    let picker = picker(&view, cx);
    assert!(!picker.read_with(cx, |p, _| p.is_open()));
    assert_eq!(
        picker.read_with(cx, |p, _| p.date()),
        date(2026, 9, 7).into()
    );
    assert!(view.read_with(cx, |h, _| h.events.borrow().is_empty()));
    cx.update(|window, _| assert!(trigger.is_focused(window)));

    cx.simulate_keystrokes("enter");
    draw(cx);
    let day = picker.read_with(cx, |p, cx| p.calendar().read(cx).keyboard_day());
    assert_eq!(day, date(2026, 9, 7), "reopening starts on the value");
}

/// A range picker stays open after the first end and closes on the second.
#[gpui::test]
fn a_range_picker_closes_on_the_second_end(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, true, false);
    let picker = picker(&view, cx);
    // Bounds in September 2026: the empty picker opens on the month nearest today inside them.
    picker.update(cx, |p, cx| {
        let bounds = DateBounds::new(Some(date(2026, 9, 1)), Some(date(2026, 9, 30)));
        p.set_bounds(bounds, cx);
    });
    let at = trigger_center(cx);
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    for (day, open) in [(date(2026, 9, 3), true), (date(2026, 9, 9), false)] {
        let at = cx
            .debug_bounds(format!("calendar-day-{day}").leak())
            .expect("the day is drawn")
            .center();
        cx.simulate_click(at, Modifiers::default());
        settle(cx);
        assert_eq!(picker.read_with(cx, |p, _| p.is_open()), open, "{day}");
    }
    let range = Date::Range(Some(date(2026, 9, 3)), Some(date(2026, 9, 9)));
    assert_eq!(
        view.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![range]
    );
}

/// A disabled picker opens by no input.
#[gpui::test]
fn a_disabled_picker_stays_closed(cx: &mut TestAppContext) {
    let (view, cx) = harness(cx, false, true);
    let at = trigger_center(cx);
    cx.simulate_click(at, Modifiers::default());
    tap(cx, at);
    focus_trigger(cx);
    cx.simulate_keystrokes("enter space");
    draw(cx);
    assert!(!picker(&view, cx).read_with(cx, |p, _| p.is_open()));
}

/// Screen readers: the trigger is a combo box named by label and value, offering Click, expanded while open; the
/// popover is a dialog named by the label, holding the month grid.
#[gpui::test]
fn the_accessibility_tree_shows_trigger_and_dialog(cx: &mut TestAppContext) {
    let (_, cx) = harness(cx, false, false);
    cx.simulate_a11y_activation();
    draw(cx);
    let tree = |cx: &mut VisualTestContext| -> HashMap<_, _> {
        cx.a11y_tree_updates()
            .into_iter()
            .flat_map(|u| u.nodes)
            .collect()
    };
    let nodes = tree(cx);
    let (_, trigger) = nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Due date, 2026-09-07"))
        .expect("the trigger");
    assert_eq!(trigger.role(), A11yRole::ComboBox);
    assert_eq!(trigger.is_expanded(), Some(false));
    assert!(
        trigger.supports_action(A11yAction::Click),
        "a screen reader can open it"
    );

    let at = trigger_center(cx);
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    let nodes = tree(cx);
    let trigger = nodes
        .values()
        .find(|n| n.role() == A11yRole::ComboBox)
        .map(|n| n.is_expanded());
    assert_eq!(trigger, Some(Some(true)));
    let dialog = nodes
        .values()
        .find(|n| n.role() == A11yRole::Dialog)
        .map(|n| n.label());
    assert_eq!(dialog, Some(Some("Due date")));
    assert!(
        nodes
            .values()
            .any(|n| n.role() == A11yRole::Grid && n.label() == Some("September 2026"))
    );
}

/// A picker drawn with `build` applied (cleanable, presets, typed entry, labels), its events recorded.
struct Configured {
    picker: Entity<DatePickerState>,
    build: Build,
    events: Rc<RefCell<Vec<Date>>>,
    _subscription: Subscription,
}

impl Render for Configured {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.build)(
            DatePicker::new("due", &self.picker)
                .label("Due date")
                .accessibility_id("due"),
        ))
    }
}

fn configured(
    cx: &mut TestAppContext,
    value: Date,
    build: Build,
) -> (Entity<Configured>, &mut VisualTestContext) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let picker = cx.new(|cx| {
            let mut state = match value {
                Date::Single(_) => DatePickerState::new(window, cx),
                Date::Range(..) => DatePickerState::range(window, cx),
            };
            state.set_date(value, window, cx);
            state
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.subscribe(&picker, {
            let events = events.clone();
            move |_, _, DatePickerEvent::Change(date): &DatePickerEvent, _| {
                events.borrow_mut().push(date.date())
            }
        });
        Configured {
            picker,
            build,
            events,
            _subscription: subscription,
        }
    });
    draw(cx);
    (view, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
}

fn nodes(cx: &mut VisualTestContext) -> HashMap<gpui::accesskit::NodeId, gpui::accesskit::Node> {
    cx.a11y_tree_updates()
        .into_iter()
        .flat_map(|u| u.nodes)
        .collect()
}

fn node_by_id<'a>(
    nodes: &'a HashMap<gpui::accesskit::NodeId, gpui::accesskit::Node>,
    id: &str,
) -> Option<&'a gpui::accesskit::Node> {
    nodes.values().find(|n| n.author_id() == Some(id))
}

/// Gap: the first pick of a new range overwrote the committed range, and Escape left a half range with no event.
/// Rows: (name, keys after opening): the committed value stays, no event fires, the calendar shows it again.
#[gpui::test]
fn an_unfinished_range_keeps_the_committed_value(cx: &mut TestAppContext) {
    let committed = Date::Range(Some(date(2026, 9, 3)), Some(date(2026, 9, 9)));
    let rows = [
        ("escape after one end", "enter right enter escape"),
        ("escape after paging", "enter pagedown escape"),
    ];
    for (name, keys) in rows {
        let (view, cx) = configured(cx, committed, |p| p);
        focus_trigger(cx);
        cx.simulate_keystrokes(keys);
        settle(cx);
        let picker = view.read_with(cx, |v, _| v.picker.clone());
        assert_eq!(picker.read_with(cx, |p, _| p.date()), committed, "{name}");
        let draft = picker.read_with(cx, |p, cx| p.calendar().read(cx).date());
        assert_eq!(draft, committed, "{name}: the calendar shows it again");
        assert!(
            view.read_with(cx, |v, _| v.events.borrow().is_empty()),
            "{name}"
        );
    }
}

/// Gap: no way to clear. Rows: (name, cleanable, input, value after, events): the clear button and Delete or
/// Backspace on the trigger clear a cleanable picker only.
#[gpui::test]
fn a_cleanable_picker_clears(cx: &mut TestAppContext) {
    fn cleanable(p: DatePicker) -> DatePicker {
        p.cleanable(true)
    }
    fn plain(p: DatePicker) -> DatePicker {
        p
    }
    let value = Date::Single(Some(date(2026, 9, 7)));
    let empty = Date::Single(None);
    let rows: [(&str, Build, &str, Date, usize); 4] = [
        ("clear button", cleanable, "button", empty, 1),
        ("delete key", cleanable, "delete", empty, 1),
        ("backspace key", cleanable, "backspace", empty, 1),
        (
            "not cleanable: delete does nothing",
            plain,
            "delete",
            value,
            0,
        ),
    ];
    for (name, build, input, after, events) in rows {
        let (view, cx) = configured(cx, value, build);
        focus_trigger(cx);
        match input {
            "button" => {
                cx.simulate_a11y_activation();
                draw(cx);
                let nodes = nodes(cx);
                let clear = node_by_id(&nodes, "due-clear").expect("the clear button");
                assert_eq!(clear.label(), Some("Clear"), "{name}");
                let at = cx
                    .debug_bounds("date-picker-clear")
                    .expect("drawn")
                    .center();
                cx.simulate_click(at, Modifiers::default());
            }
            key => cx.simulate_keystrokes(key),
        }
        draw(cx);
        let picker = view.read_with(cx, |v, _| v.picker.clone());
        assert_eq!(picker.read_with(cx, |p, _| p.date()), after, "{name}");
        assert_eq!(
            view.read_with(cx, |v, _| v.events.borrow().len()),
            events,
            "{name}"
        );
    }
}

/// Gap: no presets. A preset press commits its value (single or range), emits it and closes.
#[gpui::test]
fn presets_commit_and_close(cx: &mut TestAppContext) {
    fn with_presets(p: DatePicker) -> DatePicker {
        p.presets([
            DateRangePreset::range("First week", date(2026, 9, 1), date(2026, 9, 7)),
            DateRangePreset::range("Bad order", date(2026, 9, 7), date(2026, 9, 1)),
        ])
    }
    let rows = [
        (
            "a range preset",
            "date-picker-preset-0",
            Date::Range(Some(date(2026, 9, 1)), Some(date(2026, 9, 7))),
            false,
        ),
        (
            "a reversed range is refused",
            "date-picker-preset-1",
            Date::Range(None, None),
            true,
        ),
    ];
    for (name, selector, after, open) in rows {
        let (view, cx) = configured(cx, Date::Range(None, None), with_presets);
        click(cx, "date-picker-trigger");
        click(cx, selector);
        settle(cx);
        let picker = view.read_with(cx, |v, _| v.picker.clone());
        assert_eq!(picker.read_with(cx, |p, _| p.date()), after, "{name}");
        assert_eq!(picker.read_with(cx, |p, _| p.is_open()), open, "{name}");
    }
}

/// Gap: the picker's calendar could not be localised. `calendar_label` and `day_name` reach the inner calendar.
#[gpui::test]
fn the_calendar_takes_the_pickers_labels(cx: &mut TestAppContext) {
    fn german(p: DatePicker) -> DatePicker {
        p.calendar_label(|kind, value| match kind {
            CalendarItemKind::MonthToggle if value == 9 => "September".into(),
            CalendarItemKind::Previous => "Zurück".into(),
            _ => value.to_string().into(),
        })
        .day_name(|d| format!("{}.{}.{}", d.day(), d.month(), d.year()).into())
    }
    let (_, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), german);
    cx.simulate_a11y_activation();
    click(cx, "date-picker-trigger");
    let nodes = nodes(cx);
    let label = |id: &str| node_by_id(&nodes, id).and_then(|n| n.label().map(str::to_owned));
    assert_eq!(label("due-calendar-prev").as_deref(), Some("Zurück"));
    assert_eq!(
        label("due-calendar-2026-09-15").as_deref(),
        Some("15.9.2026")
    );
}

/// Gap: no typed entry. With `DateEntry::Field` the date is typed into segments: a complete allowed date commits
/// (and shows in the calendar), one outside the bounds stays uncommitted and reads invalid. Rows: (name, typed,
/// committed value after, invalid).
#[gpui::test]
fn typed_dates_commit_inside_the_bounds(cx: &mut TestAppContext) {
    fn typed(p: DatePicker) -> DatePicker {
        p.entry(DateEntry::Field)
    }
    let rows = [
        (
            "a date inside",
            "20261224",
            Date::Single(Some(date(2026, 12, 24))),
            false,
        ),
        (
            "a date past max",
            "20270105",
            Date::Single(Some(date(2026, 9, 7))),
            true,
        ),
    ];
    for (name, keys, after, invalid) in rows {
        let (view, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), typed);
        let picker = view.read_with(cx, |v, _| v.picker.clone());
        picker.update(cx, |p, cx| {
            let bounds = DateBounds::new(Some(date(2026, 1, 1)), Some(date(2026, 12, 31)));
            p.set_bounds(bounds, cx);
        });
        let field = picker.read_with(cx, |p, _| p.fields()[0].clone());
        cx.update(|window, cx| {
            let focus = field.read(cx).focus_handle(cx);
            focus.focus(window, cx)
        });
        cx.simulate_a11y_activation();
        draw(cx);
        cx.simulate_input(keys);
        draw(cx);
        assert_eq!(picker.read_with(cx, |p, _| p.date()), after, "{name}");
        let draft = picker.read_with(cx, |p, cx| p.calendar().read(cx).date());
        assert_eq!(draft, after, "{name}: the calendar follows");
        let nodes = nodes(cx);
        let day = node_by_id(&nodes, "due-field-day").expect("the day segment");
        assert_eq!(day.invalid().is_some(), invalid, "{name}");
        assert_eq!(day.role(), A11yRole::SpinButton, "{name}");
    }
}

/// A pick in the calendar shows in the typed fields; the calendar button opens it.
#[gpui::test]
fn a_calendar_pick_fills_the_fields(cx: &mut TestAppContext) {
    fn typed(p: DatePicker) -> DatePicker {
        p.entry(DateEntry::Field)
    }
    let (view, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), typed);
    click(cx, "date-picker-trigger");
    click(cx, "calendar-day-2026-09-20");
    settle(cx);
    let picker = view.read_with(cx, |v, _| v.picker.clone());
    let field = picker.read_with(cx, |p, cx| p.fields()[0].read(cx).date(cx));
    assert_eq!(field, Some(date(2026, 9, 20)));
}

/// Gap: no year range or bounds on the picker. `set_year_range` and `bounds` reach the calendar.
#[gpui::test]
fn the_picker_forwards_year_range_and_bounds(cx: &mut TestAppContext) {
    let (view, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), |p| p);
    let picker = view.read_with(cx, |v, _| v.picker.clone());
    let bounds = DateBounds::new(Some(date(2020, 1, 1)), None);
    picker.update(cx, |p, cx| {
        p.set_year_range((2010, 2030), cx);
        p.set_bounds(bounds, cx);
    });
    picker.update(cx, |p, cx| {
        p.calendar().update(cx, |c, _| {
            assert_eq!(c.date_bounds(), bounds);
            c.set_view(CalendarView::Year);
            assert_eq!(c.years_on_page().first(), Some(&2020));
        })
    });
}

/// The styling contract (docs/widgets-styling.md): (a) a root style, (b) a part style, (c) a part × state style
/// (the trigger while open), a customised calendar part and the value slot, read from layout. Rows: (name, build,
/// open first, selector, expected width).
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    use gpui::{IntoElement as _, px};
    let rows: [(&str, Build, bool, &'static str, f32); 5] = [
        ("root width", |p| p.w(px(400.)), false, "date-picker", 400.),
        (
            "the trigger",
            |p| p.part(DatePickerPart::Trigger, |s| s.w(px(260.))),
            false,
            "date-picker-trigger",
            260.,
        ),
        (
            "the trigger while open",
            |p| p.part_state(DatePickerPart::Trigger, State::Selected, |s| s.w(px(280.))),
            true,
            "date-picker-trigger",
            280.,
        ),
        (
            "the calendar's day box, through `calendar`",
            |p| p.calendar(|c| c.part(CalendarPart::Day, |s| s.size(px(30.)))),
            true,
            "calendar-day-box-2026-09-15",
            30.,
        ),
        (
            "the value slot",
            |p| {
                p.value(|_, _, _| {
                    div()
                        .debug_selector(|| "value-slot".into())
                        .w(px(90.))
                        .into_any_element()
                })
            },
            false,
            "value-slot",
            90.,
        ),
    ];
    for (name, build, open, selector, width) in rows {
        let (_, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), build);
        if open {
            click(cx, "date-picker-trigger");
        }
        let bounds = cx.debug_bounds(selector).expect(selector);
        assert!(
            // A button's root adds its focus ring's width on each side.
            bounds.size.width >= px(width) && bounds.size.width <= px(width + 4.),
            "{name}: {bounds:?}"
        );
    }
}

/// (d) The open motion: a long `open` transition is still running after the theme's would have ended.
#[gpui::test]
fn an_open_motion_override_takes_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, bool); 2] = [
        ("the theme's fade", |p| p, false),
        (
            "a ten-second fade",
            |p| {
                p.motion(|m| {
                    m.open(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (name, build, animating) in rows {
        let (_, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), build);
        click(cx, "date-picker-trigger");
        cx.executor().advance_clock(Duration::from_millis(300));
        draw(cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        draw(cx);
        let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(frames > 0, animating, "{name}");
    }
}

/// A builder applied to the widget under test.
type Build = fn(DatePicker) -> DatePicker;

/// A picker in a `Root` window (sheets need one), `width` wide, drawn with `build` and set up by `setup`.
struct Rooted {
    picker: Entity<DatePickerState>,
    build: Build,
}

impl Render for Rooted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.build)(
            DatePicker::new("due", &self.picker)
                .label("Due date")
                .accessibility_id("due"),
        ))
    }
}

type Setup = fn(DatePickerState, &mut Context<DatePickerState>) -> DatePickerState;

fn rooted(
    cx: &mut TestAppContext,
    width: f32,
    setup: Setup,
    build: Build,
) -> (
    Entity<DatePickerState>,
    Rc<RefCell<Vec<DateTime>>>,
    &mut VisualTestContext,
) {
    cx.update(init_with_theme);
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    let (root, cx) = cx.add_window_view(move |window, cx| {
        let picker = cx.new(|cx| {
            let mut state = setup(DatePickerState::new(window, cx), cx);
            state.set_date(date(2026, 9, 7), window, cx);
            state
        });
        cx.subscribe(
            &picker,
            move |_, _, DatePickerEvent::Change(value): &DatePickerEvent, _| {
                recorded.borrow_mut().push(*value)
            },
        )
        .detach();
        let view = cx.new(|_| Rooted { picker, build });
        crate::Root::new(view, window, cx)
    });
    cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(800.)));
    draw(cx);
    let view = root.read_with(cx, |root, _| root.view().clone());
    let view = view.downcast::<Rooted>().expect("the rooted view");
    let picker = view.read_with(cx, |v, _| v.picker.clone());
    (picker, events, cx)
}

fn minutes(state: DatePickerState, cx: &mut Context<DatePickerState>) -> DatePickerState {
    state
        .granularity(Granularity::Minute, cx)
        .default_time(Time::constant(9, 0, 0, 0), cx)
}

/// (1) Date and time: with a minute granularity the popup shows a time row; a day pick commits with the default time
/// and stays open, typed time commits with the date, a second press on the picked day closes; the trigger shows both.
#[gpui::test]
fn a_time_granularity_edits_the_time_in_the_popup(cx: &mut TestAppContext) {
    let (picker, events, cx) = rooted(cx, 1000., minutes, |p| {
        p.presentation(PickerPresentation::Popover)
    });
    click(cx, "date-picker-trigger");
    click(cx, "calendar-day-2026-09-20");
    assert!(
        picker.read_with(cx, |p, _| p.is_open()),
        "a day pick keeps it open"
    );
    let at = |h, m| Some(date(2026, 9, 20).to_datetime(Time::constant(h, m, 0, 0)));
    assert_eq!(
        events.borrow().last().copied(),
        Some(DateTime::Single(at(9, 0)))
    );
    let field = picker.read_with(cx, |p, _| p.time_field().clone());
    cx.update(|window, cx| {
        let focus = field.read(cx).focus_handle(cx);
        focus.focus(window, cx);
    });
    cx.simulate_input("1430");
    draw(cx);
    assert_eq!(
        events.borrow().last().copied(),
        Some(DateTime::Single(at(14, 30)))
    );
    click(cx, "calendar-day-2026-09-20");
    settle(cx);
    assert!(
        !picker.read_with(cx, |p, _| p.is_open()),
        "the picked day again closes it"
    );
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = nodes(cx);
    let trigger = node_by_id(&nodes, "due").and_then(|n| n.label().map(str::to_owned));
    assert_eq!(trigger.as_deref(), Some("Due date, 2026-09-20 14:30"));
}

/// Granularity → the time field's segments and the trigger's format. Rows: (granularity, cycle, format).
#[test]
fn granularity_sets_precision_and_format() {
    let rows = [
        (Granularity::Day, None),
        (Granularity::Hour, Some(TimePrecision::Hour)),
        (Granularity::Minute, Some(TimePrecision::Minute)),
        (Granularity::Second, Some(TimePrecision::Second)),
    ];
    for (granularity, precision) in rows {
        assert_eq!(granularity.precision(), precision, "{granularity:?}");
    }
    assert_eq!(TimePrecision::Hour.format(HourCycle::H12), "%I:00 %p");
    assert_eq!(
        TimePrecision::Hour.truncate(Time::constant(9, 41, 7, 0)),
        Time::constant(9, 0, 0, 0)
    );
}

/// Typed entry with a time: the time field sits beside the date field, and a typed time commits with the date.
#[gpui::test]
fn typed_entry_takes_a_time(cx: &mut TestAppContext) {
    let (picker, events, cx) = rooted(cx, 1000., minutes, |p| p.entry(DateEntry::Field));
    let field = picker.read_with(cx, |p, _| p.time_field().clone());
    cx.update(|window, cx| {
        let focus = field.read(cx).focus_handle(cx);
        focus.focus(window, cx);
    });
    draw(cx);
    cx.simulate_input("0815");
    draw(cx);
    let at = Some(date(2026, 9, 7).to_datetime(Time::constant(8, 15, 0, 0)));
    assert_eq!(events.borrow().last().copied(), Some(DateTime::Single(at)));
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = nodes(cx);
    assert!(
        node_by_id(&nodes, "due-time-hour").is_some(),
        "the time beside the date"
    );
}

/// A calendar and a time field in one focusable group, as a form lays them out.
struct Both {
    group: FocusHandle,
    calendar: Entity<CalendarState>,
    field: Entity<TimeFieldState>,
}

impl Render for Both {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("both")
            .role(Role::Group)
            .aria_label("Both")
            .track_focus(&self.group)
            .child(Calendar::new("calendar", &self.calendar))
            .child(TimeField::new("time", &self.field))
    }
}

/// The calendar's cursor day and the time field's hour both claim the active descendant. With a screen reader on,
/// only the claim of the widget that has focus counts: focus on a group around both made two claims in one frame,
/// which panicked in debug builds. Rows: (focus, the role of the node the tree reports as focused).
#[gpui::test]
fn the_calendar_and_time_field_claim_the_active_descendant_by_focus(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(|window, cx| Both {
        group: cx.focus_handle(),
        calendar: cx.new(|cx| CalendarState::new(window, cx)),
        field: cx.new(|cx| TimeFieldState::new(window, cx)),
    });
    cx.simulate_a11y_activation();
    draw(cx);
    let (group, calendar, field) = view.read_with(cx, |v, cx| {
        (
            v.group.clone(),
            v.calendar.read(cx).focus_handle.clone(),
            v.field.read(cx).focus_handle(cx),
        )
    });
    let rows = [
        (group, A11yRole::Group),
        (field, A11yRole::SpinButton),
        (calendar, A11yRole::GridCell),
    ];
    for (focus, want) in rows {
        cx.update(|window, cx| focus.focus(window, cx));
        draw(cx);
        let update = cx.a11y_tree_updates().pop().expect("a tree update");
        let nodes: HashMap<_, _> = update.nodes.into_iter().collect();
        let role = nodes.get(&update.focus).map(|n| n.role());
        assert_eq!(role, Some(want));
    }
}

/// (2) The presentation table: (name, window width, touch, panel).
#[test]
fn compact_touch_screens_get_a_sheet() {
    use gpui::px;
    let rows = [
        ("phone, finger", px(390.), true, Panel::Sheet),
        ("phone-width window, mouse", px(390.), false, Panel::Popover),
        ("tablet, finger", px(820.), true, Panel::Popover),
        ("desktop, mouse", px(1440.), false, Panel::Popover),
    ];
    for (name, width, touch, panel) in rows {
        assert_eq!(auto_panel(width, touch), panel, "{name}");
    }
}

/// The sheet in a window: a tap on a compact window opens a bottom sheet (a dialog node) holding the calendar; a pick
/// commits and closes it; a mouse click there, or a forced popover, opens the popover.
#[gpui::test]
fn the_sheet_opens_by_the_table_and_closes_on_a_pick(cx: &mut TestAppContext) {
    fn plain(p: DatePicker) -> DatePicker {
        p
    }
    fn forced(p: DatePicker) -> DatePicker {
        p.presentation(PickerPresentation::Sheet)
    }
    fn none(state: DatePickerState, _: &mut Context<DatePickerState>) -> DatePickerState {
        state
    }
    let rows: [(&str, f32, Build, bool, Option<Panel>); 4] = [
        ("compact, tap", 390., plain, true, Some(Panel::Sheet)),
        ("compact, click", 390., plain, false, Some(Panel::Popover)),
        ("regular, tap", 1000., plain, true, Some(Panel::Popover)),
        (
            "forced sheet, click",
            1000.,
            forced,
            false,
            Some(Panel::Sheet),
        ),
    ];
    for (name, width, build, touch, panel) in rows {
        let (picker, events, cx) = rooted(cx, width, none, build);
        let at = trigger_center(cx);
        if touch {
            tap(cx, at);
        } else {
            cx.simulate_click(at, Modifiers::default());
        }
        settle(cx);
        assert_eq!(picker.read_with(cx, |p, _| p.panel()), panel, "{name}");
        if panel == Some(Panel::Sheet) {
            cx.simulate_a11y_activation();
            draw(cx);
            let nodes = nodes(cx);
            let sheet = node_by_id(&nodes, "due-sheet").map(|n| n.role());
            assert_eq!(sheet, Some(A11yRole::Dialog), "{name}");
            click(cx, "calendar-day-2026-09-20");
            settle(cx);
            assert_eq!(
                picker.read_with(cx, |p, _| p.panel()),
                None,
                "{name}: the pick closes it"
            );
            assert_eq!(
                events.borrow().last().map(DateTime::date),
                Some(date(2026, 9, 20).into()),
                "{name}"
            );
            assert!(
                cx.debug_bounds("calendar-day-2026-09-20").is_none(),
                "{name}: gone"
            );
        }
    }
}

/// (3) Escape in the month view steps back to the day view and the popup stays; a second Escape closes it, in the
/// popover and in the sheet.
#[gpui::test]
fn escape_steps_back_before_closing(cx: &mut TestAppContext) {
    fn popover(p: DatePicker) -> DatePicker {
        p.presentation(PickerPresentation::Popover)
    }
    fn sheet(p: DatePicker) -> DatePicker {
        p.presentation(PickerPresentation::Sheet)
    }
    fn none(state: DatePickerState, _: &mut Context<DatePickerState>) -> DatePickerState {
        state
    }
    for (name, build) in [("popover", popover as Build), ("sheet", sheet as Build)] {
        let (picker, _, cx) = rooted(cx, 1000., none, build);
        click(cx, "date-picker-trigger");
        settle(cx);
        click(cx, "calendar-MonthToggle");
        cx.simulate_keystrokes("escape");
        settle(cx);
        let view = picker.read_with(cx, |p, cx| p.calendar().read(cx).view());
        assert_eq!(view, CalendarView::Day, "{name}");
        assert!(
            picker.read_with(cx, |p, _| p.is_open()),
            "{name}: still open"
        );
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(!picker.read_with(cx, |p, _| p.is_open()), "{name}: closed");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.date_picker` takes effect, and the app's own row
/// beats it. (name, build, the trigger's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    use gpui::px;
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |p| p, 260.),
        (
            "the app's row beats it",
            |p| p.part(DatePickerPart::Trigger, |s| s.w(px(300.))),
            300.,
        ),
    ];
    for (name, build, width) in rows {
        let (_, cx) = configured(cx, Date::Single(Some(date(2026, 9, 7))), build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            date_picker: s
                .date_picker
                .part(DatePickerPart::Trigger, |s| s.w(px(260.))),
            ..s
        });
        let bounds = cx.debug_bounds("date-picker-trigger").expect("trigger");
        assert!(
            // A button's root adds its focus ring's width on each side.
            bounds.size.width >= px(width) && bounds.size.width <= px(width + 4.),
            "{name}: {bounds:?}"
        );
    }
}
