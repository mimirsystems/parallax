//! gpui-base's calendar tests, one per source test (named after it), plus the WAI-ARIA key table on the test
//! platform (month and year boundaries, leap years, first day of the week, right to left), disabled and min/max
//! dates, mouse and touch picks, and the accessibility tree (grid, rows, column headers, cells: selected, today,
//! disabled, the keyboard day as the focused node).

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, Render, Subscription, TestAppContext,
    VisualTestContext, Window,
    accesskit::{Node, NodeId, Role as A11yRole},
};
use jiff::civil::{self, Weekday, date};

use super::*;
use crate::{
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
};

struct EventHarness {
    calendar: Entity<CalendarState>,
    events: Rc<RefCell<Vec<Date>>>,
    first_day: Weekday,
    _subscription: Option<Subscription>,
}

impl EventHarness {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let calendar = cx.new(|cx| CalendarState::new(window, cx));
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut this = Self {
            calendar: calendar.clone(),
            events: events.clone(),
            first_day: Weekday::Sunday,
            _subscription: None,
        };
        this._subscription = Some(cx.subscribe(&calendar, move |_, _, event, _| {
            let CalendarEvent::Selected(date) = event;
            events.borrow_mut().push(*date);
        }));
        this
    }
}

impl Render for EventHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Calendar::new("calendar", &self.calendar)
                .first_day_of_week(self.first_day)
                .accessibility_id("cal"),
        )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// A drawn calendar showing `value`'s month, focused, with its harness.
fn harness(
    cx: &mut TestAppContext,
    value: Date,
) -> (
    Entity<EventHarness>,
    Entity<CalendarState>,
    &mut VisualTestContext,
) {
    cx.update(init_with_theme);
    let (harness, cx) = cx.add_window_view(EventHarness::new);
    let calendar = harness.read_with(cx, |h, _| h.calendar.clone());
    cx.update(|window, cx| {
        calendar.update(cx, |s, _| s.apply_date(value));
        let focus = calendar.read(cx).focus_handle.clone();
        focus.focus(window, cx);
    });
    draw(cx);
    (harness, calendar, cx)
}

/// A day cell's debug selector (`debug_bounds` takes `'static` names).
fn day_selector(day: civil::Date) -> &'static str {
    format!("calendar-day-{day}").leak()
}

fn state(cx: &mut TestAppContext, date: Date) -> Entity<CalendarState> {
    let (state, _) = cx.add_window_view(CalendarState::new);
    state.update(cx, |state, _| {
        state.date = date;
    });
    state
}

#[gpui::test]
fn calendar_keyboard_moves_pages_and_selects(cx: &mut TestAppContext) {
    let (state, cx) = cx.add_window_view(CalendarState::new);
    cx.update(|_, cx| {
        state.update(cx, |s, cx| {
            s.apply_date(Date::Single(Some(date(2026, 1, 30))));
            let (first, ltr) = (Weekday::Sunday, LayoutDirection::Ltr);
            assert!(s.handle_key("right", false, first, ltr, cx));
            assert!(s.handle_key("right", false, first, ltr, cx));
            assert_eq!(s.keyboard_day(), date(2026, 2, 1));
            assert_eq!((s.current_year(), s.current_month()), (2026, 2));
            assert!(s.handle_key("up", false, first, ltr, cx));
            assert_eq!(s.keyboard_day(), date(2026, 1, 25));
            assert!(s.handle_key("pagedown", false, first, ltr, cx));
            assert_eq!(s.keyboard_day(), date(2026, 2, 25));
            assert!(s.handle_key("pageup", true, first, ltr, cx));
            assert_eq!(s.keyboard_day(), date(2025, 2, 25));
            assert!(s.handle_key("home", false, first, ltr, cx));
            assert_eq!(s.keyboard_day().weekday(), Weekday::Sunday);
            assert!(s.handle_key("end", false, first, ltr, cx));
            assert_eq!(s.keyboard_day().weekday(), Weekday::Saturday);
            let day = s.keyboard_day();
            assert!(s.handle_key("enter", false, first, ltr, cx));
            assert_eq!(s.date(), Date::Single(Some(day)));
            assert!(!s.handle_key("a", false, first, ltr, cx));
            s.set_view(CalendarView::Month);
            assert!(
                s.handle_key("right", false, first, ltr, cx),
                "the month view takes the arrows too"
            );
        })
    });
}

