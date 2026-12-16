# Select and combobox

[`Select`](../crates/widgets/src/select.rs) is a dropdown (WAI-ARIA APG's select-only combobox);
[`Combobox`](../crates/widgets/src/combobox.rs) is an editable one with list autocomplete and automatic selection,
its input the [`TextField`](widgets-text-field.md). Both sit on gpui-base's controlled roots, crate-internal since 0.4.0
([`SelectRoot`](../crates/widgets/src/select_root.rs), [`ComboboxRoot`](../crates/widgets/src/combobox_root.rs)) and
the overlay layer ([widgets-overlays.md](widgets-overlays.md)); the shared list is
[select_list.rs](../crates/widgets/src/select_list.rs). Ports: gpui-kit's component select, combobox and searchable
list, React Aria's selection and combobox rules ([ledgers](../third_party/gpui-kit/PORTED.md),
[React Aria](../third_party/react-aria/PORTED.md)).

```rust
let items = vec![SelectItem::new("Nairobi").group("Africa").description("Kenya"), SelectItem::new("Tokyo").value("tyo")];
let city = cx.new(|cx| SelectState::new(items, Some(0), cx));   // SelectEvent::Change(Option<usize>)
Select::new("city", &city).label("City").placeholder("Pick a city").cleanable(true).description("Where you live")
let lang = cx.new(|cx| ComboboxState::new(items, None, |cx| TextField::new("lang-field", cx), window, cx)
    .with_filter(starts_with).allows_custom_value(true));     // ComboboxEvent::Change(Option<usize>) | Query(text)
```

## How it decides

Pure functions with table tests: `transition(popup, input, selected, enabled, loading)` (`Open`, `Highlight`,
`Hover`, `Commit`, `Pick`, `Cancel`; an empty list does not open unless loading; rejected inputs come back
unchanged), `resolve` (roving.rs's one highlight rule with the list box's row: skip disabled options, stop at the
ends, pages are ten), `type_ahead` ([type_ahead.rs](../crates/widgets/src/type_ahead.rs), shared with menus and the
virtual list: a repeated letter cycles; Space extends a search running within 500 ms), `matches` with a filter
(`contains` by default, `starts_with`, or any

function), `lines` (group headers, dividers, the loading row) and the combobox's `settle` (React Aria's
`commitValue`: leaving the field or Enter while closed reverts edited text to the chosen label, or with custom values
lets it stand and clears the choice; emptying the field clears the choice at once).

Options carry a `value`: a select or combobox keeps its choice by value through `set_items`. Code setters send no
events: `set_selected_index`/`set_selected_value`, a combobox's `set_text`, `clear_selection`, and `set_loading`
(a loading row, the listbox reads busy). A combobox list closed because nothing matched reopens when matching
options arrive while the field has focus.

## Keys, pointer, touch

The full tables are the doc comments on `Select` and `Combobox`. Only keys and code scroll the active option into
view; hover moves it without scrolling. A click or tap on the trigger toggles, on an option chooses, outside closes;
a finger's tap on a combobox's field opens its list (Flutter), a mouse click places the caret. The ▾ and the ✕ of a
`cleanable` widget are at least `size.min_touch_target` wide and tall; rows are at least that tall. A drag scrolls.

## Size and placement

The list is the trigger's width (`menu_width` to change; labels end in an ellipsis), at most `size.list_max_height`
(`menu_max_height`) and never taller than the room the popup has beside the trigger: it opens below, flips above when
there is more room there, and keeps clear of the window insets (safe area, on-screen keyboard). Only the rows in view
are built (GPUI's `uniform_list`), so long lists stay cheap; every line is one row tall (two text lines when any
option has a description). Right-to-left layout mirrors the trigger and the rows.

## Screen readers

A select's root is a `ComboBox` node: label, value, expanded, `has_popup` listbox, `controls` its listbox while open,
a description (the description, or the error while invalid), `invalid`, `required`. A combobox's focused text field
is the combobox (APG): an `EditableComboBox` with the same states plus `autocomplete` list, set through the field's
a11y hook; its root takes no role (`Semantics::Input`). The list is a labelled `ListBox` (busy while loading) of
`ListBoxOption`s with position, set size
and description; group headers are labelled `Group`s; the loading row a `ProgressIndicator`. A select focuses its
listbox, so the active option is its active descendant; a combobox keeps focus in its field and the active option
claims it with patch 0109's `aria_active_descendant_for`, so it is announced. Ids: `<id>` (a select; a combobox's
node keeps its field's id), `<id>-listbox`, `<id>-option-<n>`, `<id>-clear`.


## Look, parts, states and motion

Theme defaults are as gpui-kit's look (`input`/`ring`/`danger` outline, `material.surface`, `accent` active row,
`muted` chosen row with a ✓). The contract is in [widgets-styling.md](widgets-styling.md): `.w(…)` etc. style the
outer box; `.part(SelectPart::…, |s| …)` and `.part_state(part, State::…, |s| …)` (the shared `State`) layer over the
theme; `.motion(|m| …)` overrides `SelectMotion`. One `Option` style row height sets every row (a uniform list).

| Parts | States set | Motion (`SelectMotion`, theme default) | Slots |
|---|---|---|---|
| `Trigger`, `Value`, `Caret`, `Clear`, `Surface`, `Option`, `OptionIcon`, `OptionDescription`, `Check`, `GroupHeader`, `Loading`, `HelpText` | trigger: `FocusVisible`, `Open`, `Invalid`, `Disabled`; option: `Hovered` (pointer), `Selected` (highlighted), `Checked` (chosen), `Disabled`; surface, loading row: `Busy` | `open` (`motion.open`), `close` (`motion.close`), `highlight` (`motion.hover`) | `render_item` (row content), `render_value` (a select's trigger value) |

Tests: `cargo test -p parallax-widgets select combobox`; demo rows in [widgets-checks.md](widgets-checks.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
