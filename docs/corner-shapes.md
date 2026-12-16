# Corner shapes

`CornerShape` says how an element's rounded corners curve. Fork patch 0150 added it with `Circular` only; patch
[0155](../patches/0155-continuous-corners.patch) adds `Continuous` and draws it on every renderer.

```rust
div().rounded(px(16.)).corner_shape(CornerShape::Continuous).bg(white()).shadow_md()
```

The element's fill, border, box shadows and backdrop material (built-in or custom) all take the shape.

## The two shapes

| Shape | Each corner | Reaches along each edge |
|---|---|---|
| `Circular` | a quarter circle of the radius (CSS `border-radius`) | the radius |
| `Continuous` | a quarter of the superellipse \|x\|^4 + \|y\|^4 = a^4 (iOS's continuous corner) | a = 1.528665 × the radius, at most half the shorter side |

- The exponent 4 is the squircle profile of the owner's glass shader (private) @ 8bba8d9
  ([ledger](../third_party/owner-glass/PORTED.md)). 1.528665 is where UIKit's continuous rounded rectangle starts to
  turn (PaintCode's published measurement of `UIBezierPath(roundedRect:cornerRadius:)`).
- The curve's curvature is zero where it meets an edge, so the edge flows into the corner with no seam. At 45° it sits
  slightly outside the circular corner of the same radius.
- A capsule (radius half the height) with continuous corners has superellipse ends, squarer than a circle's.

## How the shaders draw it

One set of helpers per shader language, beside `quad_sdf_impl` (WGSL `shaders.wgsl`, MSL `shaders.metal`, HLSL
`shaders.hlsl`): `corner_extent` (the radius to the reach), `quarter_superellipse_sdf` and `corner_sdf` (either
shape). The distance is first order: the implicit function over its gradient's length. It is exact on the edge and
close across the pixel or two an antialiased edge or a border reads.

- Quads: an uneven border's inner edge is the superellipse of the inner radii. A dashed border spaces its corner
  dashes as a circular arc of the corner's reach.
- Blurred shadows: Raph Levien's approximation with the reach as the radius and the exponent max(Levien's,
  2 + 2 (reach / r0)^2): 4 unblurred, Levien's once the blur outgrows the corner. Against a numerically blurred
  continuous corner the alpha is within 0.04 (circular: 0.02); 0.09 where the reach is clamped.
- Backdrop materials: the rounded box and its normal, the superellipse's gradient q^3.
- Material shaders: `MaterialUniforms.viewport.w` is the shape (0 circular, 1 continuous) and the stage picks the
  distance by it. The prelude adds `sd_continuous_rect(p, half_size, radius)` beside `sd_rounded_rect`
  ([material-shaders.md](material-shaders.md)).

Where the shape travels in the instance data is in [material-layout.md](material-layout.md#for-renderer-patches).

## Cost

GPU time per 1080p frame (`backdrop_frame_times`, [material-wgpu.md](material-wgpu.md#numbers)): 40 quads of
300 × 220 with radius 60, a border and a blurred shadow each, and 10 glass panes.

| Adapter | 40 quads + shadows, circular / continuous | 10 panes reusing, circular / continuous |
|---|---|---|
| NVIDIA RTX 5060, Vulkan | 0.180 / 0.176 ms | 0.144 / 0.142 ms |
| lavapipe (CPU), Vulkan, two runs | 20.6 / 17.8 and 19.6 / 20.6 ms | 16.9 / 19.7 and 22.2 / 22.2 ms |

Equal within noise on the GPU. On lavapipe the same row moves by up to 70% between runs (no glass: 1.6 and 2.7 ms),
more than any difference between the shapes.

## Tests

Golden rows ([material-goldens.md](material-goldens.md)): `continuous-glass`, `continuous-quad` (an even and an
uneven border), `continuous-shadow` (blurred, sharp and inset). `material_shader::tests::the_uniforms_carry_the_corner_shape`.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