/// The WAI-ARIA date picker grid keys, typed into a focused calendar on the test platform: (name, keyboard day,
/// keystroke, first day of the week, direction) → the new keyboard day, whose month the calendar then shows.
#[gpui::test]
fn day_keys_follow_the_wai_aria_table(cx: &mut TestAppContext) {
    use LayoutDirection::{Ltr, Rtl};
    use Weekday::{Monday, Sunday};
    let rows = [
        (
            "left crosses into the previous month",
            date(2026, 3, 1),
            "left",
            Sunday,
            Ltr,
            date(2026, 2, 28),
        ),
        (
            "right crosses into the next year",
            date(2025, 12, 31),
            "right",
            Sunday,
            Ltr,
            date(2026, 1, 1),
        ),
        (
            "up is a week back across the year",
            date(2026, 1, 3),
            "up",
            Sunday,
            Ltr,
            date(2025, 12, 27),
        ),
        (
            "down is a week on through a leap day",
            date(2024, 2, 26),
            "down",
            Sunday,
            Ltr,
            date(2024, 3, 4),
        ),
        (
            "home goes to Sunday",
            date(2026, 12, 2),
            "home",
            Sunday,
            Ltr,
            date(2026, 11, 29),
        ),
        (
            "end goes to Saturday",
            date(2026, 12, 2),
            "end",
            Sunday,
            Ltr,
            date(2026, 12, 5),
        ),
        (
            "home goes to Monday when weeks start Monday",
            date(2026, 12, 2),
            "home",
            Monday,
            Ltr,
            date(2026, 11, 30),
        ),
        (
            "end goes to Sunday when weeks start Monday",
            date(2026, 12, 2),
            "end",
            Monday,
            Ltr,
            date(2026, 12, 6),
        ),
        (
            "home on the first day stays",
            date(2026, 11, 29),
            "home",
            Sunday,
            Ltr,
            date(2026, 11, 29),
        ),
        (
            "page up clamps to the leap day",
            date(2024, 3, 31),
            "pageup",
            Sunday,
            Ltr,
            date(2024, 2, 29),
        ),
        (
            "page up clamps to February 28",
            date(2023, 3, 31),
            "pageup",
            Sunday,
            Ltr,
            date(2023, 2, 28),
        ),
        (
            "page down clamps to the month's end",
            date(2026, 1, 31),
            "pagedown",
            Sunday,
            Ltr,
            date(2026, 2, 28),
        ),
        (
            "page down crosses the year",
            date(2025, 12, 15),
            "pagedown",
            Sunday,
            Ltr,
            date(2026, 1, 15),
        ),
        (
            "shift page up leaves a leap day",
            date(2024, 2, 29),
            "shift-pageup",
            Sunday,
            Ltr,
            date(2023, 2, 28),
        ),
        (
            "shift page down leaves a leap day",
            date(2024, 2, 29),
            "shift-pagedown",
            Sunday,
            Ltr,
            date(2025, 2, 28),
        ),
        (
            "shift page down into a leap year",
            date(2023, 2, 28),
            "shift-pagedown",
            Sunday,
            Ltr,
            date(2024, 2, 28),
        ),
        (
            "left is the next day right to left",
            date(2026, 12, 2),
            "left",
            Sunday,
            Rtl,
            date(2026, 12, 3),
        ),
        (
            "right is the previous day right to left",
            date(2026, 12, 1),
            "right",
            Sunday,
            Rtl,
            date(2026, 11, 30),
        ),
    ];
    for (name, start, keys, first_day, direction, expected) in rows {
        let (harness, calendar, cx) = harness(cx, Date::Single(Some(start)));
        cx.update(|_, cx| direction.set_global(cx));
        harness.update(cx, |h, cx| {
            h.first_day = first_day;
            cx.notify();
        });
        draw(cx);
        cx.simulate_keystrokes(keys);
        draw(cx);
        let (day, shown) = calendar.read_with(cx, |s, _| {
            (s.keyboard_day(), (s.current_year(), s.current_month()))
        });
        assert_eq!(day, expected, "{name}");
        assert_eq!(
            shown,
            (i32::from(expected.year()), expected.month() as u8),
            "{name}: shows the month"
        );
        assert_eq!(
            calendar.read_with(cx, |s, _| s.date()),
            Date::Single(Some(start)),
            "{name}: moving selects nothing"
        );
    }
}

/// The calendar is one tab stop: Tab reaches it (then the arrows move inside).
#[gpui::test]
fn tab_reaches_the_calendar(cx: &mut TestAppContext) {
    let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 9, 7))));
    cx.update(|window, cx| window.blur(cx));
    cx.update(|window, cx| window.focus_next(cx));
    let focus = calendar.read_with(cx, |s, _| s.focus_handle.clone());
    cx.update(|window, _| assert!(focus.is_focused(window)));
}

/// Enter and Space select the keyboard day and emit it; a disabled day is not selected. `web-enter` is Enter as
/// gpui_web sends it, with no `key_char` (so `is_ime_in_progress` reads it as composing).
#[gpui::test]
fn enter_and_space_select_the_keyboard_day(cx: &mut TestAppContext) {
    let rows = [
        ("enter", date(2026, 5, 11), true),
        ("space", date(2026, 5, 11), true),
        ("web-enter", date(2026, 5, 11), true),
        ("enter", date(2026, 5, 9), false), // a Saturday: disabled below
    ];
    for (key, day, selects) in rows {
        let (harness, calendar, cx) = harness(cx, Date::Single(None));
        calendar.update(cx, |s, _| {
            s.disabled_matcher = Some(Rc::new(Matcher::DayOfWeek(vec![0, 6])));
            s.focus_day(day);
        });
        draw(cx);
        match key {
            "web-enter" => cx.simulate_event(gpui::KeyDownEvent {
                keystroke: gpui::Keystroke {
                    modifiers: Modifiers::default(),
                    key: "enter".into(),
                    key_char: None,
                },
                is_held: false,
                prefer_character_input: false,
            }),
            _ => cx.simulate_keystrokes(key),
        }
        draw(cx);
        let expected = if selects {
            Date::Single(Some(day))
        } else {
            Date::Single(None)
        };
        assert_eq!(
            calendar.read_with(cx, |s, _| s.date()),
            expected,
            "{key} {day}"
        );
        let events = harness.read_with(cx, |h, _| h.events.borrow().clone());
        assert_eq!(events.len(), usize::from(selects), "{key} {day}");
    }
}

#[test]
fn keys_outside_the_table_are_left_alone() {
    for key in ["a", "tab", "escape", "backspace"] {
        assert_eq!(key_move(key, false), None, "{key}");
    }
    assert_eq!(key_move("pageup", true), Some(KeyMove::Months(-12)));
    assert_eq!(key_move("left", true), Some(KeyMove::Across(-1)));
}

/// Disabled dates and a minimum and maximum: (name, matcher, date) → disabled.
#[test]
fn matchers_disable_dates() {
    let (min, max) = (date(2026, 3, 10), date(2026, 3, 20));
    let rows: [(&str, Matcher, civil::Date, bool); 10] = [
        (
            "before the minimum",
            Matcher::interval(Some(min), Some(max)),
            date(2026, 3, 9),
            true,
        ),
        (
            "the minimum",
            Matcher::interval(Some(min), Some(max)),
            min,
            false,
        ),
        (
            "the maximum",
            Matcher::interval(Some(min), Some(max)),
            max,
            false,
        ),
        (
            "after the maximum",
            Matcher::interval(Some(min), Some(max)),
            date(2026, 3, 21),
            true,
        ),
        (
            "no maximum",
            Matcher::interval(Some(min), None),
            date(2099, 1, 1),
            false,
        ),
        (
            "inside a range",
            Matcher::range(Some(min), Some(max)),
            date(2026, 3, 15),
            true,
        ),
        (
            "outside a range",
            Matcher::range(Some(min), Some(max)),
            date(2026, 3, 21),
            false,
        ),
        ("a Saturday", vec![0, 6].into(), date(2026, 3, 14), true),
        ("a Monday", vec![0, 6].into(), date(2026, 3, 16), false),
        (
            "leap day by a closure",
            Matcher::custom(|d| d.month() == 2 && d.day() == 29),
            date(2024, 2, 29),
            true,
        ),
    ];
    for (name, matcher, day, disabled) in rows {
        assert_eq!(matcher.matched(&day), disabled, "{name}");
    }
}

