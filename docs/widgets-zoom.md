# Widgets: ZoomView (pinch to zoom)

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

[`zoom_view.rs`](../crates/widgets/src/zoom_view.rs) zooms and pans one child: Flutter's `InteractiveViewer`
(`interactive_viewer.dart` @ 3.50.1, ledger [PORTED.md](../third_party/flutter/PORTED.md)) on the fork's pinch
recognizer ([pinch.md](pinch.md)) and paint transform (patch 0098, [motion-layout-hooks.md](motion-layout-hooks.md)).

```rust
ZoomView::new("photo", img(photo).size_full().object_fit(ObjectFit::Cover))
    .max_scale(4.)
    .on_change(cx.listener(|this, scale: &f32, _, cx| { this.scale = *scale; cx.notify() }))
```

| Input | Does |
|---|---|
| Two fingers, a trackpad pinch | zoom about the focal point, pan with it; past a limit the rubber band, a spring back on release |
| Double tap or double click | zoom to `double_tap_scale` (2) about the tap; zoomed in, back to rest |
| Ctrl or Cmd + wheel | zoom about the pointer, `exp(Δy / 200)` per event (Flutter's wheel formula); a browser's trackpad pinch arrives this way |
| One finger, the mouse, a plain wheel | pan, only while zoomed in; a release coasts (Flutter's friction) |

## Numbers (`ZoomTuning`, all fields public)

| Field | Default | Why |
|---|---|---|
| `min_scale`, `max_scale` | 0.8, 2.5 | Flutter's; the child never shrinks inside its boundary, so with no margin it rests at 1 or more |
| `double_tap_scale` | `Some(2.)` | iOS Photos' double tap doubles the view (Flutter has none); `None` turns it off |
| `boundary_margin` | zero | Flutter's: how far past the child it may pan |
| `friction` | 0.0000135 | Flutter's `_kDrag`, coasting by `FrictionSimulation` to `finalX` on `Curves.decelerate` |
| `wheel_scale_factor` | 200 | Flutter's `kDefaultMouseScrollToScaleFactor` |
| `min_fling_velocity`, `min_scale_fling_velocity` | 50 px/s, 0.1 /s | Flutter's `kMinFlingVelocity` and `_onScaleEnd`'s 0.1 |
| `band` | 88 px | the containers' `Base::band` (2T): a pinch or drag stretches at most this far past a limit |
| `settle` | ζ 1, 300 ms | the containers' settle: the spring back and the double tap's zoom |

Precedence: `.min_scale(..)`, `.max_scale(..)`, `.double_tap_zoom(..)`, `.boundary_margin(..)` or `.tuning(..)` on the
instance, else `ZoomTuning::default()` (`derive(Base::DEFAULT)`). `.constrained(false)` keeps the child's own size
(a map larger than the view). `on_change` gets the scale during a pinch or wheel zoom, and the scale a release or
double tap heads to; it is not a controlled value (the view keeps its own, under its id).

## State

One `Gesture` enum per view, kept with `window.use_keyed_state`: `Idle`, `Offered` (a finger down on a zoomed view
competes for its pan), `Pressed` (a mouse down on a zoomed view, before the 2 px slop), `Pinching`, `Panning`,
`Flinging`, `Settling`. A parallax-motion `Motion` over (scale, offset) runs the fling (timed, decelerate) and the
settle (spring); every gesture stops it. The geometry (limits, offset range, rubber band) is pure functions on the
measured viewport and child.

## Living inside a scroll view or carousel

- At rest (scale ≤ 1) it never competes for a touch drag and lets the wheel through, so the scroll view or carousel
  around it keeps every drag ([touch-drag.md](touch-drag.md)).
- Zoomed in, it competes for the finger with every `TouchDragKind` (`ZOOMED_DRAG_KINDS`): the arena keeps the
  innermost competitor per kind ([touch-drag-axis.md](touch-drag-axis.md)), so the view wins a vertical move inside
  a vertical scroll view (the Scaffold's body) and a sideways one inside a carousel, and pans every way. A finger pan
  stopped by the view's edge does not go on to the container; the plain wheel's does (scroll chaining).
- A touch pinch needs two fingers on the view; the arena rules are [pinch.md](pinch.md)'s.

## Limits

- No rotation: patch 0098's paint transform is uniform scale plus translation (Flutter ships rotation off too).
- Hit testing stays where layout put the child (0098's rule), so controls inside a zoomed view take taps at their
  unzoomed place. Text and SVGs keep their unzoomed raster and soften past 1; raster images sample their full size.
- No keyboard zoom yet.

Demos: the guide's `zoom` and `zoom_in_scroll` ([widgets-lists](../guide/widgets-lists.md)).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
