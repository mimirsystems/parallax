# Lists, rows and swipe actions

[`list.rs`](../crates/widgets/src/list.rs) draws short lists (settings screens), [`virtual_list.rs`](../crates/widgets/src/virtual_list.rs)
long ones; both build their rows from [`ListRow`](../crates/widgets/src/list.rs). Scrolling and pull to refresh:
[widgets-scroll-view.md](widgets-scroll-view.md). Cards and avatars: [widgets-card-avatar.md](widgets-card-avatar.md).
Styling contract: [widgets-styling.md](widgets-styling.md).

```rust
List::new("settings").list_style(ListStyle::InsetGrouped).section(
    ListSection::new("network").header("Network").footer("…")
        .row(ListRow::new("wifi").title("Wi-Fi").trailing(wifi_switch))
        .row(ListRow::new("bt").title("Bluetooth").accessory(Accessory::Value("On".into()))
            .accessory(Accessory::Chevron).on_click(open_bluetooth)))
```

- **Looks** (`ListStyle`): `Plain`, `Grouped`, `InsetGrouped` (UIKit's table styles, Flutter's `CupertinoListSection`);
  `Separators::{None, Full, Inset}` (inset starts where the text does). A section header is a level-2 heading.
- **Row slots**: `leading`, `title` + `subtitle` (or a `content` element), `trailing`, accessories (`Chevron`,
  mirrored in RTL; `Checkmark`; `Value(text)`; `Switch(on)`). Its surface is at least `lists.row_min_height` and the
  touch target. A `Switch(on)` row is one switch (Flutter's `SwitchListTile`): its click toggles it (the app flips
  the value in `on_click`) and screen readers hear a switch and its state, not a button with a value; a `trailing`
  switch is a control of its own in a list item.
- **A row with `on_click`** is a focusable button (Tab, Enter, Space, tap, a screen reader's Click); without, a list
  item. `selected(bool)` sets the selected look and `aria-selected`; `disabled(true)` mutes it and skips it.
- **Swipe actions**: `trailing_actions` / `leading_actions` ([`SwipeAction`](../crates/widgets/src/list.rs),
  `destructive()`, `tint`). A horizontal drag competes with the list's vertical pan through GPUI's touch arena
  (`TouchDragKind::Horizontal`: the behaviour table's touch slop decides), so a vertical drag still scrolls and a tap
  still taps. On release, React Native Gesture Handler's rule opens past half the actions; past them and 40% of the
  row (or flung mostly along it) a full swipe slides the row out and runs the outermost action (Flutter's
  `Dismissible`, one rule with the toast's: `swipe::Dismiss`, theme `lists.swipe_dismiss`). A tap on an
  open row or anywhere else closes it. Every action is also a **context-menu item** on the row (right click, long
  press, Shift+F10, the Menu key, a screen reader's "show context menu") and a **screen-reader custom action**
  (patch 0120: TalkBack's and VoiceOver's actions menus, AT-SPI actions, buttons on the web).
- **Reorder** (`ListSection::on_reorder`, `VirtualList::on_reorder`, [reorder.rs](../crates/widgets/src/reorder.rs)):
  a grip on each row; a mouse press or a finger on it drags the row (a finger claims the touch, so it never scrolls),
  the rows it passes slide aside (Flutter's `SliverReorderableList`: a row is passed at its middle) and it lands with
  `ListMotion::reorder`. Near a virtual list's edge the list scrolls (gpui-kit's `AutoScroll` speed); a static list
  asks its scroll view (patch 0111's reveal). Alt+Up / Alt+Down (Option on a Mac) move the focused or highlighted row;
  screen readers get "Move up" / "Move down" (`move_labels`). `on_reorder(from, to)`: the app moves its data.
- **Animated layout** (`List::animated_layout(true)`): rows spring to their new places on insert, remove and reorder
  ([motion-layout-siblings.md](motion-layout-siblings.md)).
- **`VirtualList`** + app-owned `VirtualListState`: rows per section built only while visible (GPUI's `list`,
  variable heights), optional section headers that stick at the top, `SelectionMode::{None, Single, Multiple}`.
  It is one Tab stop, a listbox: arrows, Home/End, Page Up/Down move the highlight (the row is the list's active
  descendant, patch 0109), Space chooses (toggles in multiple), Enter acts, Ctrl/Cmd+A selects all, Shift+F10 opens
  the highlighted row's actions; `VirtualListEvent::{Activate, SelectionChange}`. Its rows' own `on_click` is
  replaced by the list's. **Type to find** (`text_value`): letters typed within 1 s join a search that moves the
  highlight to the next row starting with it (React Aria's `useTypeSelect`; a repeated letter cycles, as in menus and
  selects: [type_ahead.rs](../crates/widgets/src/type_ahead.rs)). **Range selection** (multiple): Shift+click
  and Shift+arrows/Home/End/Page keys extend from the anchor, replacing the last range (React Stately's selection
  manager). A scrollbar: `.scrollbar(Scrollbars::…)` ([widgets-scrollbar.md](widgets-scrollbar.md)).
  `.track_scroll(&handle)` mirrors the list's offset into a GPUI `ScrollHandle` for scroll-linked effects (a tab
  bar's `hide_on_scroll`, an app bar, parallax-style's `scroll_value`); GPUI's list keeps no handle, so only the
  offset is mirrored (the handle's bounds and max offset stay zero).
  **A feed** (`.item(|ix, window, cx| element)` instead of `.row`): each row is the app's own element (a post, a
  card), not a `ListRow`; the list is ARIA's `feed`, with no highlight, selection, separators or swipe actions
  (arrows still scroll row by row). `VirtualListState::push_rows(n)` adds a page at the end and keeps the scroll
  position and the rows' measured heights; `set_rows` starts the list over (top, heights measured again). Paraphrase's
  Home feed is one ([examples-demo-frame-rate.md](examples-demo-frame-rate.md)).

## Parts, states, motion

| Parts (`ListPart`) | States a row sets | Motion (`ListMotion`) |
|---|---|---|
| `List`, `Section`, `Header`, `Footer`, `Row` (surface; GPUI `Styled` on a row is the box around it), `Leading`, `Title`, `Subtitle`, `Trailing`, `Accessory`, `Separator`, `Action`, `Handle` (the reorder grip) | `Hovered`, `Pressed`, `FocusVisible`, `Selected`, `Open` (swiped open), `Disabled` | `highlight` (`theme.motion.hover`), `swipe` (`theme.motion.swipe`, a spring that keeps the fling), `reorder` (rows sliding aside, a drop landing; `theme.motion.swipe`) |

A `List`'s `.part`/`.part_state`/`.motion` reach every section and row in it; a row's own come after. Sizes:
`theme.lists` ([theme_lists.rs](../crates/widgets/src/theme_lists.rs)).

## Tests

[list/tests.rs](../crates/widgets/src/list/tests.rs) (tree, activation by every input, swipes, the context menu, the
styling contract), [swipe.rs](../crates/widgets/src/swipe.rs) (release rule rows), [virtual_list.rs](../crates/widgets/src/virtual_list.rs)
(items ↔ sections, keys, selection, windowing, sticky header, Shift+F10, type to find, ranges, Alt+arrows),
[reorder.rs](../crates/widgets/src/reorder.rs) and [list/reorder_tests.rs](../crates/widgets/src/list/reorder_tests.rs)
(landing rows, drags by mouse and finger, keys, custom actions, the landing motion). Demo: the Lists screen
([examples-widgets.md](examples-widgets.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