/// gpui-base's `calendar_items_expose_names_in_every_view`, read from the window's accessibility tree: every
/// button and day cell has a name in each view, and a day cell is named by its date.
#[gpui::test]
fn calendar_items_expose_names_in_every_view(cx: &mut TestAppContext) {
    let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 9, 7))));
    cx.simulate_a11y_activation();
    for mode in [CalendarView::Day, CalendarView::Month, CalendarView::Year] {
        calendar.update(cx, |s, cx| {
            s.set_view(mode);
            cx.notify();
        });
        draw(cx);
        let nodes = tree(cx);
        let named = [A11yRole::Button, A11yRole::GridCell];
        let items: Vec<&Node> = nodes
            .values()
            .filter(|n| named.contains(&n.role()))
            .collect();
        assert!(!items.is_empty(), "{mode:?}");
        for node in &items {
            assert!(
                node.label().is_some_and(|l| !l.is_empty()),
                "{mode:?}: missing name on {node:?}"
            );
        }
        if mode.is_day() {
            assert!(
                items
                    .iter()
                    .any(|n| n.label() == Some("Monday, 7 September 2026"))
            );
        }
    }
}

/// Every node the window has sent, the latest of each, with the focused node.
fn tree(cx: &mut VisualTestContext) -> HashMap<NodeId, Node> {
    cx.a11y_tree_updates()
        .into_iter()
        .flat_map(|update| update.nodes)
        .collect()
}

fn node<'a>(nodes: &'a HashMap<NodeId, Node>, label: &str) -> (NodeId, &'a Node) {
    nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .map(|(id, node)| (*id, node))
        .expect("a node with the label")
}

/// Screen readers: the month is a grid named by its heading, with a header row of seven column headers and week
/// rows of cells; cells read as selected, disabled or today, and the keyboard day is the focused node.
#[gpui::test]
fn the_accessibility_tree_is_a_labelled_grid(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let (_, calendar, cx) = harness(cx, Date::Single(Some(today)));
    let other = if today.day() == 1 {
        today.tomorrow()
    } else {
        today.yesterday()
    };
    let other = other.expect("a neighbouring day");
    calendar.update(cx, |s, cx| {
        s.disabled_matcher = Some(Rc::new(Matcher::custom(move |d| *d == other)));
        cx.notify();
    });
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = tree(cx);
    let heading = format!(
        "{} {}",
        MONTH_NAMES[today.month() as usize - 1],
        today.year()
    );
    let (_, grid) = node(&nodes, &heading);
    assert_eq!(grid.role(), A11yRole::Grid);
    let count = |role| nodes.values().filter(|n| n.role() == role).count();
    assert_eq!(count(A11yRole::ColumnHeader), 7);
    let weeks = days_in_month(
        i32::from(today.year()),
        today.month() as u32,
        Weekday::Sunday,
    )
    .len();
    assert_eq!(
        count(A11yRole::Row),
        weeks + 1,
        "the header row and one per week"
    );
    assert_eq!(count(A11yRole::GridCell), weeks * 7);

    let (today_id, cell) = node(&nodes, &english_day_name(today));
    assert_eq!(
        (
            cell.role(),
            cell.is_selected(),
            cell.description(),
            cell.is_disabled()
        ),
        (A11yRole::GridCell, Some(true), Some("Today"), false),
        "today, selected"
    );
    let (_, cell) = node(&nodes, &english_day_name(other));
    assert_eq!(
        (cell.is_selected(), cell.description(), cell.is_disabled()),
        (Some(false), None, true),
        "the disabled neighbour"
    );
    let focus = cx.a11y_tree_updates().last().map(|update| update.focus);
    assert_eq!(
        focus,
        Some(today_id),
        "the keyboard day is the focused node"
    );

    cx.simulate_keystrokes("pagedown");
    draw(cx);
    let next = today
        .checked_add(jiff::Span::new().months(1))
        .expect("a later date");
    // By label: the previous month's grid may hold a cell for the same date (a day after the month).
    let nodes = tree(cx);
    let focus = cx.a11y_tree_updates().last().map(|update| update.focus);
    let focused = focus
        .and_then(|id| nodes.get(&id))
        .and_then(|n| n.label().map(str::to_owned));
    assert_eq!(
        focused,
        Some(english_day_name(next).to_string()),
        "focus follows the keyboard day"
    );
}

/// Mouse and touch: a click or a tap on a day picks it; a disabled day ignores both.
#[gpui::test]
fn clicks_and_taps_pick_days(cx: &mut TestAppContext) {
    let rows = [
        ("click", false, true),
        ("tap", true, true),
        ("click disabled", false, false),
    ];
    for (name, touch, enabled) in rows {
        let (harness, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 9, 1))));
        let day = date(2026, 9, 15);
        if !enabled {
            calendar.update(cx, |s, cx| {
                s.disabled_matcher = Some(Rc::new(Matcher::custom(move |d| *d == day)));
                cx.notify();
            });
            draw(cx);
        }
        let center = cx
            .debug_bounds(day_selector(day))
            .expect("the day is drawn")
            .center();
        if touch {
            tap(cx, center);
        } else {
            cx.simulate_click(center, Modifiers::default());
            draw(cx);
        }
        let picked = if enabled { day } else { date(2026, 9, 1) };
        assert_eq!(
            calendar.read_with(cx, |s, _| s.date()),
            Date::Single(Some(picked)),
            "{name}"
        );
        let events = harness.read_with(cx, |h, _| h.events.borrow().len());
        assert_eq!(events, usize::from(enabled), "{name}");
    }
}

/// Each day's hit area is at least the theme's touch-target minimum (48 px on the test's Linux row).
#[gpui::test]
fn day_cells_meet_the_touch_target(cx: &mut TestAppContext) {
    let (_, _, cx) = harness(cx, Date::Single(Some(date(2026, 9, 1))));
    let bounds = cx
        .debug_bounds("calendar-day-2026-09-15")
        .expect("the day is drawn");
    assert!(
        bounds.size.width >= gpui::px(48.) && bounds.size.height >= gpui::px(48.),
        "{bounds:?}"
    );
}

