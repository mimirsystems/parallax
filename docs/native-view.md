# Native views: the shared design

A `NativeView` shows an OS-native view (a browser page, video, map) under GPUI's content, through a hole GPUI
paints. The view's own frames reach the screen through the OS compositor and draw no GPUI frame
([issue #1](https://github.com/xuckless/parallax/issues/1); gate: [native-view-gate.md](native-view-gate.md)). Upstream GPUI has it on macOS only; this
page is what every target shares. Per target: [native-view-wayland.md](native-view-wayland.md),
[native-view-windows.md](native-view-windows.md) (and [WebView2](native-view-webview2.md)), [native-view-apple.md](native-view-apple.md),
[native-view-android.md](native-view-android.md), [native-view-web.md](native-view-web.md). Runtime checks per target:
[Wayland](native-view-wayland-checks.md), [Apple](native-view-apple-checks.md), [Android](native-view-android-checks.md),
[web](native-view-web-checks.md); Windows' are in [native-view-windows.md](native-view-windows.md).

## One API

`NativeView::new(view, window, cx)` takes the platform's own view as a pointer, as upstream's macOS one takes an
`NSView`: a `UIView` on iOS, DirectComposition content (or a visual on GPUI's device, as WebView2 wants) on Windows, the app's `wl_surface` on Wayland (owner
decision, 2026-11-27), a JNI reference to a `View` or `SurfaceControl` on Android, a DOM element (`web_sys::HtmlElement`)
on the web. The handle is an element: paint it where the view goes, and elements painted after it cover it.
`NativeView::bounds(window)` gives where it showed in the last frame: the whole view, so pointer positions stay view-relative when a clip cuts it. A view its element's clip
cuts (scrolled partly out of a container) shows only the part the clip leaves, at its full size and position, on
every target (a clipping container on Apple, a clip visual on Windows, a crop on Wayland, `setClipBounds` or a
`SurfaceControl` crop on Android, API 33+ for the crop; the slot's clip on the web); clipped away entirely, it
hides. On Wayland the app commits every buffer through `parallax::linux::NativeViewBuffers`, which sets that crop for
each buffer's size ([native-view-wayland.md](native-view-wayland.md#clipped-views)).

`styled` gives a view a shape, a side of GPUI's content and its own touches, and scroll groups move many views as
one: [native-view-style.md](native-view-style.md).

## Placement

What shows of a painted view (its visible part, rounding for a coarser grid, the hole inset, the background colour) is
decided once, in gpui's `native_view_placement`: [native-view-placement.md](native-view-placement.md).

## The hole

Each renderer cuts a transparent hole where a view shows, in paint order, and the window blends only while a view
is attached: [native-view-hole.md](native-view-hole.md) (Metal, Direct3D 11, wgpu, the alpha mode and its log, the
inset).

## Input

The view's style says who gets its pointer input, the page by default on every target: `NativeViewPointerInput`
([native-view-style.md](native-view-style.md#pointer-input)). `PlatformWindow::native_view_input_support()` says only what
the platform can do with it (patches [0049](../patches/0049-native-view-input-occlusion.patch) and
[0180](../patches/0180-native-view-style.patch)):

| `NativeViewInputSupport` | Targets | Input a view is to have |
|---|---|---|
| `DeliveredByPlatform` | macOS, web | the platform gives it to the view (AppKit hit-tests it; the browser does, with the canvas's `pointer-events` toggled by GPUI's hit test, patch [0068](../patches/0068-web-native-view-pointer.patch)) |
| `TouchesHandedOverByWindow` | iOS, Android | the window gets it all, and the platform gives the view the touches that are its own or shared |
| `ForwardedByApp` | Windows, Wayland | the window gets it all; the view's element hears it, and the app passes it on |

While the page has the input, the view's element occludes like a solid element
(`HitboxBehavior::BlockMouseExceptAncestors`): it and its ancestors hear the pointer, elements painted before it don't,
elements painted after it keep theirs. While the view has it, the element blocks the mouse from everything behind.

To hear the input yourself, add listeners to the view's element (`view.clone().into_element().on_mouse_move(…)`) and subtract
`view.bounds(window)`'s origin for view-relative positions. The hit test skips every hitbox behind the view whose
element is not on the view's dispatch path (`Occlusion` in gpui's `window/native_view_input.rs`). Keys while the
view's `FocusHandle` is focused follow macOS's rule for its views: `reserve_action` bindings and the rest of a pending
binding first, then the view's element's key listeners (forward the key and stop it), then the other key bindings.

Tab goes through a view and out, and a view under a dialog takes no input: [native-view-focus.md](native-view-focus.md).

## Placement in step

A frame that moves, resizes, shows or hides a view must place the view in the same compositor transaction as the hole
(`places_views()`): Core Animation's transaction on Apple, `wl_subsurface.set_sync` on Wayland, GPUI's own
DirectComposition `Commit` on Windows, which also shows GPUI's frame while a view shows (a DComp surface, as a swap
chain's present is not tied to a commit), the transaction applied with GPUI's next buffer on Android (a `SurfaceControl`,
API 34+; a `View` moves with the window's own frame), the animation frame that draws the canvas on the web. Every other frame leaves the view alone, so its own frames never wait for
GPUI.

## Tests

- `window::native_view::tests::window_input::window_input_over_a_native_view_reaches_its_element` (patch 0051): one
  row per input, with an element painted under the view that must hear none of it; `window::native_view_input::tests`:
  the hitbox behaviour per mode. A focused native view that is dropped hands focus back (0200's
  `sync_native_view_focus`); iOS also hands the keyboard back itself when the view goes (0064).
- Both run in [scripts/patch-test.sh](../scripts/patch-test.sh) ([patch-tests.md](patch-tests.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
