# Doors11 (Windows 11 look)

`doors11` in [parallax-looks](../plugins/looks/src/doors11.rs): the Windows 11 look as a [`Theme`](widgets.md), data
only ([looks.md](looks.md)). `Look::Doors11.theme(..)` uses the default accent and standard contrast;
`Look::Doors11.theme_dynamic(appearance, behaviour, &SystemColors)` takes the OS's: the accent, and under more contrast the
five system colours the `HighContrast` dictionary is made of (the palette is those poured into the same fields).

## Sources

Values are read from files, pinned in the ledgers: microsoft-ui-xaml `*_themeresources.xaml` (MIT,
[winui ledger](../third_party/winui/PORTED.md)), fluent_ui type ramp and durations (BSD-3,
[ledger](../third_party/fluent_ui/PORTED.md)). fluentui-react-native (MIT) and fluentui (LICENSE is MIT text, GitHub says
NOASSERTION) were reference only. A value with no fetched source is a `// measure:` constant (end-phase work).

## Where each part of the look lives

| Part | Where |
|---|---|
| colours, light / dark / more contrast | [palette.rs](../plugins/looks/src/doors11/palette.rs): one `Palette` per row of `palette()`; `ColorTokens` map roles to XAML resources in `colors()` |
| type ramp | `set_text`: Segoe UI Variable by name (not redistributable) with fallbacks Segoe UI, Selawik, Noto Sans |
| metrics, radii 2 / 4 / 8, toggles | `CONTROLS`, `TOGGLES`, `set_sizes`, `set_radii` |
| part tokens | `set_parts`: knob 12 to 14, nested slider thumb 12, selection pill, scrollbar arrows 12, focus ring 2 px offset 2, menu from anchor |
| sheets | [sheets.rs](../plugins/looks/src/doors11/sheets.rs): one row per widget part and state, from each control's state brushes |
| motion | 83 / 167 / 250 ms, `ControlFastOutSlowInKeySpline` (0, 0, 0, 1) |

## Materials: acrylic and Mica

Menu, popover and tooltip use in-app acrylic: `BackdropMaterial::frosted(30.)` with the `ACRYLIC` row (tint, tint
opacity as `milk`, luminosity opacity, fallback), as [material-directx.md](material-directx.md) describes. Window, bars
and sheets are solid. Mica is the OS window backdrop: the app sets `WindowBackgroundAppearance::MicaBackdrop` (or
`MicaAltBackdrop`) on its window and passes the theme through `doors11::on_mica(theme, Mica::Base | Mica::Alt)`, which
makes the bar and sidebar the translucent layer colour over it.

## Wrappers (apps use them, sheets cannot)

`elevation_border(appearance, accent)` is the gradient for `Stroke` (a button's 1 px elevation border);
`text_field_sides(appearance, accent, focused)` gives `SideBorders` its sides, with the 2 px accent line when focused.

## Measured later

The accent ramp (no file holds `SystemAccentColor*`: lightness steps of the default blue, no hue shifts; `SystemColors` has no
ramp), a critical button's text in high contrast, the 17 px pressed knob width, small and large metrics,
the flyout shadow, navigation sizes. Tests: [tests.rs](../plugins/looks/src/doors11/tests.rs) (AA contrast per
appearance and contrast, sheets resolve, acrylic rows, Mica).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
