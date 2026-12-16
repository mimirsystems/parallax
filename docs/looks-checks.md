# Look screenshot checks

How Parallax checks a look against its OS: examples/widgets'
**Gallery** ([gallery.rs](../examples/widgets/src/gallery.rs): every widget in its static states, nothing focused)
is shot by the rows of [gallery.json](../examples/widgets/a11y/gallery.json) (`shots`: steps ending in a `shot`;
`crops`: the widget ids measured) and measured per widget with [shot-diff](shot-diff.md). Reference renders come
from our own apps ([refapps.md](refapps.md)); no OS screenshot is ever committed.

| Level | Command | Where |
|---|---|---|
| 2 goldens | `scripts/looks-checks.sh host` ([goldens.rs](../examples/widgets/src/goldens.rs)): the Gallery rendered headless (wgpu, Noto Sans only) per look × appearance against [goldens/](../examples/widgets/goldens/), Playwright's comparator (pixelmatch 0.1, ≤ 0.1 % of pixels); `--bless` takes new renders | CI `essentials-linux` |
| 3 parity | `scripts/looks-checks.sh [--device id] [--port base] <wayland\|android\|web\|ios\|windows\|macos> [--runs N] [--ref compose\|swiftui\|winui\|gtk] [--look name] [--appearance dark]` ([looks-checks.py](../scripts/looks-checks.py) on widgets-checks.sh's setup and backends): `--runs` gives the noise floor (run 1 against the others), `--ref` ours against the reference app, per crop | local (CI's Android job was removed, [known-flaky.md](known-flaky.md#removed-checks)) |

**Catalogue pages.** A shot row with a `page` and `refs` (gallery.json) is one page of examples/widgets' Catalogue
screen ([material.rs](../examples/widgets/src/material.rs)): ours opens `tab-catalogue` and taps `cat-<page>`, the
reference apps named in `refs` start on that page (the `REFAPPS` row's `page` arguments: Compose's `--es page`).
Each crop names its `shot`; a run plays only its `--ref`'s rows (`rows_for`), each in a fresh launch.

**Display depth.** On an Android emulator our renderer takes GL, whose surface is RGB 565
([known-gaps.md](known-gaps.md)); `depth` reads `ro.hardware` (the `EMULATOR_HARDWARE` set, read from [backend.rs](../crates/android/src/backend.rs)) and
parity compares both crops at 5, 6 and 5 bits (shot-diff `--depth`), since 565 alone costs mean ΔE00 1.9 in dark.

A `shot` is shot-diff's stable capture (Playwright's rule) of the backend's screen, then the nodes' bounds. Crops are
the nodes' bounds in shot pixels, scaled per backend (`BOUNDS_IN`): Android, Weston and Chromium report pixels; UIA's
are the client area's logical px times the window's scale; idb's (iOS) and the macOS AX window's are points, scaled by
the shot's width over the root node's (`Application`, `AXWindow`) and offset by its origin. Geometry deltas are in
points. Our demo takes `--look`/`--appearance` on every backend ([examples-widgets.md](examples-widgets.md#launch-options)):
the command line, the page's query, and on Android the Activity's intent extras (`am start --es look matter --es
appearance dark`, `ParallaxActivity.LAUNCH_EXTRAS`, read by `parallax::android::launch_args()`). `--ref` runs the
reference app that stands for the look on that backend (`REFAPPS`, [refapps.md](refapps.md)).

**Text masks.** Each parity crop is also measured with the text nodes inside it (`TEXT_ROLES`: the API's role for
plain text) masked in both shots, b's moved by the crops' centres (shot-diff `--mask`); the report holds both under
`parity.<crop>` and `.masked`, and the colour and SSIM thresholds below apply to the masked numbers. No text node in
a crop, no masked row. `looks-checks.py --test` holds the table rows for the scaling, masks and launch arguments
(CI runs it without a device). Numbers land in `target/widgets-checks/<target>/looks/report-*.json`.

## Noise floor (10 runs per target and app, worst crop)

| Target | App | diff px | mean ΔE00 | max ΔE00 | SSIM | bounds |
|---|---|---|---|---|---|---|
| host, wgpu headless, light and dark | ours | 0 (renders bit-identical) | 0 | 0 | 1 | — |
| host, NVIDIA against lavapipe | ours | 0 | ≤ 0.0012 | 0.75 | ≥ 0.999998 | — |
| Android API 35 emulator (`-gpu host`), light and dark | ours, Compose | 0 | 0 | 0 | 1 | 0 |
| Chromium headless (web), light and dark | ours | 0 | 0 | 0 | 1 | 0 |
| Weston headless (pixman), light and dark | ours | 0 | 0 | 0 | 1 | 0 |

Every capture stood still within three tries (two on the web and for Compose). Cost: Android about 11.5 s per shot
of ours, 6.7 s of Compose (1080 × 4200 display), web 4 s; a crop compares in well under a second.

## Pilot: neutral Button against Compose's Button (Android, run 1)

| Crop (ours ↔ Compose) | diff % light / dark | mean ΔE00 light / dark | p95 ΔE00 light | SSIM light / dark | width Δ pt |
|---|---|---|---|---|---|
| Primary ↔ `Button` | 74.3 / 76.2 | 31.3 / 24.8 | 52.3 | 0.40 / 0.70 | 9.9 |
| Secondary ↔ `FilledTonalButton` | 74.0 / 76.4 | 12.3 / 16.4 | 15.1 | 0.89 / 0.65 | 9.9 |
| Outline ↔ `OutlinedButton` | 6.5 / 6.5 | 7.3 / 7.0 | 14.4 | 0.73 / 0.55 | 10.3 |
| Ghost ↔ `TextButton` | 2.5 / 2.5 | 7.2 / 6.2 | 21.8 | 0.97 / 0.73 | 14.1 |
| Danger ↔ error `Button` | 73.8 / 75.8 | 17.2 / 20.4 | 54.0 | 0.72 / 0.71 | 9.5 |
| Disabled ↔ disabled `Button` | 12.1 / 12.2 | 7.4 / 9.1 | 16.9 | 0.81 / 0.71 | 8.8 |

Heights match (48 dp touch targets). Neutral is not Material and every row fails, as it should: the harness tells
a different look apart (Matter's own run: [looks-matter.md](looks-matter.md#parity)).

## Thresholds

`looks-checks.py` applies them (its `LIMITS` and `NOISE` rows) to a look its reference app stands for, and always
fails on a crop the reference app lacks. The floor is zero on every target, so thresholds hold only the difference two toolkits may keep, not noise:

- **Level 2**: keep pixelmatch 0.1 and ≤ 0.1 % of pixels (driver change: 0 pixels today; the margin absorbs a Mesa
  update). Any noise above 0 between two renders of one build is a bug.
- **Level 3**: keep the plan's geometry (bounds within ±1 pt, radius ±1 px @1x) and colour (mean ΔE00 ≤ 2.0 over
  non-text pixels, key points ≤ 1.5, SSIM ≥ 0.92 grayscale with text masked; glass 4.0 / 0.85). Add a validity rule:
  a run whose own floor exceeds mean ΔE00 0.5 or a diff of 0.1 % on any crop is void, not failed.
- **Text first**: glyph shapes alone cost mean ΔE00 7.2 (the Ghost row), so colour and SSIM apply with text masked.

## Limits

macOS has no screenshot step yet (`screencapture` needs Screen Recording). iOS, Windows and macOS scaling are tested
by table rows, not by a device run. Reference app build status: [refapps.md](refapps.md).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
