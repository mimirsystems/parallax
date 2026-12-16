# Native views: shape, stacking, pointer input and scroll groups

Part of [native-view.md](native-view.md). `view.styled(NativeViewStyle { .. })` paints a native view with a shape, on a
side of GPUI's content, and says who gets its pointer input (patch [0180](../patches/0180-native-view-style.patch),
core's `window/native_view_style.rs`). The default, also a plain `NativeView`'s: square, below the content, the page's
input. An inlay takes both per kind and per element ([inlay-specs.md](inlay-specs.md)).

| Field | Values | Where it works |
|---|---|---|
| `corner_radii`, `corner_shape` | per corner, circular or continuous | every target cuts the hole to it ([native-view-hole.md](native-view-hole.md)); the mouse must be inside it too |
| `stacking` | `BelowGpuiContent` (showing through a hole), `AboveGpuiContent` (no hole) | above: macOS, iOS (`PlatformWindow::can_show_native_views_above_gpui_content`). Elsewhere it is painted below |
| `pointer_input` | `PageOnly`, `SharedWithPage { drags_kept_by_view }`, `ViewOnly` | [below](#pointer-input) |

## Pointer input

| `NativeViewPointerInput` | iOS, Android | macOS, web | Windows, Wayland |
|---|---|---|---|
| `PageOnly` (default) | the page's | the page's | the page's |
| `SharedWithPage` | [touches and scrolls](native-view-shared-input.md) shared | clicks the view's, [touches and scrolls](native-view-shared-input.md) shared ([web](native-view-web-input.md)) | the app's element decides by `owns_current_scroll` |
| `ViewOnly` | the view's, never contested | the view's | the page's |

- **The page's**: the view takes nothing. Its element and the ones around it hear the pointer as over a solid element,
  so a page scrolls over a video and an `on_click` around it works.
- **Windows and Wayland** give a native view no input of its own (`NativeViewInputSupport::ForwardedByApp`): the view's
  element hears it whatever the style says, and the app passes it on, as inlays do. A style that asks for more is
  logged once per view.
- `DragAxes { horizontal, vertical }` names the drags the view keeps: a map both, a list `vertical`, a button none.

## Above GPUI's content

The container goes above GPUI's view, clipped to the shape, and is placed in the same Core Animation transaction. With
only such views GPUI's layer stays opaque. Glass (`UIGlassEffect`) samples what is beneath the container, so the
container gets the least clip the shape needs (gpui_platform_apple's `native_view_layer.rs`): none for an unclipped
square, one `cornerRadius` for equal corners. Corners of several radii, or a content mask cutting a rounded view, need
a `mask` layer, and glass under a mask has nothing to sample: avoid both for glass. GPUI elements painted after a
view above do not cover it.

## Scroll groups

`Window::with_native_view_scroll_group(Some(NativeViewScrollGroup { id, viewport, offset }), f)`, called in paint, makes
the views painted in `f` move as one. A backend with groups keeps a clip view per group and places each view in its
content, so a scroll step is one change however many views it holds: macOS and iOS (patch
[0184](../patches/0184-apple-native-views-over-and-in-groups.patch)), Windows (patch
[0185](../patches/0185-d3d11-native-view-groups.patch)), Android. Elsewhere the views are placed one by one. The holes
are always cut per view, from the frame's bounds. What to place and what only to scroll is decided once:
[native-view-placement.md](native-view-placement.md).

- On macOS a group's clip view is placed again when the window's height changes, as AppKit counts from the bottom.
- Only changes of `offset` mean something, not its value.
- A view keeps its group while it shows: changing it moves the view to another parent.
- A group is stacked as a whole, where its frontmost view is.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
