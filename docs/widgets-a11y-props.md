# Widget accessibility properties

Which accessibility property each widget sets, and what each platform's screen reader gets from it. The setters
are GPUI's (`StatefulInteractiveElement`), several added by our fork: [patch 0108](../patches/0108-a11y-form-properties.patch)
(`aria_has_popup`, `aria_autocomplete`, `aria_invalid`, `aria_required`, `aria_disabled`, `aria_busy`,
`aria_modal`, `aria_hidden`), [0109](../patches/0109-a11y-relations.patch) (`aria_controls`,
`aria_labelled_by`, `aria_described_by`, `aria_active_descendant_for`) and
[0110](../patches/0110-a11y-modal-blocks-background.patch) (a modal node hides what is painted under it). How the tree is built: [a11y-core.md](a11y-core.md). Widget rules: [widgets.md](widgets.md).

## Relations

- `aria_controls(id)` names the target's `accessibility_id`, so give the controlled element one, unique in the
  window (a widget derives it from its own: `"{id}-listbox"`). A closed popup's name is dropped.
- `aria_labelled_by(id)` / `aria_described_by(id)` name the label's and the description's `accessibility_id` the
  same way (`aria-labelledby` / `aria-describedby`): a [form row](widgets-form.md) names its control by its visible
  label and describes it by its help line or error.
