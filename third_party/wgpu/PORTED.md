# Code ported from wgpu

wgpu ([gfx-rs/wgpu](https://github.com/gfx-rs/wgpu)) is `MIT OR Apache-2.0` (see `LICENSE-APACHE` and `LICENSE-MIT`
here, wgpu-hal's licence files). Parallax uses it under Apache-2.0, the fork crates' own licence, so their licence
expression is unchanged; the credit is in `NOTICE`. Every file that ports wgpu code gets one row (AGENTS.md porting
rules 3, 4 and 10 apply as for Flutter). Pinned: wgpu-hal `30.0.2` from crates.io, the wgpu version the fork's
`gpui_wgpu` builds on; parallax-3d's examples port from the `v30.0.0` tag (commit `10239959d28d4283d89fd2fb0b04475881ba3f4f`)
of the same line, under Apache-2.0 too (credit in `NOTICE`).

Sync rule: when the fork moves to a new wgpu, diff the source paths below between the two versions and port the fixes.

| wgpu path | Version | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `wgpu-hal/src/auxil/dxgi/hdr.rs` | wgpu-hal `30.0.2` | `patches/0163-hdr-d3d11.patch` (`gpui_platform_windows/src/directx_renderer/hdr_display.rs`) | port | `classify_gamut` and the chromaticity, gamut, `bits_per_color`, min and full-frame nits of `display_hdr_info_from_desc1` (Parallax reads only HDR on/off, peak nits and SDR white, into `hdr_plan::DisplayLevels`); `DxgiHdrSource`'s cached factory and its `Mutex` (the renderer's factory is used while `IsCurrent`, a fresh one otherwise). Kept as is: the adapter and output walk, `sdr_white_nits_for_monitor` |
| `wgpu-hal/src/vulkan/device.rs` | wgpu-hal `30.0.2` | `patches/0214-live-images.patch` (`gpui_renderer_wgpu/src/wgpu_renderer/live_image/dmabuf.rs`, `import_plane`) | port | `texture_from_dmabuf_fd`, `import_dmabuf_memory` and the image creation they share: every dimension, usage and view format but a sampled 2D image's. Changed: a plane's offset goes into the memory binding and the memory is the whole buffer (NVIDIA's driver reads elsewhere with the offset in the image's layout); the layout must be one the driver lists |
| `examples/features/src/shadow/mod.rs` | `v30.0.0` (`1023995`) | `plugins/3d/src/cube.rs` | port | the plane, the shadow pass and its depth array, sampler and light projections, `MAX_LIGHTS`, per-entity dynamic offsets, the storage-buffer light path, the examples' framework. Kept: the cube's vertices and normals, the two lights, the depth texture and forward pipeline. Changed: one entity, turned by animation time about two axes (shadow turns a fixed angle per frame about x) |
| `examples/features/src/shadow/shader.wgsl` | `v30.0.0` (`1023995`) | `plugins/3d/src/cube.wgsl` | port | `vs_bake`, `fetch_shadow`, `fs_main_without_storage`, the light arrays; globals, entity and two lights in one uniform block. Kept: `vs_main` and `fs_main`'s Lambert loop and ambient |
| `examples/features/src/cube/mod.rs` | `v30.0.0` (`1023995`) | `plugins/3d/src/cube.rs` (`generate_matrix`, `CLEAR`) | port | its texture, Mandelbrot texels, wire pipeline, vertices (shadow's are used); kept: the camera matrix and clear colour |
