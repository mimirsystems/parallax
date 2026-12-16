// Ported from longbridge/gpui-kit crates/base/src/tabs.rs @ 57db94a (`sync_tab_stops`, `handle_key_down`, `Step`).
// Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the thread-local registry and its layout-time scope element (as radio.rs: the widget takes its items as
// values, so it knows them in order while rendering). Changed: the arrow keys are a table, with a set of arrows per
// orientation (the APG radio group's four arrows are `Arrows::Both`).

//! A set of items that is one Tab stop, the arrow keys moving focus between them (WAI-ARIA APG's roving tabindex):
//! the tab lists of tabs.rs and tab_bar.rs, the segmented control and the radio group. Also every widget's one rule
//! for moving a highlight among enabled items ([`step`]): menus, list boxes, the virtual list.

use gpui::{App, ElementId, FocusHandle, KeyDownEvent, Window};

use crate::{LayoutDirection, layout_direction::Mirror};

/// Which arrow keys move between the items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrows {
    /// Left and Right (a row of tabs).
    Horizontal,
    /// Up and Down (a column of tabs, a navigation rail).
    Vertical,
    /// All four (a radio group, whichever way it is laid out).
    Both,
}

/// A move between the items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Next,
    Previous,
    First,
    Last,
    /// `Rule::page` items on (never wraps).
    PageDown,
    /// `Rule::page` items back (never wraps).
    PageUp,
}

/// What a move past either end does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ends {
    /// Wraps to the other end (APG tabs, radio group, menu).
    Wrap,
    /// Stays on the end item (APG listbox, React Aria's list keyboard delegate).
    Stop,
}

/// A widget's moving rule, as data: what the ends do and how far a page moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    pub ends: Ends,
    pub page: usize,
}

/// Tabs, segmented controls, radio groups and menus: wrap, no paging.
pub(crate) const WRAP: Rule = Rule {
    ends: Ends::Wrap,
    page: 0,
};

/// The enabled item `step` moves to from `from` under `rule`. With nothing highlighted (`None`), a forward move
/// (Next, PageDown, First) lands on the first enabled item, a backward one on the last. `None` when nothing is
/// enabled. Every widget that moves a highlight among items uses this.
pub(crate) fn step(enabled: &[bool], from: Option<usize>, step: Step, rule: Rule) -> Option<usize> {
    // A stale index (the list shrank) counts as nothing highlighted.
    let from = from.filter(|&ix| ix < enabled.len());
    let first = enabled.iter().position(|&on| on);
    let last = enabled.iter().rposition(|&on| on);
    let next = |at: usize| (at + 1..enabled.len()).find(|&ix| enabled[ix]);
    let previous = |at: usize| (0..at).rev().find(|&ix| enabled[ix]);
    let Some(from) = from else {
        return match step {
            Step::Next | Step::PageDown | Step::First => first,
            Step::Previous | Step::PageUp | Step::Last => last,
        };
    };
    let page = |by: &dyn Fn(usize) -> Option<usize>| {
        Some((0..rule.page).fold(from, |at, _| by(at).unwrap_or(at)))
    };
    match (step, rule.ends) {
        (Step::First, _) => first,
        (Step::Last, _) => last,
        (Step::Next, Ends::Wrap) => next(from).or(first),
        (Step::Previous, Ends::Wrap) => previous(from).or(last),
        (Step::Next, Ends::Stop) => next(from).or(Some(from)),
        (Step::Previous, Ends::Stop) => previous(from).or(Some(from)),
        (Step::PageDown, _) => page(&next),
        (Step::PageUp, _) => page(&previous),
    }
}

/// The axis a key moves along: the arrow sets that take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyAxis {
    Horizontal,
    Vertical,
    /// Home and End, on every set.
    Any,
}

/// Key → move. Horizontal rows are mirrored in right to left (the next item sits to the left). Add a key with a row.
const KEYS: [(&str, Step, KeyAxis); 6] = [
    ("right", Step::Next, KeyAxis::Horizontal),
    ("left", Step::Previous, KeyAxis::Horizontal),
    ("down", Step::Next, KeyAxis::Vertical),
    ("up", Step::Previous, KeyAxis::Vertical),
    ("home", Step::First, KeyAxis::Any),
    ("end", Step::Last, KeyAxis::Any),
];

/// Right to left, the next item sits to the left: Next and Previous swap on the horizontal arrows.
impl Mirror for Step {
    fn mirrored(self) -> Self {
        match self {
            Step::Next => Step::Previous,
            Step::Previous => Step::Next,
            Step::First | Step::Last | Step::PageDown | Step::PageUp => self,
        }
    }
}

