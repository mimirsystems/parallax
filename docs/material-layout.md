# Backdrop materials: what a renderer patch reads

The instance layout and plan a renderer reads to draw backdrop materials. The types are in fork patch
[0150](../patches/0150-backdrop-material-core.patch); how an app uses them, the tier table and the scene order are in
[material.md](material.md). The renderers: [wgpu](material-wgpu.md), [Metal](material-metal.md),
[Direct3D 11](material-directx.md).

## For renderer patches

- `PaintBackdrop` is `repr(C)`, 264 bytes. It holds `order` (u32), then `tier` and `corner_shape` (u16 each), then
  `bounds`, `content_mask` and `corner_radii` (4 × f32 each), then `material`, then `group` (patch 0158: id,
  merge, member, members, bounds). The material is eleven vec4 rows:
  `[bezel curve depth soft] [ior dispersion gap frost] [milk stain saturation luminosity]
  [grain edge shine opacity] tint fallback [glow x y radius intensity] [morph x y width height]
  [morph_radius morph mask_start mask_end] [mask_start x y, mask_end x y] [shadow light_x light_y shape]`
  (patch 0169). Lengths are device pixels. `material::tests` fixes these offsets. Groups, glow, morph and the mask: [material-groups.md](material-groups.md).
- Draw what `gpui::backdrop_plan` plans (patch 0156, [material-cache.md](material-cache.md)): its regions, keys and
  runs, with pyramids from a `PyramidCache`. Report `GpuTier::Low` or `High` from your windows' `gpu_tier()` only once
  `PrimitiveBatch::Backdrops` draws; until then the scene keeps the batch empty.
- `CornerShape` (`Circular`, and `Continuous` from patch 0155: [corner-shapes.md](corner-shapes.md)) shares
  `Quad`'s second word with `BorderStyle`, both `repr(u16)`: shaders mask the border style from the low half and
  the shape from the high half. In `Shadow` it is the low half of the last word, in `PaintBackdrop` the high half of
  the tier word. Instance layouts are unchanged (`the_new_corner_shape_leaves_instance_layouts_unchanged`).
- The test platform records each presented frame's backdrops (`TestWindow::backdrops`) and takes a GPU tier
  (`TestWindow::set_gpu_tier`).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
