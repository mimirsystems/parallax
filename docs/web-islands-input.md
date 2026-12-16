# Web islands: the wheel and the finger

A canvas in a page that scrolls has to share with it. Who gets a wheel or a drag over an island
([web-islands.md](web-islands.md)), and why it is decided the way it is. Patches
[0205](../patches/0205-vertical-drags-content-uses.patch) (core) and
[0206](../patches/0206-web-gestures-shared-with-page.patch) (gpui_platform_web, `gestures_shared_with_page.rs`).

## The rule

`data-gpui-pointer-input` on the canvas or an element around it; `<parallax-island pointer-input="…">` sets it
([islands.js](../site/docs-gen/assets/islands.js) `POINTER_INPUTS`). gpui_web reads it as each gesture starts.

| Value | Wheel | Finger | `touch-action` |
|---|---|---|---|
| `page-only` | never reaches GPUI | the browser takes every drag | `pan-x pan-y pinch-zoom` |
| `shared-with-page` (islands' default) | GPUI's if it used the first event | vertical: GPUI's if it uses that direction; sideways: GPUI's | `pan-y pinch-zoom` |
| `island-only` (gpui_web's default) | GPUI's, always | GPUI's, always | `none` |

- A canvas without the attribute fills its page: `preventDefault` on every wheel, so a swipe never goes back in history.
- **Used**, for a wheel: the dispatch was stopped or its default prevented. Scroll views stop a scroll that moved them
  (patch 0111); an `on_scroll` of your own that acts on a wheel must call `cx.stop_propagation()`.
- **Used**, for a finger: `VerticalDragsContentUses { up, down }`, told as the finger goes down. A scroll view counts in
  the directions it can still move; a vertical slider, an `on_touch` and a caught fling count in both. A
  `TouchDragKind::Pan` doesn't: it waits longer than a scroll, so it loses to one, as in a GPUI page.
- One owner per gesture. The wheel's is held through its momentum by `WheelScrollDecision` (Chromium's handler: 500 ms
  of rest, 10 px of travel or a modifier change end it). At a list's end nothing changes hands; the page has the next one.
- `touch="demo"` is `touch-action: none` with a shared wheel.

## What browsers allow

| | Chromium | Safari | Firefox |
|---|---|---|---|
| `touch-action` | read at `touchstart`; later changes wait for the next finger | the same | the same |
| Claiming a drag | prevent the first `touchmove`, sent once the finger left Chromium's slop | prevent the first `touchmove`; a later one works until the scroll starts | prevent `touchstart` or the first `touchmove` past its slop |
| The browser takes a drag | `pointercancel`: GPUI unwinds the touch | the same | the same |
| Wheel | once the page scrolls, the rest of the gesture is not cancelable | only the first event of a trackpad gesture decides | the first event decides for the whole transaction |

So the finger's answer is needed on its first move, before GPUI's slop: hence patch 0205, which says it at the
start. A drag is asked about again until GPUI's slop, because Safari's first move can be a pixel in any direction.

Can't be done, and what happens instead:

- **Firefox's wheel transaction lasts 1.5 s**, GPUI's and Chromium's 0.5 s. A list that could scroll again between the
  two moves together with the page. The pointer moving, or a longer rest, ends it.
- **Trackpad phases**: no browser reports them, so two swipes less than 0.5 s apart are one gesture.
- **Whether the page moved** isn't told: at the page's own end, a wheel turned back within 0.5 s is still the page's.
- **Ctrl+wheel** (a trackpad pinch, the browser's zoom) is a wheel like any other: a list under it scrolls.
  GPUI's scroll views move by it and stop it, so its first event can't tell a list from content that asked for a zoom.
- **Two fingers** zoom the page unless GPUI has the first one already; a view that pinches needs `island-only`.
- **A host page with its own canvas CSS** must set the `touch-action` above itself (with `!important`: gpui_web writes
  `none` inline).

Read from the specs and the browsers' sources (2026-12-11), not yet checked by hand on devices: [Touch Events](https://www.w3.org/TR/touch-events/#event-touchmove); Chromium
`components/input/passthrough_touch_event_queue.cc`, `mouse_wheel_event_queue.cc`; WebKit
`WKContentViewInteraction.mm`, [bug 218764](https://bugs.webkit.org/show_bug.cgi?id=218764); Firefox
[AsyncPanZoom](https://source.firefox.dev/docs/gfx/AsyncPanZoom.html), `InputBlockState.cpp`.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