/// The header: previous and next page months (by click), the toggles switch views, a month or year pick returns
/// to the day view.
#[gpui::test]
fn header_buttons_page_and_switch_views(cx: &mut TestAppContext) {
    let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 1, 15))));
    let click = |cx: &mut VisualTestContext, selector: &'static str| {
        let center = cx.debug_bounds(selector).expect(selector).center();
        cx.simulate_click(center, Modifiers::default());
        draw(cx);
    };
    let shown = |cx: &mut VisualTestContext| {
        calendar.read_with(cx, |s, _| (s.view(), s.current_year(), s.current_month()))
    };
    click(cx, "calendar-prev");
    assert_eq!(shown(cx), (CalendarView::Day, 2025, 12));
    click(cx, "calendar-next");
    click(cx, "calendar-next");
    assert_eq!(shown(cx), (CalendarView::Day, 2026, 2));
    click(cx, "calendar-MonthToggle");
    assert_eq!(shown(cx).0, CalendarView::Month);
    click(cx, "calendar-Month-7");
    assert_eq!(shown(cx), (CalendarView::Day, 2026, 7));
    click(cx, "calendar-YearToggle");
    assert_eq!(shown(cx).0, CalendarView::Year);
    click(cx, "calendar-Year-2030");
    assert_eq!(shown(cx), (CalendarView::Day, 2030, 7));
}

/// Range selection by pointer: the first pick starts the range, the second completes it and emits it once.
#[gpui::test]
fn two_clicks_pick_a_range(cx: &mut TestAppContext) {
    let (harness, calendar, cx) = harness(cx, Date::Range(None, None));
    calendar.update(cx, |s, cx| {
        s.current_year = 2026;
        s.current_month = 9;
        cx.notify();
    });
    draw(cx);
    for day in [date(2026, 9, 3), date(2026, 9, 9)] {
        let center = cx.debug_bounds(day_selector(day)).expect("drawn").center();
        cx.simulate_click(center, Modifiers::default());
        draw(cx);
    }
    let range = Date::Range(Some(date(2026, 9, 3)), Some(date(2026, 9, 9)));
    assert_eq!(calendar.read_with(cx, |s, _| s.date()), range);
    assert_eq!(
        harness.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![range]
    );
}

/// Each day tone paints with its colour roles, by priority: picked end, in range, muted (outside or disabled), today.
#[test]
fn day_tones_follow_their_priority() {
    let item = |active, in_range, muted, today| CalendarItemState {
        active,
        in_range,
        muted,
        today,
    };
    let rows = [
        (item(true, true, true, true), DayTone::Active),
        (item(false, true, true, true), DayTone::InRange),
        (item(false, false, true, true), DayTone::Muted),
        (item(false, false, false, true), DayTone::Today),
        (item(false, false, false, false), DayTone::Plain),
    ];
    for (state, tone) in rows {
        assert_eq!(state.tone(), tone, "{state:?}");
    }
    let c = ColorTokens::NEUTRAL_LIGHT;
    assert_eq!(
        DayTone::Active.colors(&c),
        (c.primary, c.primary_foreground)
    );
}

#[test]
fn english_labels_name_months_and_weekdays() {
    let rows = [
        (CalendarItemKind::MonthToggle, 1, "January"),
        (CalendarItemKind::Month, 12, "December"),
        (CalendarItemKind::Weekday, 0, "Su"),
        (CalendarItemKind::Weekday, 6, "Sa"),
        (CalendarItemKind::Day, 29, "29"),
        (CalendarItemKind::Year, 2026, "2026"),
        (CalendarItemKind::Month, 13, "13"),
    ];
    for (kind, value, label) in rows {
        assert_eq!(english_label(kind, value), label, "{kind:?} {value}");
    }
}

#[gpui::test]
fn today_follows_the_system_clock(cx: &mut TestAppContext) {
    let (state, cx) = cx.add_window_view(CalendarState::new);
    // `today` is read from the clock rather than stored when the state is
    // created, so a calendar kept open past midnight marks the new day.
    let before = jiff::ZonedDateTime::now().date();
    let today = state.read_with(cx, |s, _| s.today());
    let after = jiff::ZonedDateTime::now().date();
    assert!(today == before || today == after);
}

#[gpui::test]
fn range_selection_restarts_and_completes(cx: &mut TestAppContext) {
    let s = state(cx, Date::Range(None, None));
    let a = date(2025, 2, 10);
    let b = date(2025, 2, 12);
    s.update(cx, |s, _| {
        assert!(!s.select_date(a));
        assert!(s.select_date(b));
    });
    assert_eq!(
        s.read_with(cx, |s, _| s.date()),
        Date::Range(Some(a), Some(b))
    );
    s.update(cx, |s, _| assert!(!s.select_date(a)));
    assert_eq!(s.read_with(cx, |s, _| s.date()), Date::Range(Some(a), None));
}

#[gpui::test]
fn disabled_date_is_rejected(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, _| {
        s.disabled_matcher = Some(Rc::new(Matcher::range(
            Some(date(2025, 1, 1)),
            Some(date(2025, 1, 31)),
        )))
    });
    s.update(cx, |s, _| assert!(!s.select_date(date(2025, 1, 2))));
}

/// A range never spans a disabled day (React Aria: `allowsNonContiguousRanges` is false by default): with weekends
/// disabled, (name, start, second pick, the value after).
#[gpui::test]
fn a_range_cannot_span_disabled_days(cx: &mut TestAppContext) {
    let (mon, wed, fri, next_mon) = (
        date(2026, 11, 30),
        date(2026, 12, 2),
        date(2026, 12, 4),
        date(2026, 12, 7),
    );
    let rows = [
        (
            "inside one week completes",
            mon,
            fri,
            Date::Range(Some(mon), Some(fri)),
        ),
        (
            "across the weekend is refused, the start kept",
            wed,
            next_mon,
            Date::Range(Some(wed), None),
        ),
    ];
    for (name, start, end, after) in rows {
        let s = state(cx, Date::Range(None, None));
        let complete = s.update(cx, |s, _| {
            s.disabled_matcher = Some(Rc::new(Matcher::DayOfWeek(vec![0, 6])));
            s.select_date(start);
            s.select_date(end)
        });
        assert_eq!(complete, after.is_complete(), "{name}");
        assert_eq!(s.read_with(cx, |s, _| s.date()), after, "{name}");
    }
    let s = state(cx, Date::Range(None, None));
    s.update(cx, |s, _| {
        s.disabled_matcher = Some(Rc::new(Matcher::DayOfWeek(vec![0, 6])));
        assert!(
            !s.apply_date(Date::Range(Some(wed), Some(next_mon))),
            "a controlled value across the weekend is refused too"
        );
    });
}

