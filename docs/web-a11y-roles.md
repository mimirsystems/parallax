# Web accessibility: roles, text fields, native views

What each AccessKit node becomes in [parallax-web](../crates/web/)'s semantics DOM ([web-a11y.md](web-a11y.md)): one
table, AccessKit role → Flutter's flags and `ui.SemanticsRole` (`ROLES` in
[node.rs](../crates/web/src/semantics/node.rs)), then Flutter's precedence (`get_engine_semantics_role`) and each
role's element, ARIA role and behaviours (`EngineSemanticsRole::spec` in
[role.rs](../crates/web/src/semantics/role.rs)). To give an AccessKit role a web role, add its `ROLES` row.

| AccessKit | DOM |
|---|---|
| no role row, with a label | a sized `<span>` (leaf) or `role="group"` + `aria-label` (container); `role="none"` unlabelled in a menu |
| `Label` (GPUI's text) | its value as the label |
| `Button`, or any leaf with `Click` | `role="button"`, the label as text, `aria-disabled` |
| `CheckBox`, `RadioButton`, `Switch`, `RadioGroup` | `role="checkbox"` / `"radio"` / `"switch"` + `aria-checked`, `"radiogroup"` |
| `Heading` + `level`, or a labelled leaf `Banner`/`Header` | `<hN>` (`h2` without a level) |
| `Banner`, `Header` (else) | `<header>` |
| `Image` | `role="img"` + `aria-label` (with children: a `<px-semantics-img>` over them) |
| `Slider`, or `Increment` / `Decrement` | `<input type="range" role="slider">`, a surrogate value, `aria-valuetext` |
| `ScrollView`, or any node with a scroll range | `role="group"` (`"list"`, `"listbox"`, `"grid"` for those), `overflow-y` / `-x: scroll`, an overflow element sized to the extent |
| `TextInput`, `SearchInput`, `UrlInput`, `PhoneNumberInput`, `EmailInput`, `PasswordInput`, `MultilineTextInput` | `<input type=text/search/url/tel/text+inputmode=email/password>` or `<textarea>`, below |
| `Link` | `<a href>` (AccessKit's `url`), tappable |
| `Dialog`, `AlertDialog` | `role="dialog"` / `"alertdialog"`, `aria-modal`, `aria-label`; focuses its first focusable node unless one asked for focus |
| `Tab`, `TabList`, `TabPanel` | `role="tab"` (`aria-selected`) / `"tablist"` / `"tabpanel"` |
| `Table`, `Row`, `Cell`, `ColumnHeader` | `role="table"`, `"row"`, `"cell"`, `"columnheader"` |
| `Grid`, `GridCell` (Parallax) | `role="grid"`, `"gridcell"` (`aria-selected`, tappable) |
| `ComboBox`, `ListBox`, `ListBoxOption` (Parallax); `EditableComboBox`: a text field whose `<input>` has `role="combobox"` and the states (APG) | `role="combobox"` (the label as `aria-label`, the value as its text: APG's select-only combo box; `aria-expanded`), `"listbox"`, `"option"` (`aria-selected`, position, tappable) |
| `Tooltip` (Parallax) | `role="tooltip"` |
| `List`, `ListItem` | `role="list"`, `"listitem"` + `aria-posinset` (AccessKit's position + 1) and `aria-setsize` (the item's or its list's) |
| `Menu`, `MenuBar`, `MenuItem…` | `role="menu"` / `"menubar"` owning their items (`aria-owns`), `"menuitem"` (`aria-haspopup`), `"menuitemcheckbox"` / `"menuitemradio"` |
| `Alert`, `Status`, `ProgressIndicator` | `role="alert"`, `"status"`, `"progressbar"` + `aria-valuemin/max/now` |
| `Complementary`, `ContentInfo`, `Main`, `Navigation`, `Region`, `Form` | the landmark roles; `<form>` |
| `invalid`, `controls`, `labelled_by`, `described_by`, `active_descendant`, `has_popup`, `auto_complete`, `busy`, `hidden` | `aria-invalid`, `aria-controls`, `aria-labelledby`, `aria-describedby`, `aria-activedescendant`, `aria-haspopup`, `aria-autocomplete`, `aria-busy`, `aria-hidden` (`ARIA_STATES` in [roles.rs](../crates/web/src/semantics/roles.rs); a focused field's go on the IME mirror) |
| `live` | announced through `<px-announcement-polite>` / `-assertive>` (assertive: Parallax's addition) |
| `Focus` action | `tabindex="0"`; GPUI's focus moves DOM focus after the update |
| `selected`, `expanded`, `required`, `description`, `owns` | `aria-current` (`aria-selected` on tabs, rows, options and grid cells), `aria-expanded`, `aria-required`, `aria-description`, `aria-owns` |

## Text fields and the IME mirror

GPUI's text input on the web runs through gpui_platform_web's IME mirror, a hidden `<textarea>` that holds DOM focus while a
field has GPUI's focus ([web-text-input.md](web-text-input.md)). The field's `<input>`
([text_field.rs](../crates/web/src/semantics/text_field.rs)) is what a screen reader finds and reads (label, value,
hint, required, type; a password's `<input>` stays empty, as Flutter's). Focusing it sends `Focus`; GPUI focuses the field, gpui_platform_web gives the mirror DOM focus, and
the next update hands the field over: the mirror gets `id="px-<window>-text-editing-element"` (`DomIds`), the field's `aria-label`,
`aria-description`, `aria-required`, `aria-expanded` and `ARIA_STATES`, the field's element `aria-owns` it and its own `<input>` is `hidden`. Typing,
IMEs and software keyboards then work as they do without a screen reader. When GPUI's focus leaves, the mirror loses
the labels and the `<input>` comes back. [Patch 0085](../patches/0085-web-a11y-focus-sharing.patch): the mirror keeps
those attributes when it swaps its element (a password field), and on touch browsers gpui_platform_web's keyboard-hide path
no longer takes DOM focus back from an element a screen reader focused.

## Native views

[Patch 0086](../patches/0086-web-a11y-native-views.patch): before each tree update gpui_platform_web says which nodes are
native views' placeholders ([a11y-core.md](a11y-core.md)) and gives each view's wrapper an id
(`<gpui-native-view id="gpui-native-view-N">`). A placeholder's element `aria-owns` it (Flutter's platform_view.dart),
so the view's own DOM reads in the tree's order; a hidden placeholder drops it and sets `aria-hidden` on the view.
Safari has no `aria-owns` (webkit 223798): there the view reads where it is in the DOM, before the tree, as in
Flutter. A placeholder with a grafted tree (`set_accessibility_tree`) is no platform view: the graft's nodes render
under it, with their own action target.

## Input back to GPUI

DOM `click` → `Click` (GPUI's fallback is a mouse click at the node); `focus` → `Focus`; the slider's `change` →
`Increment` / `Decrement`; a scroll → `SetScrollOffset`. Parallax's elements take no pointer events (GPUI's listeners
are on the canvas; AT hit tests ignore `pointer-events`), so every event on them is assistive technology's: Flutter's
`ClickDebouncer` and gesture modes are dropped. Keys pressed while a semantics element has DOM focus are copied to
GPUI's key listeners (the IME mirror); a copy GPUI handled stops the original (Tab moves GPUI's focus, not the DOM's).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
