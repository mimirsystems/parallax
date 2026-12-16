# Matter look

`Look::Matter` ([matter.rs](../plugins/looks/src/matter.rs)) is Android's Material 3 (Compose material3 1.5.0,
Expressive) as theme data over [parallax-widgets](widgets.md); [looks.md](looks.md) says how looks plug in.
Everything is solid (M3 has no glass); the code, enum and `--look matter` keep the short name.

**Measured, not guessed.** Every size, colour, corner and curve below was read from Android's own controls: the
Compose reference app ([refapps.md](refapps.md#compose): its Gallery and its Material catalogue, BOM 2026.12.00) on
the API 35 emulator, its uiautomator tree for bounds (dp), its screenshots sampled per pixel in sRGB, and its
animations recorded at 60 fps and fitted as springs. Compose's token files at androidx
`5086ec67fb0ed9263046241f1efff502af9cf5ba` (the material3 1.5.0 release range) name what a pixel cannot (a role, a
stroke); where a token and the emulator disagree, the emulator wins and the row says so. Only numbers are taken; no
OS screenshot is committed ([looks-checks.md](looks-checks.md)).

| Group | What it holds | Source |
|---|---|---|
| Colours | No OS accent at standard contrast: Compose's baseline scheme, `ColorLightTokens` / `ColorDarkTokens` through `PaletteTokens` ([baseline.rs](../plugins/looks/src/matter/baseline.rs)): primary 6750A4 / D0BCFF, secondary container E8DEF8 / 4A4458, surface FEF7FF / 141218, error B3261E / F2B8B5, outline 79747E, outline variant CAC4D0, surface containers F7F2FA, F3EDF7, ECE6F0, E6E0E9 | tokens, measured equal |
| | An OS accent (`Look::theme_dynamic`) or high contrast: a scheme generated from the seed (`material-colors` 0.5, TonalSpot), as Android 12+ derives it | [colors.rs](../plugins/looks/src/matter/colors.rs) |
| Role map | scheme role → `ColorTokens` (surface, containers, outline, inverse); hover .08 and press .10 as state layers | `colors::tokens` |
| Type | Compose `TypeScaleTokens`; Roboto, then Roboto Flex, then `sans-serif` (Roboto Flex is ~1.7 MB, named, not bundled) | tokens |
| Buttons | 40 high, Full; 24 a side (a 97 dp "Primary"); text buttons 12 a side in the primary colour; outlined: OutlineVariant; elevated: SurfaceContainerLow with a primary label; disabled: on-surface 12 % fill, 38 % label | measured |
| FAB | PrimaryContainer / OnPrimaryContainer (1.5: not Primary), 56 square, corner 16; small FAB 40 (the medium control) | measured |
| Chips | 32 high, corner 8, 16 a side, OutlineVariant 1; selected: SecondaryContainer, no outline; disabled: outline on-surface 12 % | measured |
| Icon buttons | 40 square, Full | measured |
| Switch | 52 x 32, unselected track SurfaceContainerHighest with a 2 Outline border and an Outline handle; selected Primary with an OnPrimary 24 handle 4 from the end | measured, `SwitchTokens` |
| Check box, radio | 18 box, corner 2, a 2 OnSurfaceVariant outline, Primary when on; the tick 14 x 10; labels bodyLarge 16 / 24 | measured, `CheckboxTokens` |
| Slider, progress | track 16 / 4, inactive SecondaryContainer (disabled on-surface 12 %); handle 4 x 44; circular progress 40, stroke 4 | measured, `SliderTokens` |
| Segmented | 40 high, a Full capsule with a 1 Outline border, the selected segment SecondaryContainer | measured |
| Text field | outlined 56, corner 4, Outline 1 (3 focused), error Error; supporting text 12, 16 in; disabled: no fill, outline on-surface 12 % | measured |
| Card | Compose's default (filled) card: SurfaceContainerHighest, corner 12, no outline | measured |
| Lists | rows 56 / 72 / 104 for one, two and three lines, 16 a side and to the leading icon | measured |
| Navigation | top app bar 64; navigation bar 80 on SurfaceContainer with a 56 x 32 SecondaryContainer pill; rail 80 wide; tabs 48, indicator 3 | measured |
| Overlays | dialog 320 wide (the platform dialog window on a 411 dp phone), corner 28, SurfaceContainerHigh, padding 24; menu SurfaceContainer, corner 4, 8 above and below, at least 112 wide, items 48 high and 12 a side with 14 / 20
labels and no check column; bottom sheet corner 28 on top, SurfaceContainerLow; snackbar 48 high, InverseSurface, corner 4 | measured, `MenuTokens`, `SheetBottomTokens` |
| Badges | dot 6, count 16 high, Error | measured |
| Focus | a 3 ring 2 outside the control, drawn as a shadow: the button's box is the visible button, at least 48 | `parts.ring` |
| Motion | Springs fitted to the recordings (table below) | measured, `Menu.kt` |

More: [looks-matter-expressive.md](looks-matter-expressive.md); ledger [PORTED.md](../third_party/androidx/PORTED.md).

## Motion

Each row is the stock control on the Compose catalogue's motion page (`--es page motion`) recorded with
`screenrecord` at 60 fps, its moving edge tracked per frame and a spring (Compose's `SpringSimulation`: damping ratio,
stiffness) fitted by least squares. To retune: `motion()` in [matter.rs](../plugins/looks/src/matter.rs).

| Token | OS behaviour | Spring |
|---|---|---|
| `toggle` | Switch handle crossing: half way 51 ms, 90 % at 101 ms, no overshoot | ratio 1, stiffness 2000 |
| `sheet` | ModalBottomSheet rising: 50 ms, 123 ms, no overshoot | ratio 1, stiffness 1170 |
| press | a held `Button` keeps its Full corner (the Expressive morph is opt-in, `ButtonDefaults.shapes()`) | none |
| menu open | `Menu.kt`: scale from `ClosedScaleTarget` 0.8 on FastSpatial, alpha on FastEffects; the emulator shows the popup window late, at 0.99 | `MenuOpen::FromAnchor` 0.8 |
| `open`, `close`, `indicator`, `bar`, `swipe` | `MotionScheme.expressive()` tokens, not recorded yet | 0.8 / 380, 1 / 3800, 1 / 1600 |

## Parity

`scripts/looks-checks.sh android --ref compose --look matter` (API 35 emulator, 65 crops, Compose shown at the
emulator's 565 depth, [looks-checks.md](looks-checks.md)): 12 pass in light and dark (FAB, range slider, circular
progress, card, one- and two-line list rows, top and bottom app bars, navigation bar, search bar, menu items).

## Not matched yet

- Sizes 2 to 7 pt: button and chip widths (our label shaping; the standard button group 7.2), switch, check box and
  slider rows; text fields (Compose keeps 8 above the outline for the label); the three-line list row (12.6).
- By design: radio rows span the row; the segmented control spans the page; our dialog is 9.9 shorter; the wide
  rail and drawer stop at their content, where Compose's fill the page (our demo's header takes the top).
- Layout not ported: the connected group's equal weights; the time picker's header row around the dial (107 wider);
  the snackbar's 16 inset (ours 24 narrower); the multi-browse carousel's item sizing (colour ΔE 3.4).
- No widget or no glyph: icon buttons and toolbar icons (no Material Symbols), large FAB, filled text field,
  elevated and outlined cards, medium and centre app bars, tooltip and badges (no node), the date picker (another
  layout), the sheet (Compose's tag lands on the scrim).
- Elevation shadows (the floating toolbar's edge); the rail's colours (shared with the navigation bar); motion of
  `open`, `indicator` and `bar` (not recorded).

## Tests

`matter::tests` ([tests.rs](../plugins/looks/src/matter/tests.rs)): WCAG AA ratios of text on its surface in both
appearances, high contrast raising the pairs, light and dark differing, the baseline colours as measured and an
accent reseeding, every widget having a sheet row, the part and size rows. The parity run:
`scripts/looks-checks.sh android --ref compose --look matter [--appearance dark]`.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