#[gpui::test]
fn month_navigation_crosses_year(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(Some(date(2025, 1, 1))));
    s.update(cx, |s, _| {
        s.apply_date(Date::Single(Some(date(2025, 1, 1))));
        s.prev_month();
    });
    assert_eq!(
        s.read_with(cx, |s, _| (s.current_year(), s.current_month())),
        (2024, 12)
    );
    s.update(cx, |s, _| s.next_month());
    assert_eq!(
        s.read_with(cx, |s, _| (s.current_year(), s.current_month())),
        (2025, 1)
    );
}

#[gpui::test]
fn six_week_month_is_not_truncated(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(Some(date(2025, 8, 1))));
    s.update(cx, |s, _| {
        s.apply_date(Date::Single(Some(date(2025, 8, 1))));
        assert_eq!(s.month_days(Weekday::Sunday).len(), 1);
        assert_eq!(s.month_days(Weekday::Sunday)[0].len(), 6);
        assert_eq!(s.days(Weekday::Sunday).len(), 6);
        assert_eq!(s.month_days(Weekday::Sunday)[0][5][0].day(), 31);
    });
}

/// `month_days` / `days` follow the calendar's first day of the week (they built Sunday-first weeks whatever the
/// grid used): (first day, weeks in August 2025, the first column's weekday).
#[gpui::test]
fn month_days_follow_the_first_day_of_the_week(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(Some(date(2025, 8, 1))));
    let rows = [(Weekday::Sunday, 6), (Weekday::Monday, 5)];
    s.update(cx, |s, _| {
        s.apply_date(Date::Single(Some(date(2025, 8, 1))));
        for (first, weeks) in rows {
            let grid = &s.month_days(first)[0];
            assert_eq!(grid.len(), weeks, "{first:?}");
            assert!(grid.iter().all(|w| w[0].weekday() == first), "{first:?}");
            assert_eq!(s.days(first).len(), weeks, "{first:?}");
        }
    });
}

/// Weeks per month, by first day of the week: a leap February that starts on Sunday fills five rows, a common one four.
#[test]
fn month_grids_hold_whole_weeks() {
    let rows = [
        (
            "February 2015 starts on Sunday",
            2015,
            2,
            Weekday::Sunday,
            4,
        ),
        ("February 2015 from Monday", 2015, 2, Weekday::Monday, 5),
        (
            "leap February 2032 starts on Sunday",
            2032,
            2,
            Weekday::Sunday,
            5,
        ),
        ("August 2025", 2025, 8, Weekday::Sunday, 6),
        ("month 13 rolls into January", 2025, 13, Weekday::Sunday, 5),
    ];
    for (name, year, month, first, weeks) in rows {
        let grid = days_in_month(year, month, first);
        assert_eq!(grid.len(), weeks, "{name}");
        assert!(
            grid.iter().all(|w| w.len() == 7 && w[0].weekday() == first),
            "{name}"
        );
    }
    assert!(
        days_in_month(40_000, 1, Weekday::Sunday).is_empty(),
        "past jiff's range"
    );
}

#[gpui::test]
fn day_month_and_year_views_have_complete_transitions(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, _| {
        assert_eq!(s.view(), CalendarView::Day);
        s.set_view(CalendarView::Month);
        s.select_month(11);
        assert_eq!((s.view(), s.current_month()), (CalendarView::Day, 11));
        s.set_view(CalendarView::Year);
        s.select_year(2032);
        assert_eq!((s.view(), s.current_year()), (CalendarView::Day, 2032));
    });
}

#[test]
fn picker_views_use_stable_grid_layouts() {
    assert_eq!(picker_grid_layout(CalendarView::Month), Some(3));
    assert_eq!(picker_grid_layout(CalendarView::Year), Some(5));
    assert_eq!(picker_grid_layout(CalendarView::Day), None);
}

#[gpui::test]
fn year_page_navigation_respects_both_bounds(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, _| {
        s.apply_year_range((2000, 2041));
        while s.prev_year_page() {}
        assert!(!s.has_prev_year_page());
        assert!(!s.prev_year_page());
        assert!(s.next_year_page());
        while s.next_year_page() {}
        assert!(!s.has_next_year_page());
        assert!(!s.next_year_page());
    });
}

/// Enter in the year view picks a year it offers, even when the state still shows a year the range excludes.
#[gpui::test]
fn activating_the_year_view_picks_an_offered_year(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, cx| {
        s.current_year = 2026;
        s.set_year_range((2030, 2040), cx);
        s.set_view(CalendarView::Year);
        assert!(
            s.current_year() < 2030,
            "the shown year is outside the range"
        );
        assert!(s.handle_key("enter", false, Weekday::Sunday, LayoutDirection::Ltr, cx));
        assert_eq!(s.current_year(), 2030, "picks the first offered year");
    });
}

/// PageUp/PageDown in the month view stay inside the offered years, as the arrows do.
#[gpui::test]
fn month_view_paging_stays_in_the_offered_years(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, cx| {
        s.current_year = 2026;
        s.set_bounds(DateBounds::new(None, Some(date(2026, 12, 31))), cx);
        s.set_view(CalendarView::Month);
        let (first, ltr) = (Weekday::Sunday, LayoutDirection::Ltr);
        assert!(s.handle_key("pagedown", false, first, ltr, cx));
        assert_eq!(s.current_year(), 2026, "stays inside the bounds");
    });
}

