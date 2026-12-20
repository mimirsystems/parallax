# cargo parallax shot and record

See the running app without a display or a person: `shot` writes a PNG of it, `record` a strip of frames or a video
of an animation. For agents checking their work and for docs. Code: [shot.rs](../crates/cli/src/shot.rs). Linux
only so far (table at the end).

```sh
cargo parallax shot                                  # target/parallax/shot/<package>/shot.png
cargo parallax shot --out home.png --crop 0,0,400,300 -- --some-app-arg
cargo parallax record --duration 1500 --fps 20 --out open.mp4
```

| Flag | Command | Meaning |
|---|---|---|
| `--out <path>` | both | `shot`: the PNG. `record`: a directory for `frame-NNNN.png`, or a `.mp4`, `.webm` or `.gif` (ffmpeg; the frames stay in `target/parallax/shot/<package>/frames/`) |
| `--wait <ms>` | shot | Fixed wait after the first frame; default: until two screenshots 250 ms apart are equal (10 s at most) |
| `--frames <n>` / `--duration <ms>` | record | How many frames (default 30), or a time at `--fps` |
| `--fps <n>` | record | Frames per second asked for (default 10); the achieved rate is printed |
| `--crop x,y,w,h` | both | Cut to this rectangle, in logical px (times the scale); it must lie inside the output (`ShotCrop`) |
| `--weston <dir>` | both | The Weston build, over `[shot] weston` |
| `--size <w>x<h>` | both | The output in logical px, over `[shot] size` (shots of one app at several sizes, `--size 390x844`) |
| `--scale <n>` | both | The output scale, a whole number (no 1.25), over `[shot] scale` |
| `--release` | both | Release build |
| `--help`, `-h` | both | Prints the usage text and exits 0 |

## How it works

1. `cargo build --bin` of the app crate, as `run linux` does. (Building Weston first: `build-weston.sh` checks its dependencies with `pkg-config` and prints each missing one with its Fedora and Debian package, `libinput-devel` / `libinput-dev` say.)
2. Weston from a [build-weston.sh](../scripts/build-weston.sh) build starts headless (pixman renderer, kiosk shell,
   so the app's one window fills the output) in its own `XDG_RUNTIME_DIR` (`$TMPDIR/parallax-shot-<package>-<pid>`,
   mode 0700): one per run, so concurrent shots of one package (agents in separate worktrees) never share a socket. Its modules are named through Weston's own `WESTON_MODULE_MAP`, so Weston is our child, not `meson
   devenv`'s. Weston's test plugin gives the headless backend a seat: GPUI's Wayland client stops without a
   `wl_seat`, and distributions never package that plugin, which is why a packaged `weston` is not enough.
3. The app starts with that runtime directory and socket and no `DISPLAY`, so it can never open on the desktop.
   `XCURSOR_PATH` names an empty directory: GPUI finds no cursor theme, sets no cursor, and none shows in shots.
4. Weston's `weston-screenshooter` (allowed by `--debug`) takes every screenshot, the first before the app starts:
   the empty output. The first screenshot unlike it is the app's first frame, even one flat colour; `shot` then
   waits, `record` starts its frame clock. An app still running whose output matches the empty one (black) after
   30 s is taken as drawn, with a warning; one that exits first fails with its log.
5. Every exit path kills the app and Weston by pid and removes the runtime directory. Both children also carry
   Linux's `PR_SET_PDEATHSIG` (SIGKILL), so Ctrl-C or a kill of `cargo parallax` takes them down too; the runtime
   directory such a run leaves is removed by the package's next run, which clears every one whose pid is gone. Logs: `weston.log` and `app.log` in
   `target/parallax/shot/<package>/`.

The app needs no code and no debug hook. The trade-offs of capturing from outside:

- **Wall-clock frames.** Each screenshot is a process run (about 50 ms at 800 × 600), so `record` reaches about
  18 fps there, and frames land where the app happens to be. Frame-exact strips need the app to render on a virtual
  clock (Rune's offscreen runner does this in-process); that is a facade hook, not built.
- **No element lookup yet.** `--crop` takes a rectangle. Cropping to an element by id needs its bounds: the AccessKit
  tree over AT-SPI ([a11y-checks.md](a11y-checks.md) reads it) or GPUI's inspector bounds; not built.
- **Software rendering, Solid tier.** Shots use Weston's pixman renderer, so they never show glass: materials draw their Solid tier. The pixman Weston offers a hardware Vulkan adapter no surface format, so wgpu picks
  llvmpipe (Vulkan, a CPU adapter): GPU tier none, and glass and blur draw their solid fallback colour (`app.log`
  names the adapter under `RUST_LOG=gpui_renderer_wgpu=info`; [glass.md](../guide/glass.md), "It degrades").

## parallax.toml

| Key | Default | Meaning |
|---|---|---|
| `shot.weston` | none: shot asks for one | Weston build directory (what `scripts/build-weston.sh` prints), relative to `parallax.toml`. Per developer, like `ios.team` |
| `shot.size` | `[800, 600]` | The output in logical px; the window fills it |
| `shot.scale` | `1` | The output scale, a whole number: Weston's output scale is an integer (`wl_output.scale`; the build passes `--scale`), so a fraction such as `1.25` is refused with `ShotScale`. To see a fractional scale, run the app on a real display |

## Other targets

| Target | Capture tool already used in the repo | Left to do |
|---|---|---|
| Android emulator | `adb exec-out screencap` ([record-traces.sh](../scripts/record-traces.sh)) | Install and launch as `run android`, then screencap; `screenrecord` for video |
| iOS simulator | `xcrun simctl io <sim> screenshot` (record-traces.sh) | The same after `run ios`; `simctl io recordVideo` |
| Web | CDP `Page.captureScreenshot` ([cdp-touch.mjs](../scripts/cdp-touch.mjs)) | Headless Chromium on `run web`'s server |
| macOS | GPUI's `Window::render_to_image` (Metal) is behind `test-support`; `screencapture -l <window id>` | Pick one; `screencapture` needs the Screen Recording permission |
| Windows | GPUI's `render_to_image` (DirectX), test-support only | A capture hook or Windows.Graphics.Capture |
| Linux X11 | Weston's Xwayland (record-traces.sh's x11 harness) | A `--x11` flag |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