/// The move `key` makes on a set moved by `arrows` in `direction`, if any.
pub(crate) fn key_step(key: &str, arrows: Arrows, direction: LayoutDirection) -> Option<Step> {
    let (_, step, axis) = KEYS.iter().find(|(name, _, _)| *name == key)?;
    let takes = match (axis, arrows) {
        (KeyAxis::Any, _) | (_, Arrows::Both) => true,
        (KeyAxis::Horizontal, Arrows::Horizontal) | (KeyAxis::Vertical, Arrows::Vertical) => true,
        (KeyAxis::Horizontal, Arrows::Vertical) | (KeyAxis::Vertical, Arrows::Horizontal) => false,
    };
    if !takes {
        return None;
    }
    Some(match axis {
        KeyAxis::Horizontal => direction.mirror(*step),
        KeyAxis::Vertical | KeyAxis::Any => *step,
    })
}

/// One item as the keyboard sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub disabled: bool,
    pub selected: bool,
    pub focused: bool,
}

/// The set's single Tab stop: the focused enabled item, else the selected one, else the first enabled one.
pub(crate) fn tab_stop(slots: &[Slot]) -> Option<usize> {
    let enabled =
        |pick: fn(&Slot) -> bool| slots.iter().position(|slot| !slot.disabled && pick(slot));
    enabled(|slot| slot.focused)
        .or_else(|| enabled(|slot| slot.selected))
        .or_else(|| enabled(|_| true))
}

/// One focus handle per item, kept across frames under `id`.
pub(crate) fn focus_handles(
    id: impl Into<ElementId>,
    count: usize,
    window: &mut Window,
    cx: &mut App,
) -> Vec<FocusHandle> {
    let handles = window.use_keyed_state(id, cx, |_, _| Vec::<FocusHandle>::new());
    handles.update(cx, |handles, cx| {
        while handles.len() < count {
            handles.push(cx.focus_handle());
        }
        handles[..count].to_vec()
    })
}

