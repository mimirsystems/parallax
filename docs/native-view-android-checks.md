# Android native view checks

[android-native-view-checks.sh](../scripts/android-native-view-checks.sh) runs
[examples/native-view](../examples/native-view/) on one emulator or device and asserts on what reaches
the screen and the log ([native-view-android.md](native-view-android.md) explains the code). Run it with one device
up: `scripts/android-native-view-checks.sh [serial]`. Screenshots and logcat land in `target/android-native-view/`.

| Row | How |
|---|---|
| 0 GPUI frames/s while only the surface draws | the example's once-a-second line, read with the regex every native-view script shares ([examples-native-view.md](examples-native-view.md#what-it-logs)) |
| alpha mode logged | the renderer's alpha line (the shared regex), or its `only Opaque` warning (holes black) |
| moving slot, per kind (`view`; `control` API 29+; `hosted` API 34+) | `--ez animate true` moves and resizes the slot every frame; 12 raw screenshots in a row, each read by [pixels.py](../scripts/pixels.py): the surface's colour (`**c040`) and the GPUI div's (`2050d0`) each over 2000 pixels, and no underlay (`ff00ff`, the gap) more than 8 pixels inside their box (the ring is the growing edge, [hosting](native-view-android-hosting.md#the-growing-edge)). A gap fails `control`; `view` and `hosted` lag a frame by design, so their gap frames are counted, not failed. `hosted` also fails on the plain-View fallback's `InSurface needs API 34` warning (a null host token), which its pixels can't show |
| two overlapping views stack in paint order (`view`, `control`) | `--ez stack true`: the yellow tile is attached first but painted last; its top-left corner, over the red tile, must be yellow |
| Back after tapping the WebView reaches GPUI | a tap forwarded to the WebView, then `KEYCODE_BACK`: GPUI's back listener logs `Committed` |

Where holes are black (GL below API 30, [hosting](native-view-android-hosting.md#gl-and-vulkan)) the pixel rows are
skipped, said so in the output.

A check that can't fail checks nothing: each pixel row was run once against a broken example and failed (results
below).

## Results (2026-11-28)

| Device | Result |
|---|---|
| API 35 emulator (GL first, rebuilt on Vulkan when the views show) | every row passes in five runs of five: 0 GPUI and 54–60 view frames/s while still (alpha `Inherit`); frames with a gap past the ring 0 of 12 for `control`, `view` and `hosted` in every run; widest growing strip 3–7 px (`control`), 3–4 px (`view`, `hosted`) |
| API 28 emulator (GL: the renderer logs `only Opaque`) | frames/s (0 GPUI, 43 view frames/s), alpha line and Back pass; the pixel rows are skipped, as holes are black there |
| API 33 emulator (`parallax_gate_33`, 2026-12-02) | **`control` moving slot fails**: 4 of 12 frames with a gap past the ring (638–5193 px), in each of two runs on 0.2.0 (`7bac518`) and two on `wave-18` (`4c988dc`), so it predates Phase 7. Every other row passes, except one 0.2.0 run where the `view` stack row read the red tile on top (passed on the rerun). A known limit on API 33, not yet explained |
| API 35 emulator (`wave-19-g8-android`, 2026-12-02, after the null-host-token fallback `0205e89`) | every row passes; `hosted` took the SurfaceControlViewHost path (no fallback warning), 0 of 12 gap frames for each kind |
| API 35 emulator (Matter parity pass, 2026-12-04, compileSdk 37) | every row passes on an idle machine: 0 GPUI and 54 view frames/s, 0 of 12 gap frames for each kind. A run under a parallel Rust build failed `control` once (1 of 12 frames, an 840 px gap): load, not a regression |

**The ring.** One run in four used to fail `control` with a gap past the ring. The div over the surface (16 + 150 dp)
overhung the slot at its narrowest (158 dp), so the box the ring is measured from ran 8 px past the view, and a 3 px
growing strip there counted (seen: the strip at x 631–633, the view to 633, the div to 642). The div is now 120 dp.
In 120 shots in a row under the same load (producer 37–44, GPUI 49–54 frames/s) the strip was at most 7 px; a
producer paced to 60 frames/s instead made it up to 34 px ([hosting](native-view-android-hosting.md#the-growing-edge)).

Shown to fail on a broken example: with the surface's producer drawing nothing, the frames/s row and every moving-slot
row fail (12 of 12 frames without the view); with the Views' Z not set, the `view` stack row fails (red on top); with
Back not routed to GPUI, the Back row fails (the Activity takes it).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
