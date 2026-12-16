# Affine paint transforms and CSS transforms (patches 0176–0178)

Patch [0176](../patches/0176-affine-paint-transform.patch) extends the paint transforms of
[0098](motion-layout-hooks.md#paint-transforms-0098) from uniform scale plus translation to any 2D affine transform
(rotation, skew, non-uniform scale, mirroring), and gives every `Styled` element CSS's `transform`. Row:
[patch-list-motion.md](patch-list-motion.md).

## The element API

`StyledTransform` (in GPUI's prelude, so `parallax::prelude::*` brings it) adds Tailwind-named methods to every
`Styled` element. A fraction is of the element's own size, as in CSS.

| Tailwind / CSS | Parallax |
|---|---|
| `rotate-12`, `rotate(12deg)` | `.rotate(degrees(12.))` (or `radians(..)`, a `Percentage` of a turn) |
| `scale-95`, `scale-x-110`, `scale-y-90`, `scale(1.1, .9)` | `.scale(0.95)`, `.scale_x(1.1)`, `.scale_y(0.9)`, `.scale_xy(1.1, 0.9)`; `-1` mirrors, `0` hides |
| `skew-x-4`, `skewY(..)` | `.skew_x(degrees(4.))`, `.skew_y(..)` |
| `translate-x-4`, `translate-y-1/2` | `.translate_x(px(16.))`, `.translate_y(relative(0.5))` |
| `origin-top-left`, `transform-origin` | `.transform_origin(relative(0.), relative(0.))` (default: the centre) |

The parts live in `Style::transform` (`StyleTransform`, `style_transform.rs` in [0177](../patches/0177-styled-css-transform.patch)) and
compose in Tailwind's fixed order, `translate rotate skewX skewY scaleX scaleY` around the origin, so a
`.hover(|s| s.rotate(..))` changes the rotation and keeps the rest. Another order (CSS `rotate() scale() skewX()`)
is one nested element per step. Layout never moves. `Window::with_paint_transformation(matrix, f)` takes any
`TransformationMatrix` in logical pixels; `with_paint_transform(PaintTransform)` still works and converts.

## How each renderer draws it

The composed transform picks one of two paths, once, as an explicit `Mapping` in
`window/paint_transform.rs`:

- **Uniform** (a positive uniform scale and a translation): 0098's CPU mapping, unchanged. Renderers see ordinary
  axis-aligned primitives, so zooms and page transitions keep the opaque prepass and the shaders' fast paths.
- **Matrix** (anything else): quads, shadows, underlines and polychrome sprites keep their own geometry and carry a
  `transformation: TransformationMatrix` (the matrix sprites already had, now on these four); monochrome and
  subpixel sprites compose it into their own. Paths are mapped point by point and re-split into monotone curves
  before binning, so the path shaders are unchanged. Surfaces, native views, backdrops and custom materials take
  the bounding box of their transformed bounds (not rotated).

Every renderer does the same in its shaders (`place_vertex`, `outside_mask`): wgpu's WGSL (Linux, Android, web,
storage and WebGL2 transports), Metal (macOS, iOS) and D3D11's HLSL (Windows). A unit matrix keeps the old path
exactly (geometry clipped to the mask, SDFs at the fragment position). Otherwise the vertex shader grows each side by
half a local pixel plus one device pixel across it and moves the corners; the fragment shader measures its SDF at the
interpolated local position, so rounded corners, borders, dashes, blur and gradients follow the rotation, and drops
fragments outside the device-space mask. Such quads skip the opaque prepass and the simple fast path, and are drawn
whole rather than split into interior and border strips. Sprites sample their atlas tile clamped to its texel
centres, so stretched glyphs don't pick up their neighbours.

Cost: the four records grow by the 24-byte matrix (quads also by 8 bytes of padding, to a whole WebGL texel):
quads 160 → 192 bytes, shadows 112 → 136, underlines 64 → 88, polychrome sprites 96 → 120; one unit-matrix test per
vertex and fragment.

## Clipping and hit testing

- **Clips**: the clips around a transformed subtree stay exact. A clip inside it (an `overflow_hidden` rotated
  card) clips to the bounding box of its transformed rectangle, not to the rotated rectangle itself.
- **Hitboxes** ([0178](../patches/0178-transform-hit-testing.patch)) follow the CSS transform, as in CSS: `with_element_transformation` (what `Styled` uses) records the
  inverse of the enclosing element transforms on each hitbox (`HitSpace`), and the hit test maps the mouse into the
  hitbox's space. Its clips are tested there too, an enclosing clip as its bounding box. `with_paint_transform` and
  `with_paint_transformation` keep 0098's rule: hitboxes stay on the layout box.
- A transform set only by a hover style moves paint, not the hitbox (prepaint has no hover state), which also
  avoids CSS's hover flicker. Direct `bounds.contains(mouse)` checks, tooltips' source bounds, recorded bounds and
  the accessibility tree keep layout bounds.

## Limits

Glyphs and images keep their untransformed raster (soft when scaled up); subpixel text under rotation keeps its
horizontal subpixel order. The antialiased edge ramps over one local pixel: sharper
under a strong down-scale, softer under an up-scale (never cut: the grown fringe covers it).

Checks run for these patches: `cargo check` of the fork crates on Linux and for `wasm32-unknown-unknown`, every WGSL
shader set validated with naga, the Metal shaders compiled on macOS and the iOS simulator. The HLSL is not compiled
on Linux (no `fxc`); a Windows build and on-screen runs are owed.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
