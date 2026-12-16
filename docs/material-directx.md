# Backdrop materials on Direct3D 11

How the Windows renderer draws `PrimitiveBatch::Backdrops` ([material.md](material.md) has the types, tiers and
scene order). Fork patch [0153](../patches/0153-directx-backdrop-material.patch): `material.hlsl` (the shader, ported
from the owner's glass shader (private) @ 8bba8d9, [ledger](../third_party/owner-glass/PORTED.md)),
`directx_renderer/directx_backdrop.rs` (acting) and `directx_renderer/backdrop_plan.rs` (deciding, plain values). It
follows the wgpu renderer ([material-wgpu.md](material-wgpu.md)) rule for rule and is held to the same golden set
([material-goldens.md](material-goldens.md)).

## One batch, step by step

| Step | What | Cost rule |
|---|---|---|
| capture | `CopySubresourceRegion` of each region the batch captures from the back buffer into level 0 of its pyramid texture; the origin snaps to the grid of the deepest level, so a pane moving over a still backdrop builds the same pyramid | reach rect only |
| pictures | the picture of each native view under the region ([0216](../patches/0216-directx-live-images.patch), `directx_live_image.rs`), drawn into level 0 behind what the window has there, so glass refracts a view and GPUI's pixels over it stay in front | one draw per view under glass |
| pyramid | the levels the batch's deepest frost reads (`levels_for`, up to 7), each drawn from the one above (Dual Kawase: 4 × centre + 4 diagonal taps, / 8), one render-target switch per level, no depth | blur on downsampled copies |
| material | back buffer and depth rebound, viewport depth set to the batch's; one instanced draw per run of the batch's backdrops, reading its region's mip chain | one pyramid per region |
| skip | a region whose key a kept pyramid holds draws without capturing or blurring | skip when unchanged |

Which rects a batch captures, and which pyramid each run of its elements draws from, is GPUI's plan (patch 0156,
[material-cache.md](material-cache.md)). Pyramids, in 128 px granules (so every level is exactly half the one above),
live in its `PyramidCache`: nothing is allocated per frame once warm. Frames are timed with timestamp queries
(`directx_renderer/gpu_timer.rs`) for the frame-time governor. Reads
clamp to the captured texels at every level, as the owner's `CLAMP_TO_EDGE` does at its backdrop's edge.

**The key** is the plan's: every primitive drawn under the region's rect before its capture, the rect and whether
the window is opaque. A batch wholly off the target captures nothing.

**Opaque quads.** The opaque pass draws ahead of every batch, so an opaque quad painted over glass would be in the
back buffer when the glass copies it, and bleed into the blur. `backdrop_plan::opaque_quad_limit` stops the pass at
the first backdrop batch (`GlobalParams.opaque_quad_limit`); later opaque quads draw in their own batch. Depth needs
nothing more: the depth buffer stays bound across the copy, and the pyramid passes bind none.

## The shader

`material.hlsl` is included at the end of `shaders.hlsl`, so it shares its structs, helpers and registers, and
build.rs compiles two more modules, `backdrop_material` and `backdrop_pyramid`, SM 4.1 like the rest (fxc in
release builds, `D3DCompileFromFile` in debug). Its maths is 0151's `shaders_material.wgsl` line for line: lengths
in device pixels, grain from the pcg2d integer hash, `luminosity` moving the colour's Rec. 709 luma toward the tint's.

| Tier | Draws |
|---|---|
| Full | per-corner rounded box and normal, bezel height profile (circular arc ↔ squircle by `soft`), Snell at two faces and the air gap, dispersion, frost, grain, saturation, luminosity, milk, stain, dark rim, rim light |
| Blur | frost, grain, saturation, luminosity, milk, stain |

## GPU tier

`D3D11Renderer::gpu_tier` (`gpui_renderer_d3d11`), read by the window's `PlatformWindow::gpu_tier` every frame: `High` on a hardware
adapter at feature level 11_0 and up, `Low` on WARP and at feature level 10_1 (`backdrop_plan::gpu_tier`, one row
per input pair). An adapter is software when DXGI flags it, or when its ids are a row of `SOFTWARE_ADAPTERS`
(`backdrop_plan::software_adapter`): CI's runners render with WARP as "Microsoft Basic Render Driver" (vendor
`0x1414`, device `0x8C`), which DXGI enumerates without the flag, so a window there reports `Low` and draws the Blur
tier.

## Acrylic as a parameter row

The Windows 11 acrylic recipe (microsoft-ui-xaml `AcrylicBrush`, MIT, [ledger](../third_party/winui/PORTED.md)) is a
row of the same material: `frosted(30.)` (its blur radius), `luminosity` = TintLuminosityOpacity, `milk` = the
effective TintOpacity, `tint` = TintColor, `fallback` = FallbackColor. Its 2 % noise texture has no field; `grain`
jitters the blur instead. The in-app default (light: #FCFCFC, opacity 0, luminosity 0.85) is a test row.

## Tests

- Any host: `backdrop_plan.rs`'s rows through [patch-test.sh](../scripts/patch-test.sh)'s `d3d11-pure` crate.
- Windows: `directx_backdrop/tests.rs`, drawn by the real renderer into an offscreen composition swap chain on the
  first adapter: every golden row, the acrylic row, pyramid reuse, an off-screen batch taking no pyramid slot, and `gpu_time_per_frame_and_per_element` (GPU
  time from timestamp queries at 0, 1 and 10 panels, every frame recaptured or reused). CI's windows row runs them
  ([ci.md](ci.md)) after copying `goldens/` to `build/goldens`, then
  [windows-backdrop-check.sh](../scripts/windows-backdrop-check.sh): glass panels in a window
  ([backdrop-demo.rs](../scripts/backdrop-demo.rs)), screenshot through touch-inject (artifact `backdrop-windows`).

```sh
cp -r goldens build/goldens
cargo test --manifest-path build/parallax-gpui/Cargo.toml -p parallax-gpui-d3d11 --features test-support \
  --lib directx_backdrop --target-dir target/parallax-gpui -- --nocapture --test-threads=1
```

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
