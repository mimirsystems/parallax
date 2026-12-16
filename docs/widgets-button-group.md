# Button group

[button_group.rs](../crates/widgets/src/button_group.rs): Material 3 Expressive's button groups, behaviour only. Every
look styles them through the theme ([widgets-styling.md](widgets-styling.md)). Ported from Compose material3 1.5's
`ButtonGroup.kt` ([ledger](../third_party/androidx/PORTED.md)); the keyboard and tree follow React Aria's
`ToggleButtonGroup`.

```rust
ButtonGroup::new("range").accessibility_label("Range")
    .selection(ButtonGroupSelection::Single(Some(0)))
    .items(["Day", "Week", "Month"].map(SegmentItem::new))
    .on_select(|ix, _, cx| choose(ix, cx))
```

Button group or [segmented control](widgets-tabs.md)? Both take `SegmentItem`s (a label, an optional icon or own
content, disabled). Pick `ButtonGroup` for separate or joined buttons that are actions, one choice or many toggles
(Material's button groups); pick `SegmentedControl` for exactly one choice of a few shown as one track with a sliding
thumb you can drag (iOS's segmented control).

Each item is a [`Button`](widgets-button.md). Two kinds, one table (`ButtonGroupKind::layout`):

| Kind | Gap | Press |
|---|---|---|
| `Standard` | 12 (`StandardButtonGroupSmallTokens.BetweenSpace`) | the pressed item grows by 15 % of its width (`ExpandedRatio`), its neighbours give it up, each at most its content padding; a middle item takes half from each side |
| `Connected` | 2 (`ConnectedButtonGroupSmallTokens.BetweenSpace`) | none; corners by position |

A connected item's corners come from its position (`edges`: `Only`, `Leading`, `Middle`, `Trailing` → which
edges are joined): outer edges fully round, joined edges 8 at rest and 4 while pressed, the selected item fully round
(`ButtonGroupDefaults.connected*ButtonShapes`). Start and end mirror right to left.

The press is one value, `Press` (`Idle`, `Held`, `Releasing`, `Settling`), stepped by one table
(`Press::step`): a release before the growth reaches 0.75 keeps growing so a quick tap still shows, then settles back
(`EnlargeOnPressNode`). Only `Releasing` and `Settling` ask for frames (`Press::needs_frames`); a held item the app
disables or removes gets no mouse up, so the group releases it itself. The widths at rest are measured each frame the group is idle (`measure.rs`) and the growth
applies to them. Motion: `ButtonGroupMotion::press` (`theme.motion.fast_spatial`).

Selection is the app's, one value: `ButtonGroupSelection::None` (actions), `Single(Option<usize>)` or
`Multiple(Vec<usize>)`. `on_select(ix)` asks: run the action, choose it, or flip it; a single choice's chosen item
does not ask.

Keyboard and screen readers (React Aria): one Tab stop (the focused, else chosen, else first enabled item), Left and
Right (mirrored right to left), Home and End move focus, never the selection; Enter and Space activate. The group is a
`Toolbar` (actions, multiple) or a `RadioGroup` (single) named by `accessibility_label`; items are buttons, toggle
buttons (`aria-pressed`) or radio buttons. Item node ids: `<id>-<index>`.

| Parts | States it sets | Motion |
|---|---|---|
| `Root` (the row), `Item` (forwarded to each button's `Surface`) | the buttons' (`Hovered`, `Pressed`, `Selected`, `Disabled`); `Item` ignores `FocusVisible`: the ring is the button root's, styled in `theme.styles.button` | `press` |

## Parity

| Feature | Compose (port source) | Flutter | React Aria | gpui-kit | Parallax |
|---|---|---|---|---|---|
| Buttons apart, pressed one grows | `ButtonGroup` | — | — | — | present |
| Joined buttons, position corners | `connected*ButtonShapes` | `SegmentedButton` | — | button group | present |
| Single or multiple toggles | `ToggleButton` in a group | `SegmentedButton` | `ToggleButtonGroup` | — | present |
| Toolbar / radio group keyboard | — | — | `ToggleButtonGroup`, `Toolbar` | — | present (arrows wrap, as roving.rs) |
| Overflow into a menu | `overflowIndicator` | — | — | — | not ported |
| Vertical group, weights | `VerticalButtonGroupSample`, `weight` | — | `orientation` | — | not ported |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