#[gpui::test]
fn activation_emits_only_for_complete_enabled_values(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (harness, _) = cx.add_window_view(EventHarness::new);
    let s = harness.read_with(cx, |h, _| h.calendar.clone());
    s.update(cx, |s, _| s.date = Date::Range(None, None));
    let start = date(2025, 4, 4);
    let end = date(2025, 4, 8);
    s.update(cx, |s, cx| {
        assert!(!s.activate_date(start, cx));
        assert!(s.activate_date(end, cx));
        assert_eq!(s.date(), Date::Range(Some(start), Some(end)));
        s.set_disabled_matcher_shared(Some(Rc::new(Matcher::custom(move |d| *d == start))));
        assert!(!s.activate_date(start, cx));
        assert_eq!(s.date(), Date::Range(Some(start), Some(end)));
    });
    assert_eq!(
        harness.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![Date::Range(Some(start), Some(end))]
    );

    s.update(cx, |s, cx| {
        s.date = Date::Single(None);
        assert!(s.activate_date(end, cx));
        assert_eq!(s.date(), Date::Single(Some(end)));
    });
    assert_eq!(
        harness.read_with(cx, |h, _| h.events.borrow().clone()),
        vec![Date::Range(Some(start), Some(end)), Date::Single(Some(end))]
    );
}

/// Automation names: `Calendar::accessibility_id` names the root and derives each part's id: (id, role).
#[gpui::test]
fn accessibility_ids_name_every_part(cx: &mut TestAppContext) {
    let (_, _, cx) = harness(cx, Date::Single(Some(date(2026, 9, 7))));
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = tree(cx);
    let rows = [
        ("cal", A11yRole::Group),
        ("cal-prev", A11yRole::Button),
        ("cal-month", A11yRole::Button),
        ("cal-year", A11yRole::Button),
        ("cal-next", A11yRole::Button),
        ("cal-grid-0", A11yRole::Grid),
        ("cal-2026-09-15", A11yRole::GridCell),
    ];
    for (id, role) in rows {
        let found = nodes
            .values()
            .find(|n| n.author_id() == Some(id))
            .map(Node::role);
        assert_eq!(found, Some(role), "{id}");
    }
    assert!(
        !nodes
            .values()
            .any(|n| n.author_id() == Some("cal-2026-08-30")),
        "a day of the previous month shown in September has no id (it would repeat across months)"
    );
}

/// Gap: the year view opened on the page of the year range's first year it was built on, not the shown year's (a
/// value of 1990 opened on 2016-2035). Rows: (name, value): the year view's page holds the shown year.
#[gpui::test]
fn the_year_view_opens_on_the_shown_year(cx: &mut TestAppContext) {
    let rows = [
        ("a value decades back", date(1990, 5, 1)),
        ("a value decades ahead", date(2060, 5, 1)),
        ("after paging months across a year", date(2025, 12, 31)),
    ];
    for (name, value) in rows {
        let s = state(cx, Date::Single(None));
        s.update(cx, |s, _| {
            s.apply_date(Date::Single(Some(value)));
            s.next_month();
            s.set_view(CalendarView::Year);
            assert!(s.years_on_page().contains(&s.current_year()), "{name}");
        });
    }
}

/// Gap: a month or year pick dropped the focused picker button, leaving the keyboard dead. After a pick (mouse
/// click) the calendar has focus and the arrow keys move the keyboard day again.
#[gpui::test]
fn a_month_or_year_pick_keeps_the_keyboard(cx: &mut TestAppContext) {
    let rows = [
        (
            "month",
            "calendar-MonthToggle",
            "calendar-Month-7",
            date(2026, 7, 16),
        ),
        (
            "year",
            "calendar-YearToggle",
            "calendar-Year-2030",
            date(2030, 1, 16),
        ),
    ];
    for (name, toggle, item, after_right) in rows {
        let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 1, 15))));
        for selector in [toggle, item] {
            let center = cx.debug_bounds(selector).expect(selector).center();
            cx.simulate_click(center, Modifiers::default());
            draw(cx);
        }
        let focus = calendar.read_with(cx, |s, _| s.focus_handle.clone());
        cx.update(|window, _| assert!(focus.is_focused(window), "{name}: the grid has focus"));
        cx.simulate_keystrokes("right");
        draw(cx);
        assert_eq!(
            calendar.read_with(cx, |s, _| s.keyboard_day()),
            after_right,
            "{name}"
        );
    }
}

/// Gap: day cells were named by their ISO date. They read as full dates (Flutter's `formatFullDate`).
#[test]
fn day_cells_read_as_full_dates() {
    let rows = [
        (date(2026, 12, 2), "Wednesday, 2 December 2026"),
        (date(2024, 2, 29), "Thursday, 29 February 2024"),
        (date(2027, 1, 3), "Sunday, 3 January 2027"),
    ];
    for (day, name) in rows {
        assert_eq!(english_day_name(day), name);
    }
}

struct NamedHarness {
    calendar: Entity<CalendarState>,
}

impl Render for NamedHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Calendar::new("calendar", &self.calendar)
            .accessibility_id("cal")
            .day_name(|d| format!("{}. {}.", d.day(), d.month()).into())
    }
}

/// An app names day cells in its language with `Calendar::day_name`.
#[gpui::test]
fn day_name_hook_names_the_cells(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let calendar = cx.new(|cx| {
            let mut s = CalendarState::new(window, cx);
            s.apply_date(Date::Single(Some(date(2026, 9, 7))));
            s
        });
        NamedHarness { calendar }
    });
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = tree(cx);
    let cell = nodes
        .values()
        .find(|n| n.author_id() == Some("cal-2026-09-15"))
        .and_then(|n| n.label().map(str::to_owned));
    assert_eq!(cell.as_deref(), Some("15. 9."));
}

