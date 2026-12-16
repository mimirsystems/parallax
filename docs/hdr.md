# HDR: colours brighter than white

Fork patch [0160](../patches/0160-hdr-core-apple.patch) adds high dynamic range to GPUI: a window can opt into a float
surface, and a fill can be brighter than SDR white. SDR stays the default, so existing windows draw exactly as
before. [0161](../patches/0161-hdr-wgpu.patch) adds the wgpu surfaces and [0163](../patches/0163-hdr-d3d11.patch) the Direct3D 11 ones; HDR images come in 0162 ([hdr-images.md](hdr-images.md)).

## Using it

```rust
use parallax::gpui::{DynamicRange, WindowOptions, solid_background, white};

let options = WindowOptions { dynamic_range: DynamicRange::High, ..Default::default() };
// In render: twice SDR white's light, shown up to what the display can give.
div().bg(solid_background(white()).brightness(2.0))
// How far past white this window can show now (1.0 = SDR window, display or renderer).
let headroom = window.hdr_headroom();
```

- **`Background::brightness(f32)`** scales the fill's *linear* light exactly: 2.0 is twice white's luminance. It works on
  solids, gradients and patterns, in the quad and path passes. The default is 1.0, which changes nothing. Values
  below 1 dim the fill, and a negative value counts as 0. An SDR window clamps the fill at white.
- **`WindowOptions::dynamic_range`** is `Standard` (the default) or `High`. Where the renderer has no float surface
  (GL, WebGL2, a backend before 0161), a `High` window draws as `Standard` and reports headroom 1.0.
- **`Window::hdr_headroom()`** is `DynamicRange::headroom(display headroom)`: always 1.0 for a `Standard` window,
  and never below 1. It is read live, so read it while painting, for example to cap a glow at the headroom.

## How it draws

| Backend | `Standard` | `High` | Headroom from |
|---|---|---|---|
| Metal (macOS, iOS 16+) | `BGRA8Unorm` | `RGBA16Float`, extended sRGB (extended Display P3 with `use_display_p3`), `wantsExtendedDynamicRangeContent` | `NSScreen.maximumExtendedDynamicRangeColorComponentValue` / `UIScreen.currentEDRHeadroom` |
| wgpu: Vulkan (Linux, Android), Metal, WebGPU | 8-bit as before | `Rgba16Float` + extended sRGB where the surface lists it (WebGPU: `toneMapping: "extended"`), else extended linear sRGB + a decode pass, else `Standard` | wgpu's `display_hdr_info`; Android `Display.getHdrSdrRatio` (API 34+); web `(dynamic-range: high)` → 2.0; Linux: 1.0 (wgpu reports nothing) |
| wgpu GL, WebGL2 | 8-bit | `Standard` | 1.0 |
| Direct3D 11 | `B8G8R8A8` | `R16G16B16A16_FLOAT` swap chain in scRGB (`SetColorSpace1(G10_NONE_P709)`) + a decode pass | `IDXGIOutput6::GetDesc1` `MaxLuminance` / the SDR white level, when Windows HDR is on |
| Test platform | — | — | `TestWindow::set_display_headroom` |

- **Blending is unchanged.** Extended sRGB is gamma encoded like the SDR surface, so GPUI keeps blending in gamma
  space. Every backend's shaders (`brighten` in `prepare_background`) decode the colour with the sRGB curve the float
  surface (or the scRGB pass) decodes with, mirrored below 0 and continued above 1, scale it and encode it again, so
  linear light is exactly `brightness` times; at 1 the colour is untouched.
- **A float surface that fails falls back.** wgpu configures a `High` window's surface in error scopes; a driver
  that lists a float surface it then refuses gets the `Standard` one on the same adapter (adapter selection never
  rejects the adapter for it), and a second window's surface is configured in scopes too.
- **Direct3D 11 reads the display when it changes**: at creation, on a move to another monitor, on
  `WM_DISPLAYCHANGE` (HDR on or off) and on `WM_SETTINGCHANGE` (the SDR brightness slider). `hdr_headroom()` and the
  SDR white every frame decodes with return those cached levels.
- **Linear surfaces decode at the end** (patches 0161, 0163). scRGB (D3D11, and wgpu where extended sRGB is not listed) wants
  linear light, so GPUI draws the frame encoded into a float texture as everywhere else and one full-target pass
  decodes it (extended sRGB curve, premultiplied alpha divided out and back). Text gamma correction
  (`alpha_correction.hlsl`) and blending therefore see the values they see on SDR. On D3D11 the pass also scales by
  the SDR white level over 80 nits, so white matches the Windows desktop. wgpu: `wgpu_renderer/hdr_output.rs`;
  D3D11: `directx_renderer/hdr_plan.rs` (decisions), `hdr_display.rs` (ported from wgpu-hal), `hdr_output.rs`.
- **One surface format per renderer.** `metal_hdr.rs` in `gpui_platform_apple` (added by the patch) maps
  (range, Display P3) to the layer, one table row per pair. Every pipeline,
  the backdrop pyramid and custom-material pipelines take its pixel format. A capture is a blit, so the pyramid
  holds the target's format.
- **Backdrop materials stay SDR materials.** The glass shaders (Metal, WGSL, HLSL) clamp their output at white,
  as an 8-bit target does, so on a float surface the glass looks the same: it passes the shared goldens there.
  HDR content seen through glass shows at white. Custom material shaders are not clamped.

## Checks

- Core rows: `scripts/patch-test.sh hdr` (`brightness_rows`, `headroom_rows`, `a_window_reports_its_headroom`).
- Metal rows on a Mac, from `build/parallax-gpui/`, with `build/goldens` linked to `../goldens` as in
  [material-metal.md](material-metal.md):
  `cargo test -p parallax-gpui-apple --features test-support,objc2-core-video/CVBase --lib -- metal_hdr backdrop custom_material`.
  `metal_hdr::tests::brightness_rows` reads fills back from a float target (`render_scene_to_rgba_f32`) and from an
  SDR one: brightness 2 reads 1.353 (the sRGB curve's encoding of 2) on the float target and 1.0 on SDR. `golden_rows` and
  `custom_materials_read_the_backdrop` run on both surfaces.
- wgpu rows on Linux (lavapipe or a GPU): `scripts/patch-test.sh hdr` adds
  `brightness_reads_past_white_on_float_targets` (headless `WgpuHeadlessRenderer::new_with_range`,
  `render_scene_to_rgba_f32`: 1.353 on extended sRGB, 2.0 after the scRGB decode, 1.0 on SDR), `surface_output_rows`,
  `headroom_rows`; D3D11's `hdr_plan::tests` run on the host in the same script. Android: `cargo test -p parallax-android hdr`.
- By eye (owner): a Windows HDR display, a Wayland compositor with colour management, an Android 14+ HDR phone and
  Chromium on an HDR display, as for EDR below.
- By eye (owner, on an EDR Mac or iPad): a `High` window with fills at brightness 1, 2 and 4 side by side shows
  them brighter step by step up to the headroom. The same window set to `Standard` shows all three as one white,
  and SDR content looks the same in both.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
