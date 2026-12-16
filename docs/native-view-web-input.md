# HTML elements in an app: who gets the pointer

`NativeViewStyle::pointer_input` ([native-view-style.md](native-view-style.md#pointer-input)) for a DOM element shown as
a native view ([native-view-web.md](native-view-web.md)). Patches
[0207](../patches/0207-native-view-having-drag.patch) (core) and
[0208](../patches/0208-web-native-view-shared-input.patch) (gpui_platform_web, `native_views/shared_input.rs`; the steps
are tables in `native_view_layout.rs`). The other way round, a canvas in an HTML page: [web-islands-input.md](web-islands-input.md).

| | Click, tap, mouse drag | Wheel | Finger's drag |
|---|---|---|---|
| `PageOnly` (default) | GPUI's | GPUI's | GPUI's |
| `SharedWithPage` | the element's | the element's on an axis it keeps or while it can scroll that way, else GPUI's; the element's after all where nothing of GPUI's moves by it | the same |
| `ViewOnly` | the element's | the element's | the element's |
| an `<iframe>`, not `PageOnly` | the iframe's | the iframe's | the iframe's |

- **An iframe's document tells its parent nothing**, so `SharedWithPage` is `ViewOnly` there. Past its end the browser
  scrolls what scrolls around the canvas in the HTML page, never GPUI's page. A same-origin iframe is treated the same.
  To scroll GPUI's page over one, use `PageOnly`.
- **Can it scroll?** The innermost element under the pointer up to the view's own, with `overflow: auto` or `scroll` and
  room that way. `overflow: hidden`, shadow roots and scrollers drawn by script (a map) don't count: give those
  `drags_kept_by_view`, or answer with `NativeView::set_can_scroll_towards`.
- **Nothing of GPUI's moves** by a scroll's first step: the element gets that step and the rest (a map that zooms by script).
- **Once per gesture**, by core's rule (`native_view_scroll.rs`). An element that reaches its end keeps the scroll; one
  that slides under the pointer while the page scrolls doesn't take it, `ViewOnly` included.
- **A finger** is heard by both until GPUI wins it, past its slop: the element then gets a `pointercancel` and a
  `touchcancel` and no more. With nothing around it that scrolls, the drag stays the element's.
- **Several fingers** on one element are one gesture, as in core (`Contest`, patch [0210](../patches/0210-native-view-gesture-owner.patch)):
  the first finger decides whether the element or GPUI has it, and a later one never flips it back; two before either is
  decided are the element's pinch. A finger whose end the browser never sent is cancelled by the next start with its id,
  or by the next first finger (patch [0220](../patches/0220-web-lost-touch-ends.patch)).
- **What neither wants** goes on to the HTML page around the canvas as `data-gpui-pointer-input` says.
- An element that handles a kept axis by script sets its own `touch-action`, as on any page: else the browser takes the drag.

## Limits by browser

| Browser | |
|---|---|
| Chromium | a wheel's events stay with the element the scroll started on. One the browser already scrolls by can't be taken back, so it stays the element's |
| Firefox | the first `touchmove` decides for the whole drag: one that starts sideways and turns is not given back. Shift+wheel reaches GPUI as a vertical scroll |
| Safari | the first `touchmove` may be a pixel in any direction, so a drag can be judged by it. Without a `TouchEvent` constructor the element gets the `pointercancel` alone, and a warning is logged |

Reasoned from the sources in [web-islands-input.md](web-islands-input.md) and the specs; nothing here was run in a browser yet.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