- `aria_active_descendant_for(&focus_handle)` goes on the highlighted option, naming the handle that keeps keyboard
  focus (a combobox's field, a select's trigger, a menu's container). Only while that handle is focused; one
  element per frame. The tree's focus stays on the field, so typing and the IME keep working.

## Which widget sets what

| Widget | Element | Setters |
|---|---|---|
| Select (fix-lists) | trigger (`ComboBox`) | `aria_has_popup(Listbox)`, `aria_expanded`, `aria_controls(listbox)` while open, `aria_required` / `aria_invalid` from the form state |
| Select, Combobox (fix-lists) | listbox | `accessibility_id(…-listbox)`; `aria_busy` while rows load |
| Select, Combobox (fix-lists) | highlighted option | `aria_active_descendant_for(&trigger_or_field_focus)` (replaces the ancestor-only `aria_active_descendant()`, which never fired in a deferred popup) |
| Combobox (fix2-shared) | field | `Role::EditableComboBox` and the Select trigger's setters plus `aria_autocomplete(List)`, on the focused text field (APG); the wrapper takes no role (`Semantics::Input`) |
| DropdownMenu, ContextMenu (fix-menu) | trigger button | `aria_has_popup(Menu)`, `aria_expanded`, `aria_controls(menu)` while open |
| Menu (fix-menu) | submenu item | `aria_has_popup(Menu)` (web: wins over Flutter's guess from `expanded`) |
| Dialog, sheets (fix-dialog) | dialog node | `aria_modal(true)` in place of `a11y_synthetic_children(…set_modal())`; 0110 then hides the page under it |
| DatePicker (fix-dates) | trigger | `aria_has_popup(Dialog)` (APG date picker dialog), `aria_expanded`, `aria_controls(calendar)` |
| Form, FormRow (form-a11y) | form; label, message; control or its group | `Role::Form`; `Role::Label` + `accessibility_id`; `aria_labelled_by`, `aria_described_by`, `aria_invalid`, `aria_required` ([widgets-form.md](widgets-form.md)) |
| TextField (fix-text) | field | `aria_required`, `aria_invalid` with the message as `aria_description` |
| ScrollView, VirtualList (lists) | Refresh button | `aria_busy` while refreshing |
| VirtualList (lists) | highlighted row | `aria_active_descendant_for(&list_focus)`; the sticky header copy `aria_hidden(true)` |
| ListRow, Avatar (lists) | subtitle, value; a nameless avatar | `aria_description`, `aria_value`; `aria_hidden(true)` (decorative) |
| Popover (fix-overlay-core) | trigger | `aria_has_popup(Dialog)`, `aria_expanded`, `aria_controls` |
| Popover (fix-overlay-core) | content | `aria_hidden(true)` while it fades out closed (audit's DEFER row) |
| Button, toggles (fix-overlay-core, toggles) | control | `aria_disabled` can replace the `A11yDisabled` wrapper; Checkbox, Radio: `aria_required` / `aria_invalid` once forms have validation |
| AppBar (nav) | title | `Role::Heading` + `aria_level` (`heading_level`, 1 by default), on the large title while it shows, else the toolbar's |
| Tabs (nav) | tab list, tabs, panel | `Role::TabList` + `aria_orientation`; `Role::Tab` + `aria_selected`, `aria_position_in_set`, `aria_controls(panel)`; `Role::TabPanel` named by its tab |
| TabBar (nav) | bar, items | `Role::TabList` + `aria_orientation` (vertical on a rail); `Role::Tab` + `aria_selected`, the badge as `aria_description` |
| NavigationDrawer | landmark, list, items | `Role::Navigation` named; `Role::TabList` vertical; `Role::Tab` + `aria_selected`, position, the badge as `aria_description`; headlines `Role::Heading` level 2 |
| SearchBar | field | `Role::SearchInput` on the field's node (`set_a11y_override`), named by `accessibility_label` |
| SegmentedControl (nav) | group, segments | `Role::RadioGroup`; `Role::RadioButton` + `aria_toggled`, `aria_selected`, `aria_position_in_set` |
| Toast (feedback) | toast | `Role::Status` + `aria_live(Polite)`, or `Role::Alert` + `Assertive` for danger; `aria_hidden` while it leaves |
| ProgressBar, Spinner (feedback) | indicator | `Role::ProgressIndicator`, `aria_numeric_value` / min / max, `aria_value` (value text); `aria_busy` and no value while endless |
| Skeleton, Badge (feedback) | shapes; the badge's child | `aria_hidden` shapes inside a busy group (`aria_busy`); the badge text as the child's `aria_description` |
| LevelBar, Banner (feedback) | meter; strip | `Role::Meter` + value / min / max / `aria_value`; `Role::Status` + `aria_live(Polite)` named by the title |
| Expander, Carousel, SpinButton, SplitButton | header; pages; spin; halves | `aria_expanded` on the header button; `Role::Group` pages "Page N of M", hidden ones `aria_hidden`; `Role::SpinButton` + value / min / max / step, Increment and Decrement; `Role::Group` of two buttons, the arrow `aria_has_popup(Menu)` |
| TimeDial | group; toggles; face | `Role::Group` named by the time; toggle buttons (`aria_toggled`) with `aria_value`, Increment and Decrement; the face `Role::Slider` + value / min / max / step, Increment and Decrement |

## What each platform gets

Per property and platform (macOS, Windows, Linux, Android, iOS, web), with what each cannot express:
[widgets-a11y-platforms.md](widgets-a11y-platforms.md).

## Roles the widgets use

Desktop adapters map every AccessKit role. Web ([web-a11y-roles.md](web-a11y-roles.md)): combobox, listbox, option,
tooltip, grid and gridcell are Parallax's rows (Flutter's engine has none); a `SpinButton` is an
`<input type="range">` and reads as a slider. Android: combo boxes and menus are `Spinner`s, dialogs (alert too)
`android.app.Dialog`, options and cells read their place from collection info; a tooltip node has no class. iOS:
combo boxes, menu items and clickable options and grid cells carry the Button trait; a tab list has no tab-bar
trait (adding one would need a VoiceOver run by ear first).

Custom actions (a row's Delete, Archive): [widgets-a11y-actions.md](widgets-a11y-actions.md).

## Tests

Setters: `form_tests`, `relations::tests`, `modal::tests` ([patch-test.sh](patch-tests.md)). Adapters: AT-SPI
`properties` (`cargo test -p parallax-accesskit-atspi-common --manifest-path build/parallax-gpui/Cargo.toml`),
Windows `properties` (CI), Android `form_states_reach_the_node_info`, web `aria_states` and the text field rows
([web-a11y.md](web-a11y.md)); custom actions: `custom_actions*` rows (macOS only built). Runs by ear (a combobox,
an invalid required field, a modal dialog, custom actions under each screen reader) were dropped by the owner (2026-12-09).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
