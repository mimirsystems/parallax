# The liquid27 look

`Look::Liquid27` ([liquid27.rs](../plugins/looks/src/liquid27.rs)) is iOS 27 as theme data over
[parallax-widgets](widgets.md): one `theme(appearance, behaviour)` that starts from the neutral theme and replaces
colours, type, sizes, materials, parts, motion and the theme sheet.
See [looks.md](looks.md) for the enum.

**Measured, not guessed.** Every size, colour, corner and curve below was read from the OS's own controls: a small
SwiftUI reference app on the iOS 27.2 simulator, its screenshots sampled per pixel (in sRGB) and its animations
recorded at 60 fps. Only numbers are taken; no OS screenshot or asset is committed
([looks-checks.md](looks-checks.md)). Flutter's cupertino library fills what was not measured.

| Group | What it holds | Source |
|---|---|---|
| Colours | UIKit's semantic colours as resolved in each appearance: `systemBlue` 0088FF / 0091FF, `systemGreen` switch, `systemRed` FF383C / FF4245, labels, the three fills, separators; switch and slider tracks as drawn | measured |
| Type | Dynamic Type at Large (largeTitle 34 bold … caption 10), the system UI font `.SystemUIFont` with open fallbacks (SF is not redistributable) | Flutter `text_theme.dart` |
| Sizes | Capsule buttons 28 / 34 / 50; switch 63 × 28 with a 37 × 24 knob inset 2; slider track 6, knob 37 × 24; progress 4; segmented 32 inset 2; field 34 | measured |
| | Bar 44 + large title 52 | Flutter cupertino |
| Tab bar | The floating glass capsule (`TabBarShape::Floating`): 62 high, as wide as its items (79 each, 4 inside), 21 above the screen's bottom, a hairline rim and soft shadow; the selected item is the tint over a 54 pill | measured |
| Corners | Inset list section and card 26 (rows 52, margins 16); alert 34 and 320 wide; sheet 38; menu and popover 32 (not measured); all continuous; text field 6 | measured |
| Materials | Glass for bars, sheets, menus, popovers, toasts, tooltips, dialogs and the control lens; the scrim is solid | fitted to the OS's glass |
| Sheet | `Primary` and `Danger` solid capsules, `Secondary` the fill with a tint label, `Outline` the glass button (hairline rim, soft shadow), `Ghost` plain tint text; switch on is green; a held knob is a glass lens | measured |
| Motion | Springs fitted to the tracked recordings (table below) | measured |

## Motion

Each row is the stock control changing, its moving edge tracked per frame, and a spring fitted to the half-way and
90 % times. To retune: `motion()`.

| Token | OS behaviour | Spring |
|---|---|---|
| `toggle` | switch knob: half way 64 ms, 90 % at 158 ms, no overshoot | response 250 ms, damping 1 |
| `indicator` | segmented thumb: 105 ms, 207 ms, 0.7 % overshoot | response 350 ms, damping 0.86 |
| `sheet` | sheet rising or leaving: 94 ms, 220 ms, no overshoot | response 353 ms, damping 1, clamped |
| `open` / `close` | alert: in within 100 ms, out in about 250 ms | response 125 ms / 250 ms |

## Glass rows

Each role is a `BackdropMaterial` row plus its milk per appearance ([material.md](material.md)); the milk's tint is
white in light and 1C1C1E in dark, and the Solid tier draws the row's fallback. `FINISH` is the fit to the OS's
regular glass over colour stripes: blur about 12 pt sigma, saturation 1.8. `IOS` (controls) adds the bezel; `BAR`,
`OVERLAY` and `SHEET` differ in milk only; `LENS` is the knob a finger holds. To retune a role: its constant.

## Not matched yet

- **Touch glow.** `material.glass.glow` is on, with the widgets' own curve ([glow.rs](../crates/widgets/src/glow.rs));
  the OS's was not captured (the simulator takes no scripted touch), so it is not fitted.
- A disabled switch dims as a whole, knob included (GPUI's opacity is per element); the OS keeps the knob white.
- The pushed page and a menu's own open are not measured: parallax-motion's table and the alert's spring stand in.
- Contrast: the OS's own pairings (white on the tint, the secondary label) sit between 3:1 and 4.5:1; the tests hold
  them to 3.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
