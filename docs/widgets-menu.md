# Widget menus: dropdown and context menu

[`menu.rs`](../crates/widgets/src/menu.rs): menus ported from GPUI Kit's component menus
([ledger](../third_party/gpui-kit/PORTED.md)), Radix's submenu grace area ([ledger](../third_party/radix/PORTED.md)),
with the WAI-ARIA [menu button](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/) and
[menu](https://www.w3.org/WAI/ARIA/apg/patterns/menubar/) keyboard. Popup pieces: [widgets-overlays.md](widgets-overlays.md).

```rust
let items = [
    MenuItem::new("Rename").action(Box::new(Rename)),                 // shortcut from Rename's key binding
    MenuItem::new("Delete").danger().on_select(|window, cx| …),
    MenuItem::separator(),
    MenuItem::label("View"),                                          // names the group below it
    MenuItem::checkbox("Word wrap", wrap).close_on_select(false).on_select(…),
    MenuItem::new("Red").leading(|_, _| swatch()).content(|_, _| fancy_label()),
    MenuItem::submenu("Share", [MenuItem::new("Mail")]),
];
DropdownMenu::new("edit").accessibility_label("Edit").action_context(editor_focus).trigger(Button::new("b").child("Edit")).items(items.clone());
ContextMenu::new("row").accessibility_label("Row").on_open_change(|open, _, _| …).child(row).items(items);
```

A dropdown's rows take its trigger's control size (`Button::size`), a context menu's `Medium`; `.row_size(ControlSize)`
picks another. A row is that size's height, at least `size.min_touch_target` while the last input is a touch.

Items are data given on every render. A chosen row closes the menu, gives focus back, then runs its handler or
dispatches its action (to `action_context`, else where focus went). `.open(bool)` makes a menu controlled;
`on_open_change` reports user requests. An empty menu (nothing to choose) never opens: a context menu then lets the
press reach the enclosing context menu. Separators at the ends or doubled are not drawn.

## Input

| Input | Result |
|---|---|
| Click, tap, Enter, Space on the dropdown's button; Down / Up | Toggles it; opens on the first / last row |
| Right click, long press, Shift+F10, the Menu key on a context menu's element | Opens at the pointer, the finger, or the element's bottom start corner. The innermost region with rows wins; a long press a text field or covering overlay claimed opens nothing |
| Down / Up, Home / End, letters | Moves the highlight (skipping what cannot be chosen, wrapping; type-ahead), scrolling it into view |
| Right / Left (mirrored in RTL), Enter / Space, Escape, Tab | Opens / closes a submenu; chooses; closes one level; closes the menu and moves focus on |
| Pointer | Highlights the row under it (leaving clears it); a submenu row opens its submenu; crossing sibling rows on the way to an open submenu (Radix's grace area, 300 ms) keeps it open |

## Size, scrolling, screen readers

The surface is at least four control heights wide and at most `size.menu_max_width` (labels truncate); rows scroll
past `size.menu_max_height` or the room the window leaves (insets and keyboard included). A dropdown flips above its
button when only that side has room; a menu opens scrolled to its checked row. Roles: `Menu` (submenus named after
their row), `MenuItem`, `MenuItemCheckBox`, `MenuItemRadio` with toggled, expanded, disabled, `keyboard_shortcut`,
position in set; radio runs and labelled sections are `Group`s (a label names its group); the button and submenu
rows say `has_popup: Menu`. The highlighted row is the tree's focus.

## Styling ([widgets-styling.md](widgets-styling.md))

`Styled` on either menu styles every level's surface. `.part(MenuPart::…, |s| …)` and `.part_state(part, State::…, |s| …)`
layer over the theme's look; `.motion(|m| …)` changes transitions, reduce motion still applies. Slots: the dropdown's
trigger (`Button`), a row's `leading` element and `content`.

| Parts | States (precedence order) | `MenuMotion` (theme default) |
|---|---|---|
| `Surface`, `Item`, `ItemIcon`, `ItemLabel`, `ItemShortcut`, `Check`, `SubmenuIndicator`, `Separator`, `GroupLabel` | shared `State`: `Selected` (highlighted row), `Checked`, `Open` (submenu row), `Disabled` | `open` (`motion.open`), `close` (`motion.close`), `submenu` (`motion.open`), `highlight` (`motion.hover`) |

## Parity

| Feature | gpui-kit | Flutter | React Aria / Radix | Here |
|---|---|---|---|---|
| Max height, scrolling, keep highlight / checked row in view | yes | yes | yes | yes |
| Flip, insets, max/min width, truncation | yes | yes | yes | yes |
| Actions with bound shortcuts, custom and icon rows, danger | yes | yes (shortcuts) | slots | yes |
| Keep open on select, controlled open | — | yes | yes | yes |
| Submenu grace area | — | hover delay | yes | yes (Radix) |
| Groups, set positions, has-popup | partial | yes | yes | yes |
| Links and external-link icon, `check_side` | yes | — | — | deferred: `on_select` + `cx.open_url`; layout is theme data |
| Scrollbar | yes | yes | native | deferred: Parallax has no scrollbar widget yet |
| Press-drag-release, close when the trigger scrolls away | — | yes | yes | deferred (desktop nicety / policy) |
| Space extending type-ahead | — | — | yes | deferred (rare in menus) |
| Any element as trigger, app menu bar, native menus | yes | yes | yes | `parallax-system` has the real OS menus |

## Tests

`cargo test -p parallax-widgets menu`: tables for navigation, Right/Left, type-ahead, sections and groups, set
positions, row colours, shortcut text per OS, scroll offsets and the grace area; then keyboard, RTL, mouse, touch,
context menus (nesting, covered, text field, keyboard corners, reopening), actions, controlled open, scrolling,
styling and motion overrides, and the accessibility tree on GPUI's test platform. Demo rows: examples/widgets.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