/// Gap: min/max only disabled cells; paging, keys and the year view went past them. Paging, picking and the year
/// view stop at the bounds; key rows: (name, keyboard day, key, shift, new keyboard day).
#[gpui::test]
fn bounds_stop_navigation(cx: &mut TestAppContext) {
    let bounds = DateBounds::new(Some(date(2026, 3, 10)), Some(date(2026, 5, 20)));
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, cx| {
        s.set_bounds(bounds, cx);
        s.apply_year_range((2000, 2050));
        assert!(s.apply_date(Date::Single(Some(date(2026, 3, 12)))));
        assert!(!s.has_prev_month(), "March holds min: no previous month");
        assert!(!s.prev_month());
        assert_eq!(s.current_month(), 3);
        assert!(s.next_month() && s.next_month());
        assert!(!s.has_next_month(), "May holds max: no next month");
        assert!(!s.next_month());
        assert_eq!(s.current_month(), 5);
        assert_eq!(s.years_on_page(), &[2026], "the year view offers only 2026");
        let months: Vec<u8> = (1..=12).filter(|m| s.is_month_selectable(*m)).collect();
        assert_eq!(months, vec![3, 4, 5]);
        assert!(
            !s.apply_date(Date::Single(Some(date(2026, 6, 1)))),
            "outside"
        );
        assert!(!s.select_date(date(2026, 3, 9)), "before min");
        assert!(s.select_date(date(2026, 3, 10)), "min itself");
    });
    let (first, ltr) = (Weekday::Sunday, LayoutDirection::Ltr);
    let keys = [
        (
            "pageup clamps to min",
            date(2026, 3, 15),
            "pageup",
            false,
            date(2026, 3, 10),
        ),
        (
            "left stops at min",
            date(2026, 3, 10),
            "left",
            false,
            date(2026, 3, 10),
        ),
        (
            "down clamps to max",
            date(2026, 5, 18),
            "down",
            false,
            date(2026, 5, 20),
        ),
        (
            "shift-pagedown clamps to max",
            date(2026, 4, 1),
            "pagedown",
            true,
            date(2026, 5, 20),
        ),
    ];
    for (name, from, key, shift, to) in keys {
        s.update(cx, |s, cx| {
            s.focus_day(from);
            assert!(s.handle_key(key, shift, first, ltr, cx), "{name}");
            assert_eq!(s.keyboard_day(), to, "{name}");
        });
    }
}

/// Gap: the month and year pickers laid out left to right in a right-to-left app. Rows: (direction, January sits
/// left of March).
#[gpui::test]
fn picker_grids_mirror_right_to_left(cx: &mut TestAppContext) {
    for (direction, january_left) in [(LayoutDirection::Ltr, true), (LayoutDirection::Rtl, false)] {
        let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 1, 15))));
        cx.update(|_, cx| direction.set_global(cx));
        calendar.update(cx, |s, cx| {
            s.set_view(CalendarView::Month);
            cx.notify();
        });
        draw(cx);
        let x =
            |cx: &mut VisualTestContext, s: &'static str| cx.debug_bounds(s).expect(s).center().x;
        let (january, march) = (x(cx, "calendar-Month-1"), x(cx, "calendar-Month-3"));
        assert_eq!(january < march, january_left, "{direction:?}");
        cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    }
}

/// The previous button reads disabled at the bounds' first month (screen readers).
#[gpui::test]
fn pagers_read_disabled_at_the_bounds(cx: &mut TestAppContext) {
    let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 3, 12))));
    calendar.update(cx, |s, cx| {
        s.set_bounds(
            DateBounds::new(Some(date(2026, 3, 1)), Some(date(2026, 4, 30))),
            cx,
        )
    });
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = tree(cx);
    let disabled = |id: &str| {
        nodes
            .values()
            .find(|n| n.author_id() == Some(id))
            .map(Node::is_disabled)
    };
    assert_eq!(disabled("cal-prev"), Some(true));
    assert_eq!(disabled("cal-next"), Some(false));
}

/// A calendar drawn with `build` applied (the styling contract's rows).
struct Styled2 {
    calendar: Entity<CalendarState>,
    build: Build,
}

impl Render for Styled2 {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child((self.build)(Calendar::new("calendar", &self.calendar)))
    }
}

fn styled(
    cx: &mut TestAppContext,
    build: Build,
) -> (Entity<CalendarState>, &mut VisualTestContext) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let calendar = cx.new(|cx| {
            let mut s = CalendarState::new(window, cx);
            s.apply_date(Date::Single(Some(date(2026, 9, 7))));
            s
        });
        Styled2 { calendar, build }
    });
    draw(cx);
    let calendar = view.read_with(cx, |v, _| v.calendar.clone());
    (calendar, cx)
}

/// The styling contract (docs/widgets-styling.md): (a) a root style, (b) a part style, (c) a part × state style that
/// applies only in its state, each read from layout. Rows: (name, build, selector, expected width).
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, &'static str, f32); 5] = [
        ("root width", |c| c.w(gpui::px(520.)), "calendar", 520.),
        (
            "a day's box",
            |c| c.part(CalendarPart::Day, |s| s.size(gpui::px(30.))),
            "calendar-day-box-2026-09-15",
            30.,
        ),
        (
            "the selected day's box",
            |c| {
                c.part_state(CalendarPart::Day, State::Selected, |s| {
                    s.size(gpui::px(40.))
                })
            },
            "calendar-day-box-2026-09-07",
            40.,
        ),
        (
            "a selected-day style leaves other days",
            |c| {
                c.part_state(CalendarPart::Day, State::Selected, |s| {
                    s.size(gpui::px(40.))
                })
            },
            "calendar-day-box-2026-09-15",
            36.,
        ),
        (
            "outside days over Day",
            |c| {
                c.part(CalendarPart::Day, |s| s.size(gpui::px(30.)))
                    .part(CalendarPart::OutsideDay, |s| s.size(gpui::px(20.)))
            },
            "calendar-day-box-2026-08-30",
            20.,
        ),
    ];
    for (name, build, selector, width) in rows {
        let (_, cx) = styled(cx, build);
        let bounds = cx.debug_bounds(selector).expect(selector);
        assert_eq!(bounds.size.width, gpui::px(width), "{name}");
    }
}

