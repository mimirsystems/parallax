# Navigator: the page stack

`parallax::motion::navigator` is a small page stack ported from Flutter 3.50.1's `Navigator` core: the imperative API
and the route lifecycle, not the Router layer. Code: [navigator.rs](../crates/motion/src/navigator.rs) and
[navigator/](../crates/motion/src/navigator/). Ledger rows: [PORTED.md](../third_party/flutter/PORTED.md).

## Using it

```rust
let nav = cx.new(|cx| Navigator::new([Route::new(|_, _, _| home().into_any_element()).name("/")], cx));
let picked: Popped<Color> = nav.update(cx, |nav, cx| nav.push(picker(), window, cx)); // a future
nav.update(cx, |nav, cx| nav.pop_with(Color::Red, window, cx))?;                      // from the picker
```

- **Operations** (`Navigator`): `push`, `pop`, `pop_with(result)`, `maybe_pop` (consults pop guards), `can_pop`,
  `push_replacement`, `push_and_remove_until`, `replace`, `pop_until`, `remove_route`, `remove_route_below`. A result
  of another type than the route was pushed with is refused (`Error::ResultType`, the crate's one error enum).
- **A route** (`Route`): a page builder, its transition (the navigator's `PageTransitions`, the platform's row:
  [motion-page-transitions.md](motion-page-transitions.md); or `page_transition`, or the app's own `transitions`,
  300 ms) with that transition's durations unless `transition_duration` sets them, `opaque`, `maintain_state`,
  `can_pop` + `on_pop_invoked` (`PopScope`; change with `Navigator::set_can_pop`), `back_gesture` style (the
  navigator's unless set).
- **What a page sees** (`RouteContext`): `animation` and `secondary_animation` (`RouteAnimation`: value 0–1, status,
  latched direction), the route above's `secondary_transition`, `opaque`, `user_gesture_in_progress` (transitions go
  linear), `back_gesture` (`PopGesture`: a system swipe tracking or committed), `text_direction`, the navigator.
- **Heroes**: every navigator flies [heroes](motion-hero.md) between its routes; `set_hero_controller` picks the
  flight path.
- **Observers**: the entity emits `NavigatorEvent` (`didPush`, `didPop`, `didRemove`, `didReplace`, `didChangeTop`,
  `didStartUserGesture`, `didStopUserGesture`); `cx.subscribe` to it.

## How it works

- [history.rs](../crates/motion/src/navigator/history.rs): `_RouteEntry` and `_flushHistoryUpdates`, pure (no window).
  One `Lifecycle` enum (Flutter's `_RouteLifecycle` without `staging`/`disposing`) and one `Lifecycle::next(state,
  event)` table with every pair a row, rejected ones included. Operations queue observer events and `Delivery`s (pop
  callbacks, results) for the shell.
- [route.rs](../crates/motion/src/navigator/route.rs): the route's configuration and `RouteContext`.
- Each route runs on motion's `AnimationController` ([motion-values.md](motion-values.md#animationcontroller)): its
  reduce-motion rule (5% of the duration) is the navigator's too; the history passes the OS setting to every
  controller and ticks them at the frame time.
- [element.rs](../crates/motion/src/navigator/element.rs): the `Render`: Flutter's `Overlay` rule (routes onstage
  from the top down to the first opaque route whose push finished; below it `maintain_state` routes are built with
  `display: none`, so their element state survives but GPUI neither lays them out nor prepaints nor paints them, and
  nothing on a covered page, a video tile say, believes it shows (Flutter's `_Theatre`); a pop or a back gesture on
  the top route shows the one below again from its start), each route's modal barrier and input blocking while it moves, the frame ticker (frames only while a
  controller runs), and the input listeners (on the navigator's own hitbox above the pages, registered before the
  pages so a nested navigator hears input first; one that takes it stops it). A route takes no input while it moves
  either way (a push paints it away from its hitboxes) or a user gesture runs. Cupertino's edge drag is one
  `EdgeDrag::next(state, step)` table.
- Accessibility and focus (Flutter's `ModalBarrier` `BlockSemantics`, `Offstage` and the route `FocusScope`): only
  the top built route is in the accessibility tree, from the frame it is pushed until it has popped; every page
  under it is wrapped in a `hidden` group, which every adapter drops, but stays painted through the transition.
  Each route owns a [`FocusScope`](../crates/motion/src/navigator/focus.rs) tracked on its page: on `didChangeTop`
  the old top remembers its focused element and the new top focuses its own (a pop restores it), or else its first
  focusable right after the page is drawn (the page itself when it has none; Flutter web's route default focus), so
  a screen reader's focus lands on a node and web keys keep reaching GPUI through it. Focus moves only while it is in the navigator or nowhere
  (`may_move_focus`), so a navigator never takes it from a tab bar or sidebar; a cancelled back swipe leaves it
  alone; initial routes take none. `TabStacks` (parallax-widgets) gives each tab a `FocusScope` the same way.
- [back.rs](../crates/motion/src/navigator/back.rs): one `BackGesture` state machine (state × input → next, action).
  A start that meets a gesture whose end never came (its navigator stopped drawing) cancels it and starts afresh.

## Back

Back presses, system swipes, the Cupertino edge drag, keys and the mouse: [motion-navigator-back.md](motion-navigator-back.md).

## Not yet

- Train hopping of secondary animations, named routes, the pages API and restoration (see the ledger's dropped
  parts). GPUI has no layout direction: right to left is the app's `Navigator::set_text_direction`.

## Tests

[tests.rs](../crates/motion/src/navigator/tests.rs): the lifecycle and back-gesture tables, rows named after
navigator_test.dart, routes_test.dart (route call traces), pop_scope_test.dart and cupertino/route_test.dart, run on
the pure history; and GPUI test-platform runs of the shell (back key, results, mouse back, `Back`, the edge drag).
[tests/a11y_focus.rs](../crates/motion/src/navigator/tests/a11y_focus.rs): the tree and focus after push, pop,
replace and back swipes.
[tests/back_shell.rs](../crates/motion/src/navigator/tests/back_shell.rs): the edge drag's table, navigators drawn
together and hidden, a key press beside a sidebar, `Back` propagating from the first route.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
