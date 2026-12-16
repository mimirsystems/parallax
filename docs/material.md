# Backdrop materials (core)

Glass and frost that an element draws from what is behind it (CSS `backdrop-filter`). The core types, the tier table
and how the scene orders backdrops are in fork patch [0150](../patches/0150-backdrop-material-core.patch). The
renderers that draw them are separate patches, one per backend; the layout they read is in
[material-layout.md](material-layout.md). Parameter rows are ported from the owner's glass
shader (private) @ 8bba8d9 ([ledger](../third_party/owner-glass/PORTED.md)).

## Using one

```rust
div().rounded(px(16.)).backdrop(BackdropMaterial::glass()).bg(rgba(0xffffff10))
```

- `Styled::backdrop(impl Into<Backdrop>)` sets `Style.backdrop`. `Style::paint` paints it after the drop shadows and
  before the background, which is CSS's order. It takes the element's corner radii and `corner_shape`. Part × state
  styling carries it as it carries any style.
- `BackdropMaterial` is `#[non_exhaustive]`. Build one with a `const fn` constructor: `glass()` (the house finish),
  `clear()` (glass without frost or milk) or `frosted(radius)` (blur only). Change fields with the `const fn` setter of
  the same name. Lengths (`bezel`, `depth`, `gap`, `frost`) are logical pixels. `fallback` is what the Solid tier
  draws. `glass()` has a 0 bezel: a flat sheet with a bright edge, not a lens.
- Patch 0169 adds `shadow` (soft shadow around the edge, 0 = none), `light_x`/`light_y` (where the light comes from,
  per material) and `shape`: `Window::paint_backdrop_shape(bounds, material, shape)` cuts glass from a drawn
  `BackdropShape::from_coverage(w, h, alpha)` signed distance field. Metal and HLSL carry the row but do not read it yet;
  every renderer draws the shadow's edge term, a 1 px contact line `edge` drives, so default glass looks the same.
- `Backdrop::Custom(CustomMaterial)` draws the app's own shader instead ([material-shaders.md](material-shaders.md)).
- `Window::paint_backdrop(bounds, radii, corner_shape, backdrop)` paints one directly. The element's opacity
  multiplies `opacity` and the fallback colour.

## Tiers: one table

`tier(gpu, reduce_transparency, cap, governor)` (`material.rs`) returns the lowest ceiling of these inputs.
`Window::material_tier()` holds it, set at the start of every draw.

| Input | Ceiling |
|---|---|
| `PlatformWindow::gpu_tier()`: `High` (Vulkan, Metal, D3D12, WebGPU, D3D11 FL 11_0+) | Full |
| `GpuTier::Low` (GL, WebGL2, WARP, D3D11 below FL 11_0) | Blur |
| `GpuTier::None` (the default: a renderer that draws no backdrops yet; the test platform; a native software wgpu adapter, not a browser's) | Solid |
| `App::reduce_transparency()` on | Solid |
| `App::set_material_tier_cap(cap)` (default Full) | `cap` |
| `MaterialGovernor::ceiling()`: the window's GPU frames ran over budget ([material-cache.md](material-cache.md)) | one tier down per slow window |
| scene: the backdrop's reach overlaps a native view painted before it, and that view has no picture with a frame ([live-images.md](live-images.md#glass-over-a-native-view)) | Solid |

Add a row for each new input. The table's tests are in `material.rs` (`the_tier_is_the_lowest_ceiling`,
`the_window_draws_backdrops_at_its_tier`, `the_window_steps_its_tier_by_its_gpu_frame_time`).

## In the scene

- A Solid backdrop enters the scene as its fallback `Quad`, with the same bounds, radii and shape. Renderers only
  ever see Blur and Full backdrops, in `Scene::backdrops` and `PrimitiveBatch::Backdrops`.
- A backdrop keeps paint order, like a native view. `insert_layer_in_paint_order` splits a layer around every kind
  in `PrimitiveKind::keeps_paint_order` (one table). The parts are what was painted before it, the backdrop, and
  what was painted after it.
- It is ordered by `reach_bounds()`: its bounds grown by `frost + depth + gap`. So what it reads is drawn first, and
  what is painted after it over that area covers it. `PrimitiveKind::Backdrop` is the last kind, so in a shared
  draw order it is drawn after everything else there.
- Rows: `scene::tests::backdrops_are_drawn_where_they_were_painted` (one row per ordering rule).

## API rule

`Primitive` and `PrimitiveBatch` are now `#[non_exhaustive]`. New `Style` and `Quad` fields make this a Tier B break
in 0.6.0 ([api-stability.md](api-stability.md)). After it, new materials, kinds and tiers are additions.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
