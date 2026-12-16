# Native views on the web

Patch [0067](../patches/0067-web-native-view-slots.patch): a DOM element (an iframe, a video, a canvas) shown under GPUI's
canvas through the wgpu renderer's hole ([native-view.md](native-view.md)). Code: gpui_platform_web's new `native_views.rs`
(the DOM shell) and `native_view_layout.rs` (pure decisions); the slot lifecycle is ported from Flutter's
`content_manager.dart` and `slots.dart` ([PORTED.md](../third_party/flutter/PORTED.md)). Checks and results:
[native-view-web-checks.md](native-view-web-checks.md).

## Using it

`NativeView::new(NonNull::from(&element).cast(), window, cx)` with a `web_sys::HtmlElement` (GPUI keeps its own
reference). GPUI moves the element into its slot, so make it fresh: moving an `<iframe>` already in the document reloads
it. Give it `width` and `height` (`100%` fills the view; unset, GPUI sets `100%` and warns, as Flutter does).
`view.set_background(colour, cx)` colours the slots ([native-view-placement.md](native-view-placement.md)'s
`background`): a cross-origin iframe draws in its own process and shows its new size a frame after a resize, and the
colour fills that frame (white for most pages). With no colour the page behind the canvas shows there.
[examples/native-view](../examples/native-view/) ([web.rs](../examples/native-view/src/web.rs), its
[index.html](../examples/native-view/index.html)) does all of this ([examples-native-view.md](examples-native-view.md)).

## What GPUI does

- **DOM.** While views exist, a `<gpui-native-views>` layer before the canvas, which is raised above it (`position:
  relative; z-index: 1`); per view a `<gpui-native-view-slot>` (the part its content mask leaves, `overflow: hidden`)
  around a `<gpui-native-view>` (the view's bounds) around the element; above the slots, the shields. The layer
  follows the canvas's box (fractional, from `getBoundingClientRect`) wherever the page puts the canvas. The last view
  takes the layer and the document's listeners with it, and the canvas gets its own styles back.
- **Placement.** In `draw`, before the renderer draws: a view whose placement changed gets `transform:
  translate(..)`, `width` and `height` from the core's `visible` ([native-view-placement.md](native-view-placement.md)).
  The bounds are whole device pixels already, so the boxes sit on the hole's pixels at 1.25 too. Unchanged views are
  not touched. Not painted, or clipped away: `display: none` (an iframe keeps its page). DOM changes and the canvas
  reach the screen in the same browser frame.
- **Alpha.** WebGPU: the canvas is `premultiplied` only while a view shows (0047), logged as `native views: window
  surface alpha mode PreMultiplied`. WebGL2: the context is premultiplied from creation (the browser's default, which
  wgpu keeps), logged as `native views: WebGL2 canvas, premultiplied alpha (the context's default)`.
- **Input** (`NativeViewInputSupport::DeliveredByPlatform`, as macOS). A `PageOnly` view, the default, has
  `pointer-events: none` on its slot; the rest is for the others, and what a `SharedWithPage` one leaves to GPUI is in
  [native-view-web-input.md](native-view-web-input.md). A capture listener on the document sees each pointer event first.
  Events whose target is neither the canvas nor inside the layer (the rest of the page) are left alone. For the
  others it asks GPUI's hit test (`hit_test_native_view`) and sets the canvas's `pointer-events`
  (`native_view_layout::step`, one row per state × event × what the browser hit): `none` over an uncovered view, so
  the browser gives the element trusted events (iframe clicks and wheels, text selection, video controls); `auto`
  elsewhere. Over a view, GPUI's hitboxes painted after it that block the mouse (`occlude`,
  `block_mouse_except_scroll`: the hitboxes that keep the mouse from a view on every target since Zed `48293a7`;
  `PlatformWindow::on_native_view_occluders`) get transparent shields, so the pointer leaving an iframe for a GPUI div lands on GPUI's side; an event the browser
  gives a shield or the layer is copied to the canvas (a wheel event is handed over itself). One a shield takes where GPUI now hit-tests the view puts every
  shield back and is copied to the element under it (a same-document element; an iframe's own document gets no
  copy). A drag stays with its press's target. Views that start to show, and every touch release, give the views the
  pointer, so a tap needs no hover; after each frame a still mouse that GPUI's content moved a view under is given to
  the view, so the next wheel tick scrolls it.
- **Focus.** `set_focused_native_view(Some)` focuses the element unless DOM focus is inside it already (an `<input>`
  in it stays focused). DOM focus moving into a slot focuses the view's handle: the document's `focusin`, or the
  window's `blur` when focus moves into an iframe (the parent document sees no `focusin` then). `None`, or the view's
  slot leaving the document with focus inside it, gives DOM focus back to GPUI's IME mirror, so keys reach GPUI's
  field again. A view that had focus gets it back at the same element; Tab and the page's own fields:
  [native-view-focus.md](native-view-focus.md).
- **Scale emulation.** DevTools' device mode and Playwright's `deviceScaleFactor` scale `devicePixelRatio` but not
  `devicePixelContentBoxSize`; gpui_platform_web now trusts that box only where it agrees with the CSS box times the ratio
  (patch [0070](../patches/0070-web-canvas-device-pixel-size.patch)).

Costs: the capture listeners (and a non-passive document `wheel` listener) exist only while a view is attached; frames
that place nothing write no style; the shields are rebuilt only when GPUI's hitboxes over a view change.

## Tests

`native_view_layout`'s tables (`placement_of_a_view`, `pointer_target_steps`, `a_fingers_touch_steps`,
`a_scroll_container_has_room_up_to_its_last_pixel`) run in
[patch-test.sh](../scripts/patch-test.sh)'s `web-pure` crate ([patch-tests.md](patch-tests.md));
`native_view_occluders_are_the_hitboxes_painted_over_it` with GPUI's tests. In a browser:
[native-view-web-checks.md](native-view-web-checks.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
