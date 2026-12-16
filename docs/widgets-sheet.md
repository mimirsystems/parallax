# Bottom sheets: detents, drag and keyboard

A [`Dialog`](widgets-dialog.md) with `.sheet(Placement::Bottom)`, in [dialog.rs](../crates/widgets/src/dialog.rs).
The drag and close rule are Flutter's `BottomSheet`; snapping and the scroll hand-off are Flutter's
`DraggableScrollableSheet` ([Flutter ledger](../third_party/flutter/PORTED.md)); detent, backdrop and keyboard
options follow UIKit's `UISheetPresentationController` and gorhom/react-native-bottom-sheet (API only).

```rust
dialog.sheet(Placement::Bottom)
    .detents([Detent::MEDIUM, Detent::LARGE])       // or Fraction(f), Height(px), FitContent
    .start_detent(0)                                // gorhom `index`
    .largest_undimmed_detent(0)                     // non-modal up to medium
    .keyboard_behavior(KeyboardBehavior::Extend)    // Interactive (default), Extend, FillParent
    .on_detent_change(|index, window, cx| …)        // gorhom `onChange`; also the start detent
    .drag_to_close(true).grabber(true).detached(false)
Modals::snap_to(window, cx, 1)?;                    // gorhom `snapToIndex`; `Modals::detent()` reads it
```

## Detents

Heights include the sheet's safe-area padding and stop at the visible window (below the top safe area). Without
`.detents` a sheet has one: its content, at most 9/16 of the visible height (Flutter's unsized sheet), or `.size`.
`FitContent` measures the header, body content and footer at the last paint (gorhom's dynamic sizing). Between
detents the sheet resizes with its footer pinned at the visible bottom; below the smallest it slides off its edge.

## Drag

| Released | Goes to (`sheet_settle`) |
|---|---|
| between detents, slower than 20 px/s | the nearest detent (`_getSnapSize` at rest) |
| between detents, faster | the next detent in the fling's direction |
| at or below the smallest, closable, flung down over 700 px/s or less than half shown | closed (`CloseReason::Drag`, through `on_cancel`; vetoed, it springs back) |
| at or below the smallest otherwise | the smallest |

A finger drags the whole sheet (`on_touch` on the surface: controls keep their own touches). In the body,
`SheetTouch::next` hands off with the scroll, one row per (state, input): a drag up grows the sheet to its largest
detent before the body scrolls (UIKit's `prefersScrollingExpandsWhenScrolledToEdge`); at the body's top a drag down
moves the sheet; the body does not overscroll. A mouse drags by the header, grabber or padding, never the body.
`drag_to_close(false)` (an alert's default) keeps it from closing by drag; the grabber shows while the sheet drags.

## Scrim, keyboard, look

Up to `largest_undimmed_detent` the scrim is clear and passes input through, the sheet is not modal and Tab can
leave it; above, the scrim fades in until the next detent. The keyboard always lifts the sheet above it; `Extend`
rises to the largest detent while it shows, `FillParent` takes all the room above it. Top and bottom sheets are at
most `size.dialogs.sheet_max_width` (640 px, Material 3) wide, centred; `.detached(true)` floats it the overlay
margin off the edges, rounded all round. Settling springs by `DialogMotion::snap` (`theme.motion.sheet`: critically
damped, no overshoot); reduced motion lands at once.

## Screen readers

The grabber is a `Role::Slider` "Sheet grabber" (`<id>-grabber`) whose value is the detent: Increment and Decrement
move between detents, as UIKit's adjustable grabber.

## Parity

| Feature | UIKit sheet | gorhom | Flutter | Parallax |
|---|---|---|---|---|
| Detents: fraction, fixed, content | `.medium`/`.large`/`.custom` | `snapPoints`, `enableDynamicSizing` | `snapSizes` | yes |
| Start detent, snap to, change event | `selectedDetentIdentifier` | `index`, `snapToIndex`, `onChange` | controller | yes |
| Scroll hand-off both ways | `prefersScrollingExpandsWhenScrolledToEdge` | `BottomSheetScrollView` | `DraggableScrollableSheet` | yes |
| Non-modal below a detent, progressive dim | `largestUndimmedDetentIdentifier` | backdrop `appearsOnIndex` | n/a | yes |
| Keyboard modes | automatic | `interactive`/`extend`/`fillParent` | `viewInsets` | yes |
| Grabber, adjustable | `prefersGrabberVisible` | handle | `showDragHandle` | yes |
| Pinned footer, max width, detached | n/a, n/a, `prefersEdgeAttachedInCompactHeight` | `footerComponent`, n/a, `detached` | n/a, 640, n/a | yes |
| Pan down to close opt-out | `isModalInPresentation` | `enablePanDownToClose` | `enableDrag` | yes |
| Predictive back scale, side-sheet detents | Material 3 | n/a | M3 | deferred: back closes; no width detents (owner) |
| Detents on top sheets | n/a | n/a | n/a | deferred: top sheets keep their content height |

## Tests

[tests/fixes.rs](../crates/widgets/src/dialog/tests/fixes.rs): `a_released_sheet_settles_by_flutters_snap_rule`,
`detent_heights_…`, `sheet_touch_transitions`, `the_scrim_dims_…`, and test-platform runs for detents, the grabber,
undimmed detents and the keyboard.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
