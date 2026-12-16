# 3D: the checks

Part of [plugin-3d.md](plugin-3d.md). [plugins/3d/example](../plugins/3d/example/src/lib.rs) draws the built-in
`LitCube` in a 640×400 `Viewport3d` with an opaque div over its top-left corner, and logs once a second
`3d: gpui frames/s N, 3d frames/s M, presented T`, and once at startup the geometry the checks read
(`3d: geometry viewport 640x400 narrowest 400 cover 2050d0 gap c000c0`); the plugin logs each surface size at debug
level (`3d: surface WxH`). `--animate` (web: `?animate`, Android: `--ez animate true`) swings its width between 0.625 and
1 of itself every frame; `--seconds N` quits.

```sh
cd plugins/3d/example && cargo parallax run          # desktop; also run android, run web, run ios
scripts/3d-checks.sh wayland [scale...]              # headless GNOME Shell, lavapipe (default scales 1 and 1.25)
scripts/3d-checks.sh web                             # Chromium: WebGL2, then WebGPU (SwiftShader Vulkan)
```

[3d-checks.sh](../scripts/3d-checks.sh) runs the Wayland session the way
[wayland-native-view-checks.sh](native-view-wayland-checks.md) does; its `web` mode builds with this workspace's
cargo-parallax and runs [3d-web-check.mjs](../scripts/3d-web-check.mjs) over the DevTools Protocol. Screenshots are
read with [pixels.py](../scripts/pixels.py); logs and shots land in `target/3d-checks/`.

| Check | How |
|---|---|
| The geometry | the example's `3d: geometry` line, which every size and colour below comes from |
| An adapter | `3d: drawing with` logged, with its backend |
| The surface follows the element | `3d: surface 640x400` (800x500 at scale 1.25) |
| The 3D shows at its element's size | the bbox of the clear colour (`597c95`: wgpu's cube example's 0.1, 0.2, 0.3 through an sRGB view), the div and the gap colour is 640×400 logical |
| No gap | no gap colour (`c000c0`, the view's background) inside it, past a one-pixel ring at a fractional scale |
| The cube is drawn | at least 5 % of the viewport is neither clear colour nor div |
| GPUI draws over the 3D | the div's colour over 1000 pixels |
| The cube turns | over 500 pixels change between two shots 0.5 s apart |
| Paced with GPUI | seconds 4–10: 3D frames/s within 2 of GPUI's; Wayland also at least 20 (the web's floor was removed, [known-flaky.md](known-flaky.md#removed-checks)) |
| Resize in step | `--animate`: 20 or more surface sizes; six shots, each 400 high, 400–640 wide, no gap pixel |
| Clean | no `ERROR`, panic or protocol error logged |

Where `CI` is set, a missing tool or a compositor that does not start fails the run instead of skipping it.

## Results (2026-12-04, after the PR #8 review)

| Target | Run | Result |
|---|---|---|
| Linux Wayland, headless GNOME Shell, lavapipe | `3d-checks.sh wayland` | 12/12 at scale 1 and 1.25; 29–30 3D frames/s (the virtual monitor's pace), each one GPUI frame; 126 and 168 sizes while resizing; present mode Mailbox |
| Web, headless Chromium, WebGL2 | `3d-checks.sh web` | 12/12 |
| Web, headless Chromium, WebGPU (SwiftShader as Chromium's Vulkan, no display) | `3d-checks.sh web` | 12/12 |
| Android emulator API 35 (`-gpu host`) | `cargo parallax build android`, logcat, screencap | GL first (the emulator's backend row), the host GPU through the emulator's GL translator: 55–59 3D frames/s each with a GPUI frame; Home then back: 0 frames while hidden, drawing again after (`SurfaceWatch`: a new `Surface`); `--ez animate true`: resizes in step, 32–56 frames/s. GL views no sRGB, so the clear colour is linear (darker) |
| iOS simulator (Mac) | `cargo parallax run ios`, simulator screenshot | Metal, "Apple iOS simulator GPU", 61–63 3D frames/s each with a GPUI frame, cube drawn under the div, no tearing (Mailbox; Immediate tore) |
| macOS | `cargo clippy -D warnings` for `aarch64-apple-darwin` on the Mac | clean; the runtime run is an owner check (needs a logged-in GUI session) |
| Windows | `cargo clippy --target x86_64-pc-windows-msvc` on Linux (CI: `plugins-windows-build`) | clean; the runtime run is an owner check |

WebGPU's row runs Chromium with `--enable-features=Vulkan --use-vulkan=swiftshader --use-angle=swiftshader
--enable-unsafe-swiftshader`. A CI runner has no display or GPU: `--use-angle=gl` (fine on a desktop,
[web-webgpu.md](web-webgpu.md)) fails there ("ANGLE Display::initialize error 12289: Could not open the default X
display", the GPU process exits), and ANGLE's SwiftShader alone gives WebGPU an adapter but no canvas swap chain
("Could not find SharedImageBackingFactory … WebgpuSwapChainTexture"), so both devices are lost.

CI: `plugin 3d` (clippy, tests, Android clippy, wasm check), the device jobs `parallax-3d-linux` and
`parallax-3d-web`, and the build jobs `plugins-windows-build` and `plugins-apple-build` ([ci.md](ci.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
