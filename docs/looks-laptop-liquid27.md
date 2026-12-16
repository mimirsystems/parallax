# The laptop-liquid27 look (macOS 27)

[laptop_liquid27.rs](../plugins/looks/src/laptop_liquid27.rs): `Look::LaptopLiquid27`, a [`Theme`](widgets.md) as data
(parity section 9.3).

**Measured, not guessed.** Sizes, colours, corners and motion were read from AppKit's own controls on macOS 27.3: a
small SwiftUI reference app, its window captured and sampled per pixel (in sRGB), pressed states captured under a
held click, and the switch recorded at 60 fps. Only numbers are taken; no OS screenshot or asset is committed.
[macos_ui](https://github.com/macosui/macos_ui) (MIT, [ledger](../third_party/macos-ui/PORTED.md)) fills what was not
measured; the OS colour names are in [system-colors.md](system-colors.md).

## What it sets

| Group | Value |
|---|---|
| Colours | `PALETTES`: one table per appearance, as drawn. Accent 007AFF (pressed 036EE6 light, 2D87FF dark; no hover on the OS); push button black at 7.5 % (16.5 % pressed) or white at the same; red FF383C / FF4245; text at 85 %, secondary at 50 % / 55 %. The live accent is the app's (`SystemColors::accent`) |
| Font | the system UI font (`.SystemUIFont`), then Helvetica Neue, Helvetica, Arial. `NSFont.preferredFont` sizes: body 13 / 16, small 11 / 14, caption 10, display 26 |
| Sizes | buttons 20 / 24 / 28, medium weight; switch 54 × 22 with a 31 × 20 knob; check box and radio 16 (dot 5); slider track 6, knob 20 × 16; progress 8; field 24; segmented 24 with the selected segment filled with the accent |
| Corners | controls and fields 6, check box 5, menu and popover 12 with a 7 highlighted row 24 high; `CornerShape::Continuous` through `round()`; switches and knobs stay capsules |
| Materials | glass on bar, menu, popover, sheet and dialog; the `Outline` button is the OS's glass button; tooltip, scrim and knobs solid |
| Parts | focus ring 3 px outside, animated; popover arrow 10; stepper on date and time fields |
| Motion | switch knob: half way 98 ms, 90 % at 195 ms, 2.7 % overshoot (spring: response 400 ms, damping 0.75); the segmented selection jumps; 1 s tooltip wait; menus fade |
| Glass | no press glow: a held glass button on macOS changes shade evenly |

## The sidebar and the window backdrop

The sidebar is the OS's blur, not our shader. Open the window with
`WindowBackgroundAppearance::Blurred` (`WindowOptions::window_background`); `material.sidebar` is a 72 % tint of the
background, so the OS blur shows through. An app that keeps an opaque window sets
`theme.material.sidebar = Material::Solid(theme.colors.background)`.

## Not matched yet

One switch and one corner per look: the OS's small, mini and large switches (44 × 20, 36 × 15, 64 × 27) and the
capsule large and extra-large buttons need per-size rows. A disabled switch dims its knob too. The glass rows on
menus and sheets are not fitted against the OS's as the iOS ones are. The OS's own pairings (white on the accent,
secondary text) sit between 3:1 and 4.5:1; the tests hold them to 3.

## Tests

`cargo test -p parallax-looks laptop_liquid27`: text contrast per appearance, light against dark, the glass roles,
the sheet's rows.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
