# Navigation drawer

[navigation_drawer.rs](../crates/widgets/src/navigation_drawer.rs): Material 3's navigation drawer content (Compose's
`ModalDrawerSheet` and `NavigationDrawerItem`, Flutter's `NavigationDrawer` and `NavigationDrawerDestination`),
behaviour only: every look styles it through the theme ([widgets-styling.md](widgets-styling.md)). No code copied.
Overview: [widgets.md](widgets.md).

```rust
NavigationDrawer::new("mail").accessibility_label("Mail").selected(selected)
    .headline("Mail")
    .item(NavigationDrawerItem::new("Inbox").icon(inbox_icon).badge("24"))
    .item(NavigationDrawerItem::new("Outbox"))
    .divider()
    .on_select(|index, window, cx| …)   // index among the destinations; headlines and dividers do not count
```

The drawer is a column of destinations (icon, label, badge text at the end), section headlines and dividers. The
selected destination is tinted and filled with a pill (`ItemIndicator`). A click, tap, Enter or Space on a
destination calls `on_select` with its index, the selected one's too; a disabled destination is inert and skipped.

## A modal drawer

There is no drawer overlay of its own: a modal drawer is a [`Dialog`](widgets-dialog.md) presented as a start-edge
sheet, which brings the scrim, focus trap, Escape, back and the slide. A sheet's `Placement::Left` is the start edge:
the dialog mirrors it to the right in right-to-left layout, so the drawer opens from the start either way:

```rust
Modals::open(window, cx, |dialog, _, _| {
    dialog.sheet(Placement::Left).size(px(360.)).accessibility_id("drawer")
        .child(NavigationDrawer::new("mail").selected(0).items(items).on_select(|ix, window, cx| {
            go_to(ix);
            Modals::close(window, cx).ok();
        }))
})?;
```

A standing drawer (a wide window) is the same element placed beside the content.

## Keys and screen readers

One Tab stop (the focused, else the selected, else the first destination). Up and Down move focus (wrapping), Home
and End to the ends; moving does not select (WAI-ARIA APG tabs with manual activation). Screen readers hear a
navigation landmark (`Role::Navigation`, named by `accessibility_label`). A tab list holds only tabs, so each
headline opens a section: a group named by the headline holding its level 2 heading and the section's vertical tab
list; dividers sit between sections, and destinations before any headline form a list of their own. Each destination
is a tab (`<id>-<index>`) named by its label, selected or not, "n of m" over all destinations, its badge as the
description. The arrow keys move across every section's list as one. Each destination row is built by the same
function as a [`TabBar`](widgets-navigation.md) item, so the two share their semantics and states. Compose and Flutter give destinations tab semantics too.

| Parts (`NavigationDrawerPart`) | States it sets | Motion |
|---|---|---|
| `Root` (also GPUI `Styled`), `Headline`, `Item`, `ItemIndicator`, `ItemIcon`, `ItemLabel`, `ItemBadge`, `Divider` | `Selected`, `Disabled`; `Hovered`, `Pressed`, `FocusVisible` on `Item` while painting | none |

## Parity

| Feature | gpui-kit | Flutter | Compose / React Aria | Parallax |
|---|---|---|---|---|
| Destinations, one selected, select callback | — (sidebar menu) | `selectedIndex`, `onDestinationSelected` | `selected`, `onClick` | present |
| Headlines and dividers between sections | sidebar groups | plain children | `Text`, `HorizontalDivider` | present |
| Badge at the row's end | — | — | `badge` slot | present (text) |
| Disabled destination | — | `enabled` | `enabled` (via `Surface`) | present |
| Selected icon | — | `selectedIcon` | app's choice | app's choice (it knows the selection) |
| Indicator grows in on selection | — | `NavigationIndicator` fade | none | not done (no motion) |
| Modal drawer, scrim, swipe to close | — | `Scaffold.drawer` | `ModalNavigationDrawer` | `Dialog` sheet from the start edge; the [Scaffold](widgets-scaffold.md)'s drawer slot opens it by an edge swipe; no drag to close |
| Landmark and tab semantics | — | "Tab n of m" | `Role.Tab`; `nav` landmark | present |

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
