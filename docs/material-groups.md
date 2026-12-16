# Backdrop groups, glow, morph and the blur mask

Glass that merges with its neighbours, lights from within where it is pressed, grows out of another shape and fades
out under a bar. Fork patch [0158](../patches/0158-backdrop-groups-glow-mask.patch), on all three renderers, ported
from the owner's glass shader (private) @ 8bba8d9 ([ledger](../third_party/owner-glass/PORTED.md)): its `field`
(smooth union of panes), its tap pulse and held-touch light, and its `uMorph`. The material itself is in
[material.md](material.md).

## Groups

```rust
div().backdrop_group(px(12.)).child(button_a).child(button_b)   // children with .backdrop(..)
```

- `Styled::backdrop_group(merge)` (or `Window::with_backdrop_group(bounds, Some(merge), f)` in a custom element)
  puts every backdrop its children paint in one `BackdropGroup`. Members closer than about `merge` flow together:
  one surface, one finish (distances, gradients and materials are blended by the same weights). Each member keeps
  its own corner radii and shape ([corner-shapes.md](corner-shapes.md)).
- **Order:** every member takes the draw order its first member took over the whole group element's bounds. So the
  group is one batch (one capture of its reach, one pyramid, one instanced draw), and it is drawn beneath whatever
  the group's children paint after its first member: labels, icons, and also a later member's box shadow. Give the
  group, not its members, a shadow. Rows: `scene::tests::backdrops_are_drawn_where_they_were_painted`.
- **Drawing:** each member's instance covers its shape grown by `merge × ln n` (n members: how far their union can
  bulge past the nearest; the capture reads `3 × merge`, `BackdropGroup::bulge`) and draws only the pixels it is
  nearest, so every pixel is drawn once. At most 16 members merge
  (`MAX_GROUP_MEMBERS`); a longer run merges in runs of 16. The scene numbers members when the frame is finished
  (`number_group_members`, rows `group_members_are_numbered_in_runs`).
- Members stay inside the group element: the order is reserved over its bounds.

## Glow, morph, mask

All are `BackdropMaterial` fields (logical pixels from the element's top-left corner), lerped by parallax-motion, so
a widget's motion drives them.

| Field(s) | Helper | What |
|---|---|---|
| `glow_x/y`, `glow_radius`, `glow` | `glow_at(point, radius, intensity)` | light blooming from a press point, brightest at the rim (0.2 + 0.75 × rim); in a group it lights the whole surface |
| `morph_x/y/width/height`, `morph_radius`, `morph` | `morph_from(rect, radius, progress)` | the shape at `progress` from that rect (0) to the element's bounds and radii (1, the default) |
| `mask_start/end`, `mask_start_x/y`, `mask_end_x/y` | `mask(start, end, start_alpha, end_alpha)` | how much of the material shows along a linear gradient; frost shrinks with it (a progressive blur) |

The source's light curves, for the widget that drives `glow` (age in seconds):

| Light | Radius | Intensity |
|---|---|---|
| tap (`pulse`) | 46 + 520 × age | strength × e^(−3.4 × age) × smoothstep(0, 0.05, age), strength 0.5–1.8 |
| held touch | from 34, +520 per second while held, at most 900 | eases to 1 at rate 22/s while held, back to 0 at 5.5/s |

Not ported: the held touch's breathing (it needs a frame every frame), the pulse list (one glow per material), the
lamp, layers, drawn shapes.

## Checks

- Golden rows ([material-goldens.md](material-goldens.md)): `glow`, `glow-blur-tier`, `mask`, `morph-0`,
  `morph-half`, `morph-1`, `group-merge`, drawn by wgpu. Metal (pixl-mac, M2 Pro) matches every row: mean ΔE
  0.18–0.23, worst pixel 1.45. Direct3D 11 draws the same rows in CI's windows row.
- GPU time of a group of 4 against 4 separate panes: [material-wgpu.md](material-wgpu.md#numbers).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
