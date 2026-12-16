# NavigationShell: one route table, three presentations

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

[`NavigationShell`](../crates/widgets/src/navigation_shell.rs) is an app's top-level navigation. The app lists its
destinations once (id, label, icon, content); the window's size class shows them as a bottom tab bar, a rail or a
permanent sidebar, and the selected one's content fills the rest. Controlled, as the
[generic widgets](widgets-generic.md): the app passes the selected index, the closure gets the person's choice.

```rust
use parallax::widgets::{NavigationDestination, NavigationShell};
NavigationShell::new("app", self.place)
    .app_bar(AppBar::new("bar").title("Mail")) // optional
    .accessibility_label("Mailboxes")
    .destination(NavigationDestination::new("inbox", "Inbox", "mail", |_, _| inbox()))
    .destination(NavigationDestination::new("sent", "Sent", "send", |_, _| sent()))
    .on_change(cx.listener(|this, place: &usize, _, cx| {
        this.place = *place;
        cx.notify();
    }))
```

The icon is a name in the [parallax-icons](icons.md) set. Only the selected destination's content is built; its
`id` keys that content's element state. Picking the shown destination again does not call `on_change`.

## Size class → navigation

`ShellNavigation::for_class`, one arm per [`SizeClass`](widgets-adaptive.md) (Flutter `AdaptiveScaffold.build`'s
per-breakpoint slots, flutter_adaptive_scaffold @ 6e26197):

| Class (window width) | Navigation | Built from | Flutter's choice |
|---|---|---|---|
| Compact (< 600) | `ShellNavigation::TabBar` | [`TabBar`](widgets-navigation.md), the Scaffold's bottom slot | `standardBottomNavigationBar` |
| Medium (600–839) | `ShellNavigation::Rail` | `TabBar` with `TabBarLayout::Rail` (the navigation rail: icons over labels, `nav.rail_width` 80, M3 `NavigationRail.minWidth`) | `standardNavigationRail`, 72 wide |
| Expanded (≥ 840) | `ShellNavigation::Sidebar` | [`NavigationDrawer`](widgets-navigation-drawer.md) always open, one surface tier up | an extended rail, 192 wide |

Changed from Flutter (owner decision, 2026-12-08): the expanded class gets a permanent drawer, as wide as the
Scaffold's modal one (`theme.layout.scaffold.drawer_width`, Flutter `Drawer`'s 304; `.sidebar_width(…)` per
instance). The presentation swaps without a transition (Flutter slides it over 1 s); the rail's 80 is Material 3's,
not the package's 72. The size class is the window's (`SizeClass::of_window`), since the shell is the window's view.

## How it sits

The shell is a [`Scaffold`](widgets-scaffold.md) with a `.fixed()` body (owner decision, 2026-12-08): no scroll of its
own, clear of the safe area and the keyboard. The rail or sidebar sits at the start edge of that frame (the right in
right to left) with its own safe-area padding off, since the frame is already clear; the bottom bar pads itself.
Each destination's content fills the rest and decides its own scrolling: wrap it in a `ScrollView` (`size_full`) or
a list. Mount the shell as the window's view inside `Root`.

`parallax::app` always wraps its view in a scrolling Scaffold ([facade-app.md](facade-app.md)), so a shell goes in a
view opened with `parallax::run` and `Root` instead: a shell inside `app`'s body would nest one Scaffold in another.

## Ledger

Rows in [third_party/flutter/PORTED.md](../third_party/flutter/PORTED.md): `adaptive_scaffold.dart` (the choice per
breakpoint, what was dropped) and `navigation_rail.dart` (the rail width, checked against the existing token).

## Try it

`cargo run -p widgets -- --page shell`: four destinations, each an [`AutoGrid`](widgets-grid.md) of cards. Resize the
window across 600 and 840 px.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
