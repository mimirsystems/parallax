# Backdrop materials on wgpu

How the wgpu renderer (Linux, Android, the web) draws `PrimitiveBatch::Backdrops`: fork patch
[0151](../patches/0151-wgpu-backdrop-material.patch). The types, the tier table and the scene order are in
[material.md](material.md). The shader is ported from the owner's glass shader (private) @ 8bba8d9
([ledger](../third_party/owner-glass/PORTED.md)).

## Files

| File (in `gpui_renderer_wgpu/src/`) | What |
|---|---|
| `wgpu_renderer/backdrop.rs` | the frame plan, the capture, the blur pyramid, the off-screen frame; its pure tables and their tests |
| `shaders_material.wgsl` | the material (`fs_backdrop`), one pyramid step (`fs_backdrop_build`), the off-screen blit |
| `shaders_material_storage.wgsl`, `shaders_material_webgl.wgsl` | `load_backdrop` over each instance transport |
| `wgpu_renderer/live_image.rs`, `shaders_live_image.wgsl` | live images, and native views' pictures under glass (patch 0214, [live-images.md](live-images.md)) |
| `wgpu_renderer.rs` | hooks: the `Backdrops` arm, `begin_frame_pass`, `RenderTarget`, `gpu_tier`, `COPY_SRC` on the surface |

## A frame

1. `BackdropRenderer::prepare` takes GPUI's plan (patch 0156, [material-cache.md](material-cache.md)): the regions
   each reading batch captures (far-apart panes one rect each, a batch over an unchanged backdrop none), their keys,
   and each batch's runs. A rect's origin is on the grid of its deepest level (so a pane moving over a still picture
   builds the same pyramid); its levels come from its deepest frost (`levels_for`, at most 7).
2. Each region asks the window's `PyramidCache` for the pyramid that holds its key, rect and enough levels: found, it
   **reuses** it; otherwise it **captures** into a recycled or new one.
3. The opaque prepass stops at the first capture (`GlobalParams.opaque_cut`); later opaque quads draw in their
   batches. So no quad painted over a backdrop is in its capture ("opaque above" golden row).
4. At a capturing batch the pass ends, the rect is copied into level 0, the pictures of the native views under it are
   drawn into that level behind what it holds (destination-over), each level is one Dual Kawase draw into the next mip
   (viewport = what was captured), and the pass resumes with `LoadOp::Load`. Depth restarts: nothing after a capture
   can sit behind a prepass quad, so depth is never stored. A reusing batch draws without a split.
5. Surfaces without `COPY_SRC` (GL, WebGL2) draw a capturing frame into `backdrop_indirect_frame` and blit it on at
   the end. A frame that only reuses draws straight onto the surface.

Pyramids (in the cache, LRU by bytes), the off-screen frame and the uniform slots persist: once warm, a frame
allocates nothing of its own. Frames are timed with timestamp queries where the adapter has them
(`wgpu_renderer/gpu_timer.rs`) for the frame-time governor. Tiers: `gpu_tier` (one table) gives Full on Vulkan, Metal, D3D12, WebGPU, Blur on
GL and WebGL2, and Solid on native software adapters (`DeviceType::Cpu`: lavapipe, SwiftShader, llvmpipe, the
Android emulator's GL on SwiftShader), where blur alone costs 0.6-2.5 s a frame; in a browser (`Host::Browser`, wasm)
a software adapter keeps Blur. Blur skips refraction, dispersion and the rims.

## Numbers

GPU time per 1080p frame (`backdrop_frame_times`, ignored by default: `scripts/patch-test.sh backdrop_frame_times
--ignored --nocapture`; submission to completion, mean of 120 frames, house glass, 96 stripes behind). Capturing:
something under every pane changes each frame; reusing: nothing does.

| Adapter | No glass | 1 pane capturing / reusing | 10 panes capturing / reusing | Per pane, capturing |
|---|---|---|---|---|
| NVIDIA RTX 5060, Vulkan | 0.081 ms | 0.137 / 0.092 ms | 0.200 / 0.159 ms | ≈ 0.012–0.056 ms |
| lavapipe (CPU), Vulkan | 1.82 ms | 10.3 / 3.6 ms | 15.9 / 11.6 ms | ≈ 1.4–8.5 ms |

The same test times corner shapes: [corner-shapes.md](corner-shapes.md#cost).

Groups (patch 0158, same run, NVIDIA, capturing / reusing; 320 × 360 px panes 50 px apart): 4 separate panes
0.201 / 0.167 ms, the same 4 in one group merging within 24 px 0.264 / 0.223 ms (each member's draw grows by
merge × ln 4 and evaluates all four). That run's 1 pane was 0.153 / 0.125 ms: one code path reads every member from
the instance buffer, single panes included.

In an app, the motion demo's Glass screen logs `ms per frame` while a pane slides (every frame captures): Chromium
WebGPU and WebGL2 hold 16.6 ms (60 Hz, vsync-bound); the headless Android emulator, which renders GL in software
(SwiftShader), draws about 61 ms per frame, about what it takes without glass there.

## Tests

`scripts/patch-test.sh backdrop` ([patch-tests.md](patch-tests.md)) runs on the host's Vulkan:
`backdrop_golden_rows` ([material-goldens.md](material-goldens.md)), `an_indirect_frame_draws_what_a_copied_one_does`,
`an_opaque_quad_above_glass_does_not_bleed`, `a_pyramid_is_reused_while_nothing_under_it_changes`,
`backdrop_shaders_are_valid_wgsl` (both transports), `gpu_tier_rows`, `instance_data_transport` (a GL device whose
bindings must be 16-byte multiples takes the texture transport, so paths draw on the emulator), and `backdrop.rs`'s
tables. GL is checked on the Android emulator and WebGL2 in the browsers (Chromium by the widgets checks; Firefox by `scripts/web-glass-check.sh`, CI `essentials web`: the
motion demo's Glass screen under xvfb with WebGL2, a pixel of the frosted pane over the dark bar must differ from the bar).

## Not yet

Layers, ink and water; a tilt-driven light.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
