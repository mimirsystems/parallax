# Widget navigation chrome

[`app_bar.rs`](../crates/widgets/src/app_bar.rs) and [`tab_bar.rs`](../crates/widgets/src/tab_bar.rs): the bars around
an app's pages, on [parallax-motion's navigator](motion-navigator.md). Tabs and the segmented control:
[widgets-tabs.md](widgets-tabs.md). Overview: [widgets.md](widgets.md); styling: [widgets-styling.md](widgets-styling.md).

```rust
AppBar::new("feed").title("Feed").large_title(true)      // collapses into the toolbar as the list scrolls
    .scroll(&list_handle)                                // any GPUI ScrollHandle; .scroll_offset(px) for others
    .navigator(&navigator)                               // back button while it can pop
    .action(Button::new("search").child("Search"))
let stacks = cx.new(|cx| TabStacks::new([feed_route, inbox_route], cx));   // one Navigator per tab
TabBar::new("tabs").selected(stacks.read(cx).selected())
    .item(TabBarItem::new("Inbox").icon(icon).badge("2").badge_label("2 unread"))
    .on_select(move |ix, window, cx| stacks.update(cx, |s, cx| s.select(ix, window, cx)))
```

## App bar

Leading item (the app's, else a back button while its navigator `can_pop`, calling `maybe_pop` so pop guards hold,
as the system back does), title (text or `title_content` slot), actions. The title is the one `Role::Heading` node
(`<id>-title`, `heading_level`, 1 by default): the large title while it shows, else the toolbar's, which fades in as
the large title folds away; `flexible_title` swaps that cross-fade for one title that scales into the toolbar
([motion-layout-siblings.md](motion-layout-siblings.md)). [`scroll_link.rs`](../crates/widgets/src/scroll_link.rs) links it to a scroll:

| `ScrollBehavior` | The bar as the content scrolls forward |
|---|---|
| `Pinned` (default) | stays; only `ScrolledUnder` follows the scroll |
| `ExitUntilCollapsed` (set by `large_title(true)`) | the large title folds into the toolbar; expands again only at the top |
| `EnterAlways` | slides away, the large title first; any scroll back brings it back |

It pads itself by the window's top and side safe area (`safe_area(false)` inside a frame) and tints while content
scrolls under it (`colors.secondary`, a `colors.border` line). A view showing it outside the navigator observes it.

## Tab bar and tab stacks

Items: label (the name), `icon`, `badge` slots (`badge_label` is read after the name; the badge sits on the icon's
top end corner, as Flutter's `Badge` on a `NavigationBar` icon, whatever the indicator's size), `disabled`. A tab list for
screen readers and the keyboard (APG Tabs: one Tab stop, arrows, Home/End, automatic or manual activation). A click,
tap, Enter or Space calls `on_select`, on the selected item too: `TabStacks::select` pops that stack to its root
(iOS, React Navigation). `rail(true)`: Material's navigation rail at the start edge (Up/Down). `hide_on_scroll` slides
the bottom bar away (`EnterAlways`). Pads itself by the bottom (rail: start) safe area. `theme.size.nav.tab_bar_shape`
picks the bottom bar's shape: `Docked` (edge to edge) or `Floating { margin, item_width, inset }`, a capsule as wide as
its items, `margin` from the screen's bottom and side edges (iOS 26's bar; more items than fit narrow toward the touch
minimum); there the bar's material and `Root` row style the
capsule. `TabStacks` draws only the shown stack: hidden tabs keep their navigators and page views but cost nothing per
frame; element state a page does not own (an untracked `ScrollView`'s offset) starts over when its tab shows again,
so a page keeps what must survive (a `ScrollHandle`) in its view. Only the shown navigator hears back. Each tab is a focus scope ([motion-navigator.md](motion-navigator.md#how-it-works)): switching tabs from
inside the shown one moves focus to the new tab's last focused element or first control; focus on the tab bar stays.

| Widget | Parts | States | Motion |
|---|---|---|---|
| `AppBar` | `Root`, `Bar`, `Leading`, `BackButton`, `Title`, `Actions`, `LargeTitle` | `ScrolledUnder` | `tint`, `title` (`theme.motion.bar`) |
| `BottomAppBar` ([bottom_app_bar.rs](../crates/widgets/src/bottom_app_bar.rs)): icon actions from the start, `fab` at the end, a toolbar node, the bottom safe area below the bar (as Compose: `Root` is the bar, so a `Root h(80)` row gives 80 plus the inset; its background fills the inset too; the element's own style rows land on the outer box) | `Root`, `Actions`, `Fab` | — | — |
| `TabBar` | `Root`, `Item`, `Icon`, `Label`, `Badge`, `Indicator`, `Header` | `Selected`, `Pressed`, `FocusVisible`, `Disabled` | `indicator` (`theme.motion.indicator`): one pill slides between items on two edges, the leading one on `indicator`, the trailing one 15% slower unless `trailing` sets it (parallax-motion's [`span`](../crates/motion/src/span.rs)), measured from each item's icon box (beside: the item), first show and reduced motion without animation (the owner's choice over Material's grow, 2026-12-10); `Indicator` rows take the selected item's states; `rail`: a wide rail's width |

Sizes: `size.nav` (`NavMetrics`: 56 px toolbar, 52 px large title, 80 px bar and rail, 64 × 32 pill, 16 px badge);
`center_title` picks iOS's centred title. The collapse and hiding follow the scroll, not a transition.

## Parity

| Feature | Flutter | iOS / Material | React Navigation | Parallax |
|---|---|---|---|---|
| Large title collapsing on scroll | `CupertinoSliverNavigationBar` | `prefersLargeTitles`, `LargeTopAppBar` | `headerLargeTitle` | present |
| Pinned / floating / exit-until-collapsed | `SliverAppBar` | `TopAppBarScrollBehavior` | — | present |
| Snap open or shut when a scroll ends mid-way | `snap` | UIKit snaps | — | deferred: needs a scroll-end event |
| Back button from the navigator | `automaticallyImplyLeading` | `UINavigationItem` | `headerBackVisible` | present (title of previous page: `back_label`) |
| Stretch on overscroll | `stretch` | large title grows | — | deferred |
| Bottom bar with badges, re-tap pops to root | `CupertinoTabScaffold` | `UITabBarController` | bottom tabs | present |
| Re-tap at the root scrolls to top | — | iOS | `useScrollToTop` | deferred: needs the page's scroll handle |
| Navigation rail | `NavigationRail` | Material rail | drawer | present (`rail(true)`); wide rail: `TabBarLayout::WideRail` ([widgets-wide-rail.md](widgets-wide-rail.md)) |
| Bottom app bar (actions, FAB at the end) | `BottomAppBar` | `BottomAppBar` | — | present (no notch) |
| Hide on scroll | `hideOnScroll` (M3) | `hidesBarsOnSwipe` | — | present |

## Tests

`cargo test -p parallax-widgets app_bar tab_bar scroll_link`: the collapse table, large title and heading through
the window, `EnterAlways`, the back button and pop, safe areas, the rail, hiding, re-selection popping, kept stacks,
root, part, state and motion rows. Demo and checks: the Navigation screen ([examples-widgets.md](examples-widgets.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
