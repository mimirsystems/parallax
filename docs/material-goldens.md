# Backdrop material goldens

One golden set holds every renderer's backdrop materials to the same picture: wgpu (patch
[0151](../patches/0151-wgpu-backdrop-material.patch)), Metal (0152) and Direct3D 11 (0153). The images are
[`goldens/material/`](../goldens/material/), rendered by wgpu.

## What a row is

`gpui::material_goldens` (GPUI test-support, added by patch 0151) holds the scenes and the comparison, so every
backend draws the same rows the same way:

- `golden_rows()`: (name, scene), 160 × 120 device pixels (`GOLDEN_SIZE`). Every scene is one picture (stripes, a
  black bar, two discs) with one 100 × 70 pane over it: `frost`, `clear`, `bend`, `rim`, `grain`, `saturation`,
  `luminosity`, `milk-stain`, `glass`, `glass-blur-tier`, `corners` (per-corner radii) and `opaque-above` (an opaque
  quad painted over the pane). The continuous corner rows (patch 0155, [corner-shapes.md](corner-shapes.md)) are
  `continuous-glass` (the glass pane), and over the same picture without a pane `continuous-quad` (fills with an
  even and an uneven border) and `continuous-shadow` (blurred, sharp and inset shadows). Patch 0158 adds `glow`,
  `glow-blur-tier`, `mask`, `morph-0`, `morph-half`, `morph-1` and `group-merge` (two panes of one group, 8 px
  apart, merging: the one row with two backdrops).
- `check_golden(dir, name, image)`: passes when the mean CIE76 ΔE is at most 1 (`MAX_MEAN_DELTA_E`) and no pixel
  is past 3 (`MAX_PIXEL_DELTA_E`). CIE76 is stricter than ΔE2000. Measured: lavapipe against the NVIDIA render the
  set was made on, mean ΔE 0.16–0.29, max 1.73.
- A missing golden is written from the render and the row fails, so a new row is looked at before it is committed.

## Running them

- wgpu: `scripts/patch-test.sh backdrop` (it links `goldens/` beside the scratch crates). CI runs it on lavapipe;
  each golden scene sets its backdrops' tier itself, so lavapipe's own (Solid) GPU tier does not reach them.
- Metal and Direct3D 11: the backend's headless render (`render_scene_to_image`) of each `golden_rows()` scene,
  checked with `check_golden` against the same directory.

## Adding or changing a row

Add the row to `golden_rows()` in the patch that adds the feature, run the wgpu rows, look at the new image, commit
it. A change that moves an existing image needs its reason in the commit; the other backends follow it.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
