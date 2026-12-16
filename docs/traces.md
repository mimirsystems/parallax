# Touch traces: record and replay

The rule: the same gestures recorded on the Android emulator, a browser
and the iOS simulator replay to the same gestures and scroll everywhere ([AGENTS.md](../AGENTS.md), Decisions
"Gesture parity"). Three parts: hello's trace pad records, [record-traces.sh](../scripts/record-traces.sh) drives
each platform, [trace_replay.rs](../crates/platform/tests/trace_replay.rs) replays.

## The recorder

hello's purple "Record touches" button swaps the window for a trace pad ([lib.rs](../examples/hello/src/lib.rs),
`trace_pad`). It takes every touch raw with `on_touch` (so nothing is turned into taps or scrolls) and logs one line
per `TouchEvent` GPUI receives, in the [trace format](gesture-recognizers.md#trace-format):
`trace: touch(at_ms, id, phase, x, y, device)` (device `Touch` or `Pen`), ms since the pad's first touch by the platform's event time
(`TouchEvent::timestamp`, [touch-time-stamps.md](touch-time-stamps.md)), window logical px, then ` force <f>` when
the touch has one. Mouse presses and moves log `trace: mouse_down(…)` / `trace: mouse_move(…)` (touches never become
mouse events on the pad). Only a relaunch leaves the pad. It logs no text.

## Recording

```sh
scripts/apply-patches.sh
scripts/record-traces.sh web            # or android, ios, wayland, x11, windows; optional gesture names: record-traces.sh ios fling
```

It sets the platform up, finds the button by colour ([locate-colour.py](../scripts/locate-colour.py)), then per row of
its `gestures` table relaunches hello, waits until the button is drawn, taps it, performs the gesture and writes
`crates/platform/tests/traces/<platform>/<gesture>.trace`, only if the pad logged touches (else the old fixture
stays). Gestures are in logical px and ms, the same everywhere.

| Platform | App | Driver | Limits |
|---|---|---|---|
| web | `cargo parallax run web` on 127.0.0.1, headless Chromium (free ports, or `HTTP_PORT` / `CDP_PORT`) | [cdp-touch.mjs](../scripts/cdp-touch.mjs) (on the shared CDP client [cdp.mjs](../scripts/cdp.mjs)): CDP `Input.dispatchTouchEvent`, each stamped when its fingers were there (Node 22, no deps) | headless frames every ~33 ms, so moves are ~33 ms apart |
| ios | hello's desktop bin built for `aarch64-apple-ios-sim` on the owner's Mac, packed with upstream's example `Info.plist` | Meta's [idb](https://github.com/facebook/idb) `ui tap / multi-tap / swipe / pinch` | idb's 150 ms swipe takes ~200 ms |
| android | `cargo parallax run android` on an emulator ([hello-android.sh](../scripts/hello-android.sh), shared with the smoke test) | type-B multi-touch `input_event`s written to the emulator's touchscreen (`/dev/input`, `adb root`), a frame per 16 ms | emulator only; not `adb shell input`, whose swipe sends ~7 moves a millisecond, many with the same time stamp |
| wayland, x11 | hello's desktop bin in Weston's headless backend; x11 through its Xwayland | Weston's test plugin (`weston_test.send_touch`), frames as android's ([traces-desktop.md](traces-desktop.md)) | x11 at scale 1 only |
| windows | hello's desktop bin, kept topmost (CI's `windows-touch` job) | [touch-inject](../crates/touch-inject/src/main.rs): a synthetic pointer device (`InjectSyntheticPointerInput`), the same frames as android's, a held contact re-sent every 16 ms | Git Bash; [windows-touch-harness.md](windows-touch-harness.md) |

**iOS on the Mac** (`ssh pixl-mac`, everything under `/Users/Shared/parallax/`): the checkout is rsynced to
`traces/parallax`, built with `traces/cargo` and `traces/target` and the workspace's toolchain from the gap audit's rustup (`gap-audit/rustup`, read-only),
packed as `traces/Hello.app` and run on the `iPhone 17` simulator (`IOS_SIMULATOR` overrides). idb lives in `tools/`:
`idb-venv` (fb-idb 1.7.8 from its release wheel) and `idb-companion` (the 1.7.8 `macos-arm64` release, unpacked);
the script starts the companion on port 10882 when nothing listens there. Nothing is installed system-wide.

## Replay

`cargo test -p parallax-platform --test trace_replay` (part of `cargo test --workspace`, so CI runs it) replays
every recorded trace through GPUI's test platform with `gpui::play_trace` (patch 0013's shared player, also used by
the fork's own gesture, pinch and overscroll tables) under each behaviour row ([behaviour.md](behaviour.md)) plus the
web's, with a frame every 16 ms so flings run their momentum, until 5 s after the last touch (`SETTLE_MS`). Per trace it sums taps (click counts), long press,
the vertical scroll while a finger is down (pan) and after release (momentum), and the touch pinch an `on_pinch`
element sees (last scale and focal point, [pinch.md](pinch.md)), then checks:

- **Recognized:** each trace is its gesture under every row (`GESTURES`: tap, double tap, long press, drag that
  stops, fling, pinch out).
- **Same everywhere:** pan and momentum agree across platforms within `SCROLL_TOLERANCE` (10 % of the larger), a
  pinch's scale within 1 % and its focal point within 1 px. Pans differ only by a last move; a fling's momentum comes
  from a velocity estimate each platform samples at its own rate, timed by its event time stamps. Flings are
  compared at the script's speed (`at_scripted_speed` stretches a trace so its last move comes 150 ms after its
  first touch): momentum grows with the finger's speed, and idb swipes slower than asked. `slow-drag` moves at
  40 px/s, under every row's minimum fling velocity, so how long a driver waits before lifting cannot make it fling.
- **No known differences:** every platform's outcome is compared; flings agree within 5 % under every row. Before time stamps (2026-11) the web's came out ~40 % short; before the
  web driver stamped each move when its fingers were there, its last move, clamped to the end point a frame late,
  read as the finger slowing (~35 % short).

## Desktop fixtures

The replay also reads the `windows`, `wayland` and `x11` folders; what their harnesses must write:
[traces-desktop.md](traces-desktop.md).

## Extending

A gesture: a row in the script's `gestures` table and in `GESTURES`, then record it on every platform. A platform:
its `<platform>_setup` and `_launch` in the script, and either its own `_log / _screenshot / _scale` and one function
per verb, or a `<driver>_frames` sink for the shared frame builders (a `drivers` row when it shares another's, as
wayland and x11 share weston's); then its folder name in `PLATFORMS`.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
