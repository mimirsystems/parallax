# Android smoke test: tap targets, CI, limits

The rest of [android-smoke.md](android-smoke.md): how [android-smoke.sh](../scripts/android-smoke.sh) finds
what to tap, how CI runs it, and what it cannot check.

## Finding what to tap

GPUI draws everything itself, so there is no view tree to query. `tap_colour <rrggbb>` taps the middle of
the topmost band of rows where at least a quarter of the pixels have that colour, found on a raw `screencap` by
[locate-colour.py](../scripts/locate-colour.py) (also [record-traces.sh](traces.md)'s finder). It accepts each
channel within 8, because an emulator's GL draws to a 16-bit RGB565 surface (Vulkan is exact), and retries for 10 s
while a splash screen, the keyboard or a rotation settles. Status bar icons and glyphs never fill a quarter of a row.

Once hello's accessibility tree is up, `tap_node <label>` taps a node by its content description or text instead:
`node_centre` in [adb-helpers.sh](../scripts/adb-helpers.sh), the helpers (device choice, `on_device`, node centres)
android-smoke.sh shares with [android-a11y.sh](../scripts/android-a11y.sh) and
[android-native-view-checks.sh](../scripts/android-native-view-checks.sh).

## In CI

The [`gate5-android` job](../.github/workflows/ci.yml) runs the script, debug then release, through
[gate5-android.sh](../scripts/gate5-android.sh), inside
[reactivecircus/android-emulator-runner](https://github.com/ReactiveCircus/android-emulator-runner) on ubuntu with
KVM opened to the runner user, JDK 21 for Gradle, and the newest NDK named as `ANDROID_NDK_HOME` (the runner has
several, [cli.md](cli-android.md#requirements)). The `android-smoke` job only runs the adb reconnect rows
([adb-helpers-test.sh](../scripts/adb-helpers-test.sh)) and makes the cached AVD with a booted snapshot that the
emulator jobs share; a cache miss boots once to make them. It ran the script too until 0.8.0, a second run of what
`gate5-android` runs, with the same emulator flakes.
The job's `AVD_*` env names the image once; the cache key is built from it, the emulator runner's tag (`AVD_RUNNER`,
kept equal to its `uses:` lines) and `AVD_CACHE_BUMP`, bumped by hand to drop a bad cached AVD.

Runners have no GPU. `-gpu auto` gives lavapipe for Vulkan (ANGLE on SwiftShader for GLES), and hello draws on it.
With `swiftshader_indirect` or `swangle_indirect` the app gets SwiftShader's Vulkan, where creating the renderer
never returned and `am start -W` gave up (2026-11-26).

## Limits

- Killed with `SIGKILL`, it cannot restore the device settings it changed.
- One emulator image in CI (API 35, `google_apis`, Pixel 7 profile). The API 28/33/35 Gboard matrix stays
  a local check.
- `input text` sends key events, not IME commits: composition and autocorrect are not covered here
  ([android-text-input.md](android-text-input.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
