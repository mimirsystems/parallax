# Floating toolbar

[floating_toolbar.rs](../crates/widgets/src/floating_toolbar.rs): Material 3 Expressive's floating toolbar, behaviour
only; every look styles it through the theme ([widgets-styling.md](widgets-styling.md)). Ported from Compose material3
1.5's `FloatingToolbar.kt` ([ledger](../third_party/androidx/PORTED.md)), the variant with a FAB beside it.

```rust
FloatingToolbar::new("edit").accessibility_label("Edit")
    .expansion(if scrolling { Expansion::Collapsed } else { Expansion::Expanded })
    .buttons([Button::new("bold").accessibility_label("Bold").icon(bold_icon)])
    .fab(Button::new("add").variant(ButtonVariant::Fab).accessibility_label("Add").icon(plus))
```

A pill (the theme's bar material, fully round, 64 across, 8 padding, buttons 4 apart) holding the app's
[`Button`](widgets-button.md)s, laid out along `axis` (`HorizontalFloatingToolbar` / `VerticalFloatingToolbar`), and
the FAB after it, 8 apart. `Expansion` is one value: `Expanded` or `Collapsed`. With a FAB, collapsing runs one
progress (`FloatingToolbarMotion::expand`, `theme.motion.fast_spatial`): the pill shrinks to nothing (its buttons'
extent at full size is measured, `measure.rs`) while the FAB's box grows from 56 to 80 (`FabSizeRange`); a collapsed
pill is out of the tab order and hidden from screen readers. Without a FAB the toolbar has nothing to collapse into and
stays.

Keyboard and screen readers (WAI-ARIA APG Toolbar, through roving.rs): the pill is a `Toolbar` named by
`accessibility_label`, oriented by its axis, one Tab stop; Left and Right (row, mirrored right to left) or Up and Down
(column), Home and End move between the buttons. The toolbar's node id is the widget's id.

| Parts | States it sets | Motion |
|---|---|---|
| `Root` (the row or column), `Content` (the pill), `Fab` (the FAB's box) | none | `expand` |

## Parity

| Feature | Compose (port source) | Flutter | React Aria | gpui-kit | Parallax |
|---|---|---|---|---|---|
| Floating pill of actions | `HorizontalFloatingToolbar`, `VerticalFloatingToolbar` | — | `Toolbar` (no look) | — | present |
| FAB beside it, collapsing into it | `floatingActionButton` overload | — | — | — | present |
| Leading and trailing content hiding | `leadingContent`, `trailingContent` | — | — | — | not ported |
| Collapse on scroll | `exitAlwaysScrollBehavior` | — | — | — | not ported: drive `expansion` from the scroll |
| Expanded while a screen reader runs | touch exploration check | — | — | — | not ported |
| Vibrant colours | `vibrantFloatingToolbarColors` | — | — | — | a look's `Content` row |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
