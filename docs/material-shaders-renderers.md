# Material shaders on each renderer

How the backends draw the app's material shaders ([material-shaders.md](material-shaders.md)), from fork patch
[0154](../patches/0154-material-shader-hook.patch).

## Per backend

| Backend | Source | Compiled once per | Reads the backdrop from | Rows |
|---|---|---|---|---|
| wgpu (Vulkan, GL, WebGPU, WebGL2) | the joined WGSL | (shader, format, alpha mode), validation error caught | patch 0151's capture step and pyramid | `custom_materials_draw_their_shader_or_their_fallback`, `custom_materials_read_the_backdrop` (lavapipe) |
| Metal | naga `msl-out` (MSL 2.0) | (shader, pixel format), `newLibraryWithSource` | patch 0152's capture and pyramid | `custom_materials_draw_their_shader_or_their_fallback`, `custom_materials_read_the_backdrop` (pixl-mac) |
| Direct3D 11 | naga `hlsl-out` (SM 5.0) | (shader, format), `D3DCompile` at the device's feature level (`vs_5_0`/`ps_5_0`; `vs_4_1`/`ps_4_1` on 10_1, so the fallback still draws there) | patch 0153's capture and pyramid | `custom_materials_draw_on_direct3d` (WARP, CI) |

`MATERIAL_BINDINGS` is the one table of where the module's three resources (uniforms, pyramid, capture rect) sit on
each backend; HLSL's (b4, b5, t8) sit above the registers GPUI's own shaders use. Shaders read the pyramid with
`textureLoad` and filter by hand: naga's HLSL samplers need a sampler heap D3D11 lacks. A batch that reads is a
capture step like a backdrop batch (`backdrop::reads` on wgpu and Metal, `backdrop_plan::reads` on D3D11): it captures only
its reach, builds only the levels its reach needs, stops the opaque prepass, and reuses its pyramid while nothing
behind changed. Custom materials drawn under a later capture feed its reuse hash with their uniforms and shader.

## Cost

Registration (naga parse, validate, translate) and each backend compile happen once. Per frame: one four-vertex draw
per material, uniforms written once into one buffer (wgpu), passed inline (Metal `setFragmentBytes`) or through one
mapped constant buffer (D3D11), and no allocation once warm.

Measured on the wgpu renderer (Vulkan, RTX 5060, headless 1280×800, debug build, wall time per frame with the GPU
waited on, 300 frames; materials 600×120 device px; 2026-12-03):

| Frame | ms | Over its base |
|---|---|---|
| 40 stripes (base) | 0.359 | |
| + 1 ripple | 0.406 | +0.047 |
| + 10 ripples | 0.424 | +0.065 (≈ 0.002 each after the first) |
| + 1 gradient reading a still backdrop (pyramid reused) | 0.435 | +0.076 |
| moving stripes (base) | 0.384 | |
| + 1 gradient reading a moving backdrop (capture, 6 levels, pass split) | 0.749 | +0.365 |
| + 10 gradients in one batch, moving backdrop (one capture) | 0.777 | +0.393 |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
