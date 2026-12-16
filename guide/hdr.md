# HDR

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** modern screens can shine brighter than the white of a page. Parallax lets a photo, a glow or a button use
that light, and tones it down gracefully on screens that can't.

## The story

Photograph a candle and look at it on an ordinary app. The flame is white and the page behind it is white, the very
same white. Yet a flame should *glow*. Phones and good monitors have had the light to show that for years; apps mostly
can't reach it, because they paint with "0 to 100 % white" and nothing above.

Turn HDR on for a window and 100 % is no longer the end. Paper stays paper-white, so text doesn't hurt, and the sun in
a holiday photo is really bright. Used sparingly it feels like a lamp behind the glass: a celebration, a light on a
record button.

## Turn it on

A window opts in; ordinary (SDR) stays the default.

```rust
let options = WindowOptions { dynamic_range: DynamicRange::High, ..Default::default() };
let headroom = window.hdr_headroom();   // 1.0 on an SDR window or display
```

```rust demo=hdr
fn demo_hdr(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::{solid_background, white}, prelude::*};
    div().size(px(96.)).bg(solid_background(white()).brightness(2.0))
}
```

`Background::brightness(2.0)` is twice white's luminance (linear light). An SDR window clamps at white.

| Backend | `High` window |
|---|---|
| Metal (macOS, iOS) | `RGBA16Float`, extended sRGB |
| wgpu: Vulkan, Metal, WebGPU | `Rgba16Float`, extended sRGB, or a decode pass |
| Direct3D 11 | scRGB float swap chain |
| GL, WebGL2 | draws as `Standard`, headroom 1.0 |

## HDR images

Nothing to opt into: `img()` detects HDR files by their bytes.

| File | HDR when |
|---|---|
| PNG | its `cICP` chunk says PQ, HLG or linear |
| AVIF | its colour says PQ, HLG or linear |
| JPEG | it carries an Ultra HDR gain map |
| OpenEXR, Radiance HDR | always |

On an SDR window highlights roll off onto white. Your own pixels: `HdrImage::from_linear(w, h, &rgba)` and
`RenderImage::from_hdr`.

Reference: [hdr](../docs/hdr.md), [hdr images](../docs/hdr-images.md).

Next: [Motion](motion.md). Up: [Glass](glass.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
