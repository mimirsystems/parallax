# Navigator: back

How a [navigator](motion-navigator.md) hears back: presses, system swipes, the Cupertino edge drag, keys and the mouse.
Code: [navigator/back.rs](../crates/motion/src/navigator/back.rs) and
[navigator/element.rs](../crates/motion/src/navigator/element.rs).

| Input | Where it comes from | What it does |
|---|---|---|
| Back press | Android back key and button ([android-keys.md](android-back-key.md), [android-predictive-back.md](android-predictive-back.md)), the browser's back button ([web-history.md](web-history.md)), `BackGestureSource::Key` | hit-tested at the navigator's centre (it has no position), innermost navigator first; claimed when `handles_back` (can pop, or the top route vetoes); commit → `maybe_pop`; unclaimed → the platform (Activity finishes, the page leaves) |
| System back swipe | iOS edge swipe (upstream `UIScreenEdgePanGestureRecognizer`), Android 14+ predictive back | claimed only when the top route may be swiped (`popGestureEnabled`; a `Predictive` route claims as a press); top route follows `1 - progress`; the platform's commit pops, cancel returns; it takes over a Cupertino drag on the same touches |
| Cupertino edge drag | the row's `edge_swipe` or `Navigator::set_edge_swipe(EdgeSwipe::Cupertino)`: a touch on the navigator within 20 px of its start edge (right edge with `set_text_direction(Rtl)`) that wins as a horizontal drag; innermost navigator first | `dragUpdate`/`dragEnd`: fling ≥ 1 width/s decides by direction, else past halfway pops; 350 ms release |
| Back key | `bind_back_keys(cx)` (the facade calls it) binds `BACK_KEYS` (GPUI's `back`: a keyboard's Back key) to `navigator::Back`. Escape is not one (Flutter binds it to dismissing); an app opts in with its own binding, as the motion demo does | `maybe_pop` (the navigator must be in the focus path); on the first route the action propagates |
| Mouse back button | `MouseButton::Navigate(Back)` (desktop, web) | `maybe_pop` |

While it paints, the navigator tells the platform whether it handles back (`Window::set_framework_handles_back`, patch
0100, Flutter's `setFrameworkHandlesBack`). The window ORs the answers of a draw's navigators (nested ones, side by
side; an offstage page's is not painted) and passes changes on: Android registers its back callback only then, the web
installs its history trap.

`BackGestureStyle::Follow` ends as Cupertino's controller (animate from where the page is, 350 ms); `Predictive` as
Flutter's `PredictiveBackRoute` (commit reverses from 1 with the route's duration). Both release with
`Curves::FAST_EASE_IN_TO_SLOW_EASE_OUT`. The velocity comes from patch 0011's tracker, public since
[patch 0099](../patches/0099-public-velocity-tracker.patch).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
