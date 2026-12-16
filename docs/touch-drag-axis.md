# Touch drags: competing per axis

How several elements under one touch compete for its drag ([patch 0170](../patches/0170-touch-drag-per-axis.patch)),
ported from Flutter's `arena.dart` and `monodrag.dart` @ 3.50.1 (ledger: [PORTED.md](../third_party/flutter/PORTED.md)).
How one element claims or competes: [touch-drag.md](touch-drag.md).

## The arena

Every element under the touch may compete, as every drag recognizer under a pointer joins Flutter's arena. The touch
keeps one competitor per kind, the innermost: listeners of the offer run frontmost first, so the first element to
compete with a kind holds it, and a later (outer) one of that kind is left out (`gestures/drag_arena.rs`). Each kind
counts the touch's travel its own way ([touch-drag.md](touch-drag.md), When the drag wins) and the first past its
slop wins (`arena.dart`: on a closed arena the first to accept wins). When one move takes several past their slop, the axis the
touch has travelled along most picks, by one table (`win_order`; Flutter gives the tie to the deeper recognizer):

| Travelled most along | Winner, first that accepts |
|---|---|
| x | `Horizontal`, else `Pan`, else `Vertical` |
| y | `Vertical`, else `Pan`, else `Horizontal` |

So in an elastic scroll view (`Vertical`) a slider or switch (`Horizontal`) wins sideways drags and the scroll view
vertical ones; in a carousel (`Horizontal`) a vertical slider wins vertical ones. A slider in a carousel, both
`Horizontal`, goes to the slider, the inner one. With no competitor accepting, GPUI's pan decides as before ([touch-drag.md](touch-drag.md)).

## Hearing the winner

Every listener of `TouchDragEvent` hears the winning drag's events, whose start names the kind,
`TouchDragStart::PastSlop(kind)`. A listener that competed with another kind lost and ignores them; one that competed
with the same kind but is outer never hears them, as the winner stops their propagation. parallax-widgets'
`on_touch_pointer` ([toggle_control.rs](../crates/widgets/src/toggle_control.rs)) does both for the elastic widgets.
A container listens from `touch_layer` ([kit.rs](../crates/widgets/src/containers/kit.rs)), its first child, so its
content (painted after it) competes first.

## Several fingers

Every listener hears every finger's drags, and the mouse events their taps make. So a widget keeps whose press or drag
it follows (`Holder` in [pointer.rs](../crates/widgets/src/pointer.rs): the mouse, or a `TouchId` from
`Window::current_touch_id`) in its hold's enum and acts on that one's events only. The first finger has the widget until
it lifts (`Window::is_touch_down`); a second one on it competes for nothing. Two widgets follow two fingers.

## Not ported

Flutter's tie rule: a move several drags accept at once goes to the deeper recognizer. The arena keeps one entry per
kind and no depth across kinds, so the axis table decides.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
