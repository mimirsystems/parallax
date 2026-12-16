# 3D: `parallax-3d`

A plugin ([plugins/3d](../plugins/3d/src/lib.rs)) that shows 3D drawn with wgpu inside a GPUI layout. It is Option 2
of the 3D plan: the 3D draws into a surface of its own, a [native view](native-view.md) that GPUI shows through a
hole ([native-view-hole.md](native-view-hole.md)). No GPUI patch, no external-texture primitive (Option 3, later).
It keeps the plugin contract ([plugins.md](plugins.md)): it depends on `parallax` only.

```rust
let viewport = Viewport3d::new(LitCube::default(), window, cx);   // or the app's own Renderer
div().w(px(640.)).h(px(400.)).child(viewport.clone())             // it fills its parent
```

## The API

| Item | What it is |
|---|---|
| `Viewport3d::new(renderer, window, cx) -> Entity<Viewport3d>` | the view; `status()` (`Starting`, `Running(&AdapterInfo)`, `Failed(&Error)`), `frames()`, `set_background`, `set_accessibility_label` (kept for a view made again). Input: handlers on the div that holds it |
| `trait Renderer` | `init(device, queue, format)`, `resize(SurfaceSize)`, `render(view, FrameTime) -> Next` (`Frame` animates, `Idle` waits for GPUI's next paint) |
| `LitCube` | the built-in renderer: wgpu's shadow example's cube and lights, its cube example's camera ([third_party/wgpu/PORTED.md](../third_party/wgpu/PORTED.md)) |
| `parallax_3d::wgpu` | GPUI's own wgpu (30), so a renderer and GPUI share one copy |
| `Error` | `View` (no native view here), `Surface`, `CreateSurface`, `Configure`, `Adapter`, `Device`, `DeviceLost` (`#[non_exhaustive]`; `Failed` is for good: make a new viewport) |

Any engine that takes a wgpu device can be the renderer: an app can drive Bevy (its `RenderCreation::Manual` with
the device and queue from `init`, at Bevy's wgpu version) from `render`.

## How it works

| Piece | What it does |
|---|---|
| [host.rs](../plugins/3d/src/host.rs) | one `target` module per row below: `attach`, `ready`, `create_surface` (a surface and what keeps its window), `surface_configured`, `backends()` (tried in order; Android's from parallax-android's backend table, GL first on emulators) |
| [gpu.rs](../plugins/3d/src/gpu.rs) | one instance, adapter and device per viewport (async: the web's adapter is a promise); the surface `Slot` (`Empty → Made → Ready`, `Refused`) is configured at the element's size in an error scope, the renderer draws, the frame is presented |
| [frame.rs](../plugins/3d/src/frame.rs) | pure: the surface size (the element's corners snapped to device pixels, as GPUI snaps the hole, shrunk to the device's largest texture keeping the aspect) and `FrameClock` (`Stopped` / `Running`: a frame's step is at most 100 ms, a pause resumes where it was) |
| [lib.rs](../plugins/3d/src/lib.rs) | `View` (`NoView`, `Attached { stage, slot, shown }`, dropped in that order) and `Stage` (`Starting`, `Running`, `Failed`); a canvas painted with the view draws the 3D in GPUI's paint, at this frame's bounds, so the 3D and the hole move in the same frame (once a frame); host `Event`s arrive over a channel |

## Targets

The one table of targets; the crate, the guide and each host module link here.

| Target | The view | wgpu |
|---|---|---|
| Wayland | a `wl_surface` on GPUI's connection (a subsurface of the window) | Vulkan |
| Windows | a DirectComposition visual on GPUI's device, committed after wgpu sets a new swap chain on it; made again when GPUI's device changes | DX12 (composition swap chain) |
| macOS, iOS | an `NSView` / `UIView` (wgpu adds its `CAMetalLayer`) | Metal |
| Android | a `SurfaceView` (API 28+); its `Surface` exists only while shown: `SurfaceWatch.java` (a `SurfaceHolder.Callback`) asks for a paint when it comes and drops the wgpu surface inside `surfaceDestroyed` | the device's backend row: Vulkan then GLES, GLES first on emulators |
| Web | a `<canvas>` in the view's slot | WebGPU, else WebGL2 (wgpu's detection) |
| X11, XWayland | none: GPUI has no native views there, `status()` is `Failed(View)` | — |

The 3D presents in `Mailbox` where the surface offers it, else `Fifo` (`PRESENT_MODES`), never `Immediate`, which
tears on Metal; GPUI's frames set the pace. While the renderer returns `Next::Frame`, GPUI draws a frame for each 3D
frame (the window repaints); `Idle` stops both. No frame spins while it cannot draw: a missing surface waits for the
platform's (Android), a surface wgpu refused waits for the next one, an occluded window retries every 250 ms (GPUI
tells no visibility change), and an adapter that cannot present, a failed texture or a lost device fail the viewport.

## Limits

- **Nothing GPUI draws blends over the 3D.** Opaque elements painted after the viewport cover it (the example's
  div); glass, a backdrop or a translucent element over it shows the hole's colour, not the 3D blurred or blended.
- **Clipping:** only the view's own rectangle. On Wayland a viewport cut by a scrolling container shows its whole
  frame squeezed into the visible part: a swap chain commits its own buffers, so GPUI's crop (set for buffers the app
  commits through `NativeViewBuffers`) does not apply. Keep viewports unclipped there.
- **One surface per viewport**, and one device per viewport: many small 3D views each cost a native view and a device.
- A resize rebuilds the swap chain each frame it changes size (Android's 3D frame rate halves while it resizes).
- Option 3 (an external texture in GPUI's scene) lifts the first three limits.

Checks and their results: [plugin-3d-checks.md](plugin-3d-checks.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
