# Motion: the no-idle-frames check

The rule it checks: the motion demo runs on every target with no frames while idle.
[motion-idle-check.sh](../scripts/motion-idle-check.sh) `<target> [args]` runs [examples/motion](examples-motion.md),
whose window opens playing an animation, and passes only when the demo's idle meter logs
`motion: idle frames 0 over 2000 ms` after it settled, and `motion: idle window starts, F frames so far` shows F > 1
(the animation itself was drawn, so the counter works). The last measurement counts. When the app logs
`reduce_motion: true` (the Android host's `accessibility display settings` line; CI's emulator runs with animations
off, so the OS asks for reduced motion and the curves snap) only the idle half is judged.

| Target | How it runs | Also counted outside the app |
|---|---|---|
| `wayland` | [linux-run-check.sh](../scripts/linux-run-check.sh) in a private headless GNOME Shell | the app's `wl_surface` commits between the two lines (`WAYLAND_DEBUG=client`, in order with the app's log): 0 |
| `x11` | `linux-run-check.sh --x11`: the same Shell, the app on its Xwayland (`DISPLAY` and cookie from mutter) | — |
| `macos`, `windows` | [run-check.sh](../scripts/run-check.sh) `cargo parallax run <target>` | — |
| `ios <udid>` | run-check.sh `cargo parallax run ios --simulator <udid>` | — |
| `android [<serial>]` | `cargo parallax run android`, then logcat polled for 120 s | — |
| `web <url> <chromium>` | [motion-idle-check.mjs](../scripts/motion-idle-check.mjs) loads a served demo in a fresh headless Chromium (CDP) | the page's `requestAnimationFrame` callbacks between the two lines, marked when the app logs them: 0 |

gpui_platform_web draws only in a rAF callback and asks for one only when it has work, so 0 callbacks means the page cost the
browser nothing while idle. Wayland's commits catch a frame presented without a draw, which the in-app counter
misses ([examples-motion.md](examples-motion.md#the-idle-meter)).

## CI

The essentials tier's jobs ([ci-tiers.md](ci-tiers.md)) run it first, against a cached fork build:
`essentials-linux` (`wayland`, then `x11`, in a private headless GNOME Shell), `essentials-macos`, `essentials-windows`,
`essentials-ios` (the job's simulator), `essentials-android` (on android-smoke's cached emulator) and `essentials-web-chromium`
(the demo served on port 8772, then `web http://127.0.0.1:8772/ google-chrome`).
Logs: `target/motion-idle-check/` (Linux: `target/linux-run-check/motion*/`), in each job's artifact.

## Locally

Linux: `scripts/motion-idle-check.sh wayland` (or `x11`), with cargo-parallax on PATH. Web: serve it first, as
essentials-web-chromium does: `scripts/run-check.sh --detach examples/motion "at http://127.0.0.1:8772/ " -- cargo parallax run web
--port 8772`, then `scripts/motion-idle-check.sh web http://127.0.0.1:8772/ chromium-browser`, then stop the server.
Android: one emulator or device, `scripts/motion-idle-check.sh android [<serial>]`.

## Results

Measured on 2026-12-01 (batch 1, the demo on GPUI's own animation element and spring). Local: Linux headless GNOME
Shell (NVIDIA), headless Chromium, the API 33 emulator, an iPhone simulator (iOS 26.5) on the owner's Mac. CI: run
[46792452428](https://github.com/xuckless/parallax/actions/runs/46792452428).

| Target | Idle frames (local, CI) | Frames before: the animation (local, CI) | Outside the app |
|---|---|---|---|
| Wayland | 0, 0 | 31, 23 | 0 commits (31 in all locally: one per frame) |
| X11 (Xwayland) | 0, 0 | 32, 26 | — |
| Web (headless Chromium) | 0, 0 | 27, 26 | 0 rAF callbacks (50 and 48 before) |
| Android (emulator: API 33 local, API 35 CI) | 0, 0 | 51, 2 | SurfaceFlinger `--latency` locally: 50 buffers, none after the animation |
| iOS simulator | 0, 0 | 56, 59 | — |
| macOS | —, 0 | —, 3 | — |
| Windows | —, 0 | —, 2 | — |

Few frames before on CI's Android (lavapipe), macOS and Windows runners: their first frames are slow or their windows
not shown, so batch 1's 1 s animation ended within a frame or two. Since the merge the curves cross in 4 s (and
the meter settles 6 s), so those runners draw more of it; local reruns after the merge: Wayland 108, X11 121, web
116 (227 rAF callbacks), Android (API 33 emulator) 222 frames before, 0 while idle on each.
Launched over ssh on the owner's Mac, the macOS app never logs its window opening (no window server session), so macOS
has no local row.

hello, before any of this (the reproduction): on Wayland it commits 3 times while opening and then nothing for 18 s;
on the web its page runs 2 rAF callbacks while loading and none over the next 3 s. Upstream GPUI already idles at 0
frames; the check keeps it so.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