/// (d) The page motion: a long `page` transition is still running after the theme's would have ended.
#[gpui::test]
fn a_page_motion_override_takes_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, bool); 2] = [
        ("the theme's page fade", |c| c, false),
        (
            "a ten-second page fade",
            |c| {
                c.motion(|m| {
                    m.page(parallax_motion::Timing::new(
                        std::time::Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (name, build, animating) in rows {
        let (calendar, cx) = styled(cx, build);
        calendar.update(cx, |s, cx| {
            s.next_month();
            cx.notify();
        });
        draw(cx);
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        draw(cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        draw(cx);
        let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(frames > 0, animating, "{name}");
    }
}

/// The day slot draws each cell's content; the cell keeps its name and selection.
#[gpui::test]
fn the_day_slot_draws_cells(cx: &mut TestAppContext) {
    let (_, cx) = styled(cx, |c| {
        c.accessibility_id("cal").day(|cell, _, _| {
            div()
                .debug_selector(move || format!("mark-{}", cell.date))
                .child(if cell.selected { "★" } else { "·" })
                .into_any_element()
        })
    });
    assert!(cx.debug_bounds("mark-2026-09-07").is_some());
    cx.simulate_a11y_activation();
    draw(cx);
    let nodes = tree(cx);
    let cell = nodes
        .values()
        .find(|n| n.author_id() == Some("cal-2026-09-07"))
        .expect("the cell");
    assert_eq!(
        (cell.label(), cell.is_selected()),
        (Some("Monday, 7 September 2026"), Some(true))
    );
}

/// A builder applied to the widget under test.
type Build = fn(Calendar) -> Calendar;

/// Gap: the month and year pickers had no arrow keys (every item a tab stop). Rows: (name, view, shown month or
/// year, keys, direction, cursor after). The grids are 3 (months) and 5 (years) wide; years 2016-2035 are a page.
#[gpui::test]
fn arrow_keys_move_inside_the_pickers(cx: &mut TestAppContext) {
    use CalendarView::{Month, Year};
    use LayoutDirection::{Ltr, Rtl};
    let rows = [
        ("month: right", Month, 5, &["right"][..], Ltr, 6),
        (
            "month: right mirrors in RTL",
            Month,
            5,
            &["right"][..],
            Rtl,
            4,
        ),
        ("month: down is a row", Month, 5, &["down"][..], Ltr, 8),
        (
            "month: up stops at January's row",
            Month,
            2,
            &["up"][..],
            Ltr,
            1,
        ),
        (
            "month: home is the row's start",
            Month,
            6,
            &["home"][..],
            Ltr,
            4,
        ),
        (
            "month: end is the row's end",
            Month,
            4,
            &["end"][..],
            Ltr,
            6,
        ),
        (
            "year: down is five years",
            Year,
            2026,
            &["down"][..],
            Ltr,
            2031,
        ),
        (
            "year: right past the page pages",
            Year,
            2035,
            &["right"][..],
            Ltr,
            2036,
        ),
        (
            "year: pagedown is twenty years",
            Year,
            2026,
            &["pagedown"][..],
            Ltr,
            2046,
        ),
    ];
    for (name, view, from, keys, direction, to) in rows {
        let s = state(cx, Date::Single(None));
        s.update(cx, |s, cx| {
            s.apply_year_range((1990, 2070));
            s.current_year = 2026;
            s.current_month = 1;
            s.set_view(view);
            s.picker_cursor = Some(from);
            for key in keys {
                assert!(
                    s.handle_key(key, false, Weekday::Sunday, direction, cx),
                    "{name}"
                );
            }
            assert_eq!(s.picker_cursor(), to, "{name}");
            assert!(s.years_on_page().contains(&s.picker_cursor()) || view == Month);
        });
    }
}

/// Enter picks the cursor's month or year and goes back to the day view; a month outside the bounds is skipped.
#[gpui::test]
fn enter_picks_in_the_pickers(cx: &mut TestAppContext) {
    let s = state(cx, Date::Single(None));
    s.update(cx, |s, cx| {
        let (first, ltr) = (Weekday::Sunday, LayoutDirection::Ltr);
        s.current_year = 2026;
        s.set_bounds(
            DateBounds::new(Some(date(2026, 3, 1)), Some(date(2026, 4, 30))),
            cx,
        );
        s.current_month = 3;
        s.set_view(CalendarView::Month);
        s.handle_key("right", false, first, ltr, cx);
        s.handle_key("right", false, first, ltr, cx);
        assert_eq!(s.picker_cursor(), 4, "May is outside the bounds: skipped");
        s.handle_key("enter", false, first, ltr, cx);
        assert_eq!((s.view(), s.current_month()), (CalendarView::Day, 4));
    });
}

/// Gap: Escape in the month or year view closed the whole picker. It steps back to the day view first; in the day
/// view it is left to the popover (here: nothing above the calendar takes it).
#[gpui::test]
fn escape_steps_back_to_the_day_view(cx: &mut TestAppContext) {
    let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 1, 15))));
    for view in [CalendarView::Month, CalendarView::Year] {
        calendar.update(cx, |s, cx| {
            s.set_view(view);
            cx.notify();
        });
        draw(cx);
        cx.simulate_keystrokes("escape");
        draw(cx);
        assert_eq!(
            calendar.read_with(cx, |s, _| s.view()),
            CalendarView::Day,
            "{view:?}"
        );
    }
}

/// The keyboard reaches a picker from its toggle: Enter on the month toggle opens the month view with focus in the
/// grid, the arrows move, Enter picks.
#[gpui::test]
fn the_toggle_hands_the_keyboard_to_the_picker(cx: &mut TestAppContext) {
    let (_, calendar, cx) = harness(cx, Date::Single(Some(date(2026, 1, 15))));
    let center = cx
        .debug_bounds("calendar-MonthToggle")
        .expect("drawn")
        .center();
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
    cx.simulate_keystrokes("down right enter");
    draw(cx);
    assert_eq!(
        calendar.read_with(cx, |s, _| (s.view(), s.current_month())),
        (CalendarView::Day, 5)
    );
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.calendar` takes effect, and the app's own row
/// beats it. (name, build, a day box's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |c| c, 30.),
        (
            "the app's row beats it",
            |c| c.part(CalendarPart::Day, |s| s.size(gpui::px(40.))),
            40.,
        ),
    ];
    for (name, build, width) in rows {
        let (_, cx) = styled(cx, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            calendar: s
                .calendar
                .part(CalendarPart::Day, |s| s.size(gpui::px(30.))),
            ..s
        });
        let bounds = cx
            .debug_bounds("calendar-day-box-2026-09-15")
            .expect("a day");
        assert_eq!(bounds.size.width, gpui::px(width), "{name}");
    }
}
