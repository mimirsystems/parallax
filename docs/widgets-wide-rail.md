# Wide navigation rail

Material 3 Expressive's `WideNavigationRail` is the [`TabBar`](widgets-navigation.md)'s third layout, not a second
rail: [tab_bar.rs](../crates/widgets/src/tab_bar.rs) `TabBarLayout::WideRail(Expansion)`. Numbers and behaviour from
Compose material3 1.5's `WideNavigationRail.kt` and its tokens ([ledger](../third_party/androidx/PORTED.md)).

```rust
TabBar::new("nav").accessibility_label("Mail")
    .layout(TabBarLayout::WideRail(Expansion::Expanded))
    .header(menu_button)
    .selected(0)
    .items(["Inbox", "Outbox", "Favorites"].map(TabBarItem::new))
```

| `TabBarLayout` | Shape |
|---|---|
| `Bottom` (default; `rail(false)`) | a bar along the bottom edge |
| `Rail` (`rail(true)`) | an 80 wide column, icon over label (`NavigationRail`) |
| `WideRail(Collapsed)` | a 96 wide column, icon over label (`theme.size.nav.wide_rail_width`) |
| `WideRail(Expanded)` | 220 wide (`wide_rail_expanded_width`), items 56 tall, 16 padding, the label (control text) 8 beside the icon, the column padded 20 |

A change of expansion animates the width (`TabBarMotion::rail`, `theme.motion.indicator`); each item switches its
layout at once, as Compose's item follows `railExpanded`, and the rail clips it while it narrows. The selected item's
pill sits behind its icon (collapsed) or behind its icon and label (expanded); changing the selection slides it (see widgets-navigation.md).
`header` puts content above a rail's items, 40 above the first (`HeaderSpaceMinimum`); a bottom bar ignores it.

Keyboard, tree and selection are the tab bar's: a vertical tab list, Up and Down. Parts add `Header`.

## Parity

| Feature | Compose (port source) | Flutter | React Aria | gpui-kit | Parallax |
|---|---|---|---|---|---|
| Collapsed and expanded rail | `WideNavigationRail` | `NavigationRail(extended:)` | — | sidebar | present |
| Width animating between them | `animateDpAsState` | `extendedAnimation` | — | — | present |
| Header slot | `header` | `leading` | — | sidebar header | present |
| Expanded width growing to the widest item (to 360) | measure policy | `minExtendedWidth` | — | — | not ported: fixed 220 |
| Modal expanded rail over content | `ModalWideNavigationRail` | — | — | — | not ported |
| Arrangement (centre, bottom) | `arrangement` | `groupAlignment` | — | — | not ported: top |

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