/// Moves focus for an arrow, Home or End pressed on a focused item: focuses the target and returns its index, so
/// the widget decides whether selection follows. `None` for other keys, modified keys or no focused item.
pub(crate) fn move_focus(
    event: &KeyDownEvent,
    arrows: Arrows,
    handles: &[FocusHandle],
    disabled: &[bool],
    window: &mut Window,
    cx: &mut App,
) -> Option<usize> {
    if event.keystroke.modifiers.modified() || window.default_prevented() {
        return None;
    }
    let step = key_step(&event.keystroke.key, arrows, LayoutDirection::global(cx))?;
    let current = handles
        .iter()
        .position(|handle| handle.is_focused(window))?;
    let enabled: Vec<bool> = disabled.iter().map(|disabled| !disabled).collect();
    let target = self::step(&enabled, Some(current), step, WRAP)?;
    cx.stop_propagation();
    window.prevent_default();
    window.focus(&handles[target], cx);
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(disabled: &[bool], selected: Option<usize>, focused: Option<usize>) -> Vec<Slot> {
        disabled
            .iter()
            .enumerate()
            .map(|(ix, &disabled)| Slot {
                disabled,
                selected: selected == Some(ix),
                focused: focused == Some(ix),
            })
            .collect()
    }

    /// gpui-base's tab tests `arrows_move_focus_skip_disabled_tabs_and_wrap`, `home_and_end_reach_the_outer_enabled_tabs`,
    /// `a_vertical_list_roves_with_up_and_down` and `horizontal_arrows_follow_the_global_rtl_direction` as rows of the
    /// pure moves: four items, the third disabled. (name, key, arrows, rtl, from, expected)
    #[test]
    fn keys_move_skip_disabled_items_and_wrap() {
        let four = [true, true, false, true];
        type Row = (
            &'static str,
            &'static str,
            Arrows,
            bool,
            usize,
            Option<usize>,
        );
        let rows: [Row; 12] = [
            (
                "right moves on",
                "right",
                Arrows::Horizontal,
                false,
                0,
                Some(1),
            ),
            (
                "the disabled item is skipped",
                "right",
                Arrows::Horizontal,
                false,
                1,
                Some(3),
            ),
            (
                "wraps past the last",
                "right",
                Arrows::Horizontal,
                false,
                3,
                Some(0),
            ),
            (
                "wraps before the first",
                "left",
                Arrows::Horizontal,
                false,
                0,
                Some(3),
            ),
            (
                "skips the disabled item back",
                "left",
                Arrows::Horizontal,
                false,
                3,
                Some(1),
            ),
            (
                "a row ignores down",
                "down",
                Arrows::Horizontal,
                false,
                0,
                None,
            ),
            (
                "a column ignores right",
                "right",
                Arrows::Vertical,
                false,
                0,
                None,
            ),
            (
                "a column moves down",
                "down",
                Arrows::Vertical,
                false,
                0,
                Some(1),
            ),
            (
                "end reaches the last enabled",
                "end",
                Arrows::Horizontal,
                false,
                0,
                Some(3),
            ),
            (
                "home reaches the first",
                "home",
                Arrows::Vertical,
                false,
                3,
                Some(0),
            ),
            (
                "right to left: left is next",
                "left",
                Arrows::Horizontal,
                true,
                0,
                Some(1),
            ),
            (
                "a radio group takes every arrow",
                "up",
                Arrows::Both,
                true,
                1,
                Some(0),
            ),
        ];
        for (name, key, arrows, rtl, from, expected) in rows {
            let direction = match rtl {
                true => LayoutDirection::Rtl,
                false => LayoutDirection::Ltr,
            };
            let target =
                key_step(key, arrows, direction).and_then(|key| step(&four, Some(from), key, WRAP));
            assert_eq!(target, expected, "{name}");
        }
        assert_eq!(key_step("a", Arrows::Both, LayoutDirection::Ltr), None);
    }

    /// The one highlight rule, for the other widgets' moves (menu: wraps; list box and virtual list: stop, page 3
    /// here) on five items, the third disabled: (name, from, step, rule, expected).
    #[test]
    fn step_wraps_or_stops_pages_and_starts_from_nothing() {
        let five = [true, true, false, true, true];
        let list = Rule {
            ends: Ends::Stop,
            page: 3,
        };
        type Row = (&'static str, Option<usize>, Step, Rule, Option<usize>);
        let rows: [Row; 16] = [
            (
                "menu: Down from nothing is the first",
                None,
                Step::Next,
                WRAP,
                Some(0),
            ),
            (
                "menu: Up from nothing is the last",
                None,
                Step::Previous,
                WRAP,
                Some(4),
            ),
            (
                "menu: wraps past the last",
                Some(4),
                Step::Next,
                WRAP,
                Some(0),
            ),
            (
                "menu: skips the disabled item",
                Some(1),
                Step::Next,
                WRAP,
                Some(3),
            ),
            (
                "list: stops at the last",
                Some(4),
                Step::Next,
                list,
                Some(4),
            ),
            (
                "list: stops at the first",
                Some(0),
                Step::Previous,
                list,
                Some(0),
            ),
            (
                "list: skips the disabled item back",
                Some(3),
                Step::Previous,
                list,
                Some(1),
            ),
            (
                "list: a page skips disabled items",
                Some(0),
                Step::PageDown,
                list,
                Some(4),
            ),
            (
                "list: a page stops at the end",
                Some(3),
                Step::PageDown,
                list,
                Some(4),
            ),
            ("list: a page back", Some(4), Step::PageUp, list, Some(0)),
            (
                "list: a page from nothing is the first",
                None,
                Step::PageDown,
                list,
                Some(0),
            ),
            (
                "list: a page up from nothing is the last",
                None,
                Step::PageUp,
                list,
                Some(4),
            ),
            ("home", Some(3), Step::First, list, Some(0)),
            ("end", Some(0), Step::Last, WRAP, Some(4)),
            ("a page never wraps", Some(4), Step::PageDown, WRAP, Some(4)),
            ("first with nothing enabled", None, Step::First, list, None),
        ];
        for (name, from, key, rule, expected) in rows {
            let enabled: &[bool] = match name {
                "first with nothing enabled" => &[false, false],
                _ => &five,
            };
            assert_eq!(step(enabled, from, key, rule), expected, "{name}");
        }
    }

    /// gpui-base's `tab_enters_on_the_selected_tab_and_leaves_with_one_press` and
    /// `without_a_selection_the_first_enabled_tab_is_the_stop`: (name, disabled, selected, focused, stop).
    #[test]
    fn one_tab_stop_focused_then_selected_then_first_enabled() {
        type Row = (
            &'static str,
            &'static [bool],
            Option<usize>,
            Option<usize>,
            Option<usize>,
        );
        let rows: [Row; 5] = [
            (
                "the selected item",
                &[false, false, false],
                Some(1),
                None,
                Some(1),
            ),
            (
                "no selection: the first enabled",
                &[true, false, false],
                None,
                None,
                Some(1),
            ),
            (
                "focus wins over selection",
                &[false, false, false],
                Some(1),
                Some(2),
                Some(2),
            ),
            (
                "a disabled selection is skipped",
                &[false, true],
                Some(1),
                None,
                Some(0),
            ),
            ("nothing enabled", &[true, true], None, None, None),
        ];
        for (name, disabled, selected, focused, stop) in rows {
            assert_eq!(
                tab_stop(&slots(disabled, selected, focused)),
                stop,
                "{name}"
            );
        }
    }
}
