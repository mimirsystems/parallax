# Hero: shared-element transitions

`parallax::motion::hero` ports Flutter 3.50.1's `Hero` and `HeroController` (heroes.dart) and Material's arc paths
(arc.dart): when a [navigator](motion-navigator.md) pushes or pops and both routes have a hero with the same tag, the
hero's child flies from one place to the other above every page. Code: [hero.rs](../crates/motion/src/hero.rs) and
[hero/](../crates/motion/src/hero/). Ledger rows: [PORTED.md](../third_party/flutter/PORTED.md).

## Using it

```rust
// On the grid page and on the detail page, the same tag; the child fills the hero.
Hero::new(route, ("tile", i), move |_, _| div().size_full().bg(rgb(c)).into_any_element()).size(px(80.))
navigator.set_hero_controller(HeroController::new().create_rect_tween(MaterialRectArcTween::new), cx);
```

- `Hero` (`Styled`, sized like a `div`): `create_rect_tween`, `flight_shuttle_builder` (the destination's wins over
  the source's; default: the destination's child), `placeholder_builder`, `transition_on_user_gestures`, `curve`
  (default `FAST_OUT_SLOW_IN`), `reverse_curve` (default the curve flipped). Its child is a builder: GPUI elements are
  used once, and the flight builds it again each frame at the in-between size, so the child should fill the hero.
- Every navigator has a `HeroController` (straight `RectTween` path unless set); `MaterialRectArcTween`,
  `MaterialRectCenterArcTween` and `MaterialPointArcTween` are Material's arcs. Linear paths are `Tween<Bounds>`
  (motion's `Lerp`), not another rect tween.
- Two heroes with one tag in a route: no flight that navigation, and `Navigator::take_hero_error` returns
  `Error::DuplicateHeroTag`. Tags that match nothing on the other route don't fly.
- Reduce motion (`HeroController::reduce_motion`, a `ReduceMotion` resolved against `App::reduce_motion`, default
  `System`): no flight; heroes move with their pages.

## How it works

- **Finding heroes.** A hero registers itself with its route while the page builds (the route's `RouteContext`
  carries the registry) and records its layout bounds in the bounds history ([patch 0096](motion-layout-hooks.md))
  under its tag scoped to the navigator and route; each page records its own bounds too. Hero locations are
  relative to their page, so page transitions don't move the flight's ends (Flutter's `_boundingBoxFor`).
- **Starting.** The navigator feeds its observer events to the controller ([element.rs](../crates/motion/src/navigator/element.rs),
  `after_frame`): `didChangeTop` (not while a back gesture holds the route), `didStartUserGesture`,
  `didStopUserGesture`. A transition waits one frame, the new route built offstage (Flutter's
  `toRoute.offstage`), then pairs the heroes from what that frame built and measured. A route without heroes skips
  the offstage frame. A pop to a route that was covered (built, not laid out) waits for the frame that shows it.
- **Flying** ([flight.rs](../crates/motion/src/hero/flight.rs)): one `Flight` enum, `Flying` (a push or pop for the
  same tag retargets it: push→pop retraces the path backwards, pop→push restarts from where it is) → `Landing`
  (stopped while a user gesture still holds the route) → removed. `Flight::next` is the one transition
  function; hero hide/show comes back as `HeroEffect`s. Each frame the flight follows its destination if it moved,
  and fades out over the rest of the flight once it is gone (Flutter's `onTick`).
- **Painting** ([layer.rs](../crates/motion/src/hero/layer.rs)): each flight is a `deferred` element that lays its
  shuttle out as a root at the tweened rect, under the flight's opacity (patch 0097), placed in the navigator, whose
  bounds it reads from the bounds history (patch 0096's `recorded_bounds`: the navigator records them earlier in the
  same frame). The heroes stay laid out at opacity 0 (or show their placeholder).
- **Gestures**: with `transition_on_user_gestures` on both heroes, a back swipe (system or Cupertino edge drag)
  starts a pop flight that follows the route's animation; it lands when the gesture's release ends.

## Not ported

`HeroMode`, heroes in nested navigators, the default shuttle's `MediaQuery` padding tween, heroes inside a cached
view whose render is reused (they don't register that frame). Details: the ledger rows.

Gap: `IgnorePointer` on the shuttle. GPUI has no pointer-ignoring subtree, so the shuttle is covered by the
navigator's occluding layer (`div().absolute().inset_0().occlude()`, as moving routes are,
[motion-page-transitions.md](motion-page-transitions.md)): it can't be tapped, but input under it is blocked during a
flight rather than passed through, as Flutter's is (a back swipe starting under a shuttle too; one already
under way keeps going, since only its start is hit-tested).

## Tests

[hero/tests.rs](../crates/motion/src/hero/tests.rs): heroes_test.dart's rows on GPUI's test platform (flight rects
and curves, push/pop interruptions, a moving or vanishing destination, shuttle and placeholder builders, duplicate
tags, gestures, no frames after a flight, reduce motion); [arc.rs](../crates/motion/src/hero/arc.rs): arc_test.dart.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
