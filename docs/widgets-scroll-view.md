# Scroll view and pull to refresh

[`ScrollView`](../crates/widgets/src/scroll_view.rs) is GPUI's vertical scroll container with the fork's Flutter
physics and overscroll (patches 0012 and 0017: iOS bounces, Android stretches, per the
[behaviour table](behaviour.md)), made a keyboard Tab stop, with an optional pull to refresh. The same refresh runs
on a [`VirtualList`](widgets-lists.md).

```rust
ScrollView::new("feed").accessibility_label("Feed")
    .on_refresh(|_, cx| cx.spawn(async move |cx| load(cx).await))   // a Task that ends with the work
    .children(posts)
```

- **Keys** (WCAG 2.1.1, a scrollable region scrolls by keyboard): arrows three lines, Page Up/Down 80% of the
  viewport (Flutter's `ScrollAction`), Home/End; F5 and Ctrl+R / Cmd+R refresh.
- **Pull** (touch or trackpad; a wheel or a fling's momentum never pulls, as Flutter needs `dragDetails`): one
  [`RefreshState`](../crates/widgets/src/refresh.rs) `Idle → Dragging(pull) → Armed → Refreshing → Done → Idle`,
  one transition function. The style comes from `theme.lists.refresh`, filled per target by `RefreshStyle::of`
  ([theme_lists.rs](../crates/widgets/src/theme_lists.rs), Flutter's `RefreshIndicator.adaptive`):

| Style | Targets | Fires | Indicator |
|---|---|---|---|
| `Material` (`RefreshIndicator`) | Android, Windows, Linux | on release past a quarter of the viewport (armed from two thirds of that) | slides over the content, rests 40 px down |
| `Cupertino` (`CupertinoSliverRefreshControl`) | iOS, macOS | as the pull reaches 100 px, with a medium haptic | in the gap the pull opens; the content moves down 60 px while refreshing |

- **Screen readers**: the viewport is a labelled scroll view (GPUI's scroll actions); the indicator is a "Refresh"
  button (`refresh_label` for other languages) that refreshes on Click and is busy while refreshing.
- **Reduce motion**: the indicator lands where it goes and the spinner stands still (parallax-motion's table).
- **Slots**: `.indicator(|state, progress, window, cx| …)` replaces the default arc spinner.
- **Status-bar tap (iOS)**: tapping the status bar scrolls back to the top along `ScrollViewMotion::to_top`
  (`theme.motion.scroll_to_top`: Flutter's `Scaffold.handleStatusBarTap`, 1000 ms `easeOutCirc`); a new pan or a
  wheel notch stops it. Fork patch 0171 sends `StatusBarTapEvent` from Flutter's hidden `scrollsToTop` scroll view.
  On by default, as React Native's `scrollsToTop`; `.scrolls_to_top(false)` opts out. The frontmost scroll view that
  has it on takes the tap (of nested ones, the outer); `ElasticScroll` goes to its start as Home does. Other
  targets never send it.

| Parts (`ScrollViewPart`) | States | Motion (`ScrollViewMotion`) |
|---|---|---|
| `Root` (also GPUI `Styled`), `Content`, `Indicator`, `Spinner` (its `text_color` is the arc's) | `FocusVisible` (root), `Busy` (refreshing) | `snap` (`theme.motion.refresh_snap`), `dismiss` (`theme.motion.refresh_dismiss`), `to_top` (`theme.motion.scroll_to_top`) |

## Parity

| Feature | gpui-kit | Flutter | React Native | Parallax |
|---|---|---|---|---|
| Physics, bounce, stretch | `scroll_bounce`, `overscroll` | `ScrollPhysics` | `ScrollView` | the fork's patches 0012/0017 (`uniform_list` and `list` stop hard: [known-gaps.md](known-gaps.md)) |
| Pull to refresh, per-platform look | — | `RefreshIndicator(.adaptive)` | `RefreshControl` | present |
| Refresh by keyboard and screen reader | — | `show()` | — | present (F5, Ctrl/Cmd+R, the Refresh button) |
| Keyboard scrolling | `Scrollable` | `Scrollable` shortcuts | — | present |
| Scrollbar | `scrollbar.rs` (3.4k lines) | `Scrollbar` | `showsVerticalScrollIndicator` | present: `.scrollbar(Scrollbars::…)`, [widgets-scrollbar.md](widgets-scrollbar.md) |
| Scroll to top on a status-bar tap (iOS) | — | `PrimaryScrollController` | `scrollsToTop` | present: `.scrolls_to_top(bool)`, patch 0171 |
| Pull on a horizontal or reversed list | — | (bottom indicator) | — | deferred (Flutter drops horizontal too) |

Tests: [refresh.rs](../crates/widgets/src/refresh.rs) (one row per state × input, Flutter's rules) and
[scroll_view/tests.rs](../crates/widgets/src/scroll_view/tests.rs) (pulls by source and style, keys, the Refresh
button, reduce motion, the styling contract).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
