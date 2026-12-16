# Widget tabs and segmented control

[`tabs.rs`](../crates/widgets/src/tabs.rs): a tab list and the selected tab's panel, ported from gpui-base's
`tabs.rs` ([ledger](../third_party/gpui-kit/PORTED.md)) with the
[WAI-ARIA tabs pattern](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/). [`segmented.rs`](../crates/widgets/src/segmented.rs):
one choice of a few with a sliding thumb, radio group semantics
([APG radio group](https://www.w3.org/WAI/ARIA/apg/patterns/radio/)). Both rove focus through
[`roving.rs`](../crates/widgets/src/roving.rs) (one Tab stop, a key table) and slide their indicator through
[`indicator.rs`](../crates/widgets/src/indicator.rs). App bar and tab bar: [widgets-navigation.md](widgets-navigation.md).

```rust
Tabs::new("t").selected(ix).activation(Activation::Manual)       // Automatic by default
    .tab(TabItem::new("Specs").content(icon_and_label).panel(specs))
    .on_change(|ix, window, cx| …)
SegmentedControl::new("view").selected(ix).segments(["Day", "Week"].map(SegmentItem::new)).on_change(…)
```

Selection is the app's; ids are `<id>-tab-<i>`, `<id>-panel-<i>`, `<id>-list`, `<id>-segment-<i>`.

Segmented control or [button group](widgets-button-group.md)? Both take `SegmentItem`s. Pick `SegmentedControl` for
exactly one choice of a few shown as one track with a sliding thumb you can drag (iOS's segmented control); pick
`ButtonGroup` for separate or joined buttons that are actions, one choice or many toggles (Material's button groups).

## Input

| Input | Tabs | Segmented control |
|---|---|---|
| Tab | enters on the selected tab, the next Tab leaves | the same, on the selected segment |
| Arrows | Left/Right (Up/Down: `axis(Vertical)`) move, wrap, skip disabled; RTL mirrored; Home/End | every arrow moves and selects; RTL mirrored |
| Activation | `Automatic`: moving selects; `Manual`: Enter or Space | moving selects |
| Click, tap | selects | selects |
| Drag | the row scrolls when the tabs overflow; the selected tab scrolls into view | the thumb follows a mouse press or finger across segments; lifting on another segment selects it (iOS) |
| Screen reader | `TabList` › `Tab` (selected, position, controls its panel), `TabPanel` named by its tab | `RadioGroup` › `RadioButton` (toggled, selected, position); the selected one offers no Click |

Right to left, both lay their items out from the right. Only the selected panel is drawn.

## Look and motion

Tabs: muted text, the selected one in `colors.foreground`, a `nav.tab_indicator_thickness` bar in `colors.primary`
under it (beside it in a column), a `colors.border` line under the row. Segmented: a `colors.muted` track,
`nav.segmented_height` tall, the thumb `colors.background` with `shadow.sm`, segments sharing the width. Hit areas are
at least the touch target. Reduced motion: the indicator and thumb land at once.

| Widget | Parts | States | Motion |
|---|---|---|---|
| `Tabs` | `List`, `Tab`, `Indicator`, `Panel` | `Selected`, `Pressed`, `FocusVisible`, `Disabled` | `indicator` (`theme.motion.indicator`) |
| `SegmentedControl` | `Track`, `Segment`, `Thumb`, `Label`, `Icon` (`SegmentItem::icon`) | `Selected`, `Pressed` (under a drag), `FocusVisible`, `Disabled` | `thumb` (`theme.motion.indicator`) |

## Parity

| Feature | gpui-kit | Flutter | React Aria / Radix | Parallax |
|---|---|---|---|---|
| Roving focus, arrows, Home/End, RTL | `Tabs` | `TabBar` | `useTabList` | present |
| Automatic or manual activation | manual only | automatic | `keyboardActivation` | present |
| Panels with `aria-controls` | — | `TabBarView` | `TabPanel` | present (swipe between panels deferred) |
| Animated indicator, scrollable row | — | `TabBar` indicator, `isScrollable` | — | present |
| Vertical tabs | `axis` | — | `orientation` | present |
| Segmented: radio semantics, sliding thumb | `ToggleGroup` | `CupertinoSlidingSegmentedControl` | `ToggleGroup` single | present |
| Segmented: drag the thumb | — | yes | — | present |
| Segmented: multi-select | `ToggleGroup` multiple | `SegmentedButton` | `ToggleGroup` multiple | deferred: a toggle group, not a radio group |
| Segmented: momentary (no selection) | — | — | — | deferred |

## Tests

`cargo test -p parallax-widgets tabs segmented roving`: gpui-base's tab rows (keyboard, pointer, disabled, tree),
activation modes, panels, the indicator, the scrolling row, the drag table and drags by mouse and finger, RTL, and
root, part, state and motion rows.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
