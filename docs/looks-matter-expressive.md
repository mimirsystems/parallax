# Matter: Expressive and navigation pieces

The rest of [looks-matter.md](looks-matter.md)'s table: the Material 3 Expressive components and the navigation
pieces Compose has beyond the basics, as `Look::Matter` styles them ([sheets.rs](../plugins/looks/src/matter/sheets.rs)).
Same rule: measured on the API 35 emulator from the Compose reference app's Material catalogue
([refapps.md](refapps.md#compose), BOM 2026.12.00, pages `expressive`, `loading`, `rail`, `carousel`, `search`,
`drawer`, `bars`, `snackbar`, `time`), light / dark hex, with androidx `5086ec67` naming the role.

| Widget | Matter (measured) | Source |
|---|---|---|
| [`ButtonGroup`](widgets-button-group.md) | items 40 high (48 node), 16 a side; standard 12 apart, connected 2 apart with inner corners 8 and the chosen item Full; at rest SurfaceContainer F3EDF7 / 211F26, chosen Primary | measured, `ButtonGroupDefaults` |
| `SplitButton` | leading 58.7 and trailing 49.9 wide, 2 apart, inner corners 4 | measured, `SplitButtonDefaults` |
| [`FloatingToolbar`](widgets-floating-toolbar.md) | 160 x 64 pill on SurfaceContainer F3EDF7 / 211F26, corner 32 | measured |
| [`Spinner`](widgets-loading.md) morph look | 48 node, the shape about 33; contained: a 48 PrimaryContainer circle (EADDFF) under an OnPrimaryContainer shape (21005D / EADDFF) | measured, `LoadingIndicatorTokens` |
| [`TabBar`](widgets-wide-rail.md) wide rail | 220 expanded, items 56 high, the chosen pill SecondaryContainer Full; on Surface (Matter draws the bar's SurfaceContainer: shared parts) | measured |
| `Carousel` | items 205 high, corner 28, 8 apart | measured |
| [`SearchBar`](widgets-search-bar.md) | 56 high, Full, SurfaceContainerHigh ECE6F0 / 2B2930 | measured |
| [`NavigationDrawer`](widgets-navigation-drawer.md) | 360 wide on SurfaceContainerLow F7F2FA / 1D1B20, items 56 high and 12 in, the chosen pill SecondaryContainer Full, headline 20 | measured |
| `BottomAppBar` | 80 high on SurfaceContainer, actions from 4 in, the FAB 12 from the end | measured, `AppBar.kt` |
| `Toast` as snackbar | 48 high, InverseSurface 322F35 / E6E0E9, corner 4 | measured |
| [`TimeDial`](widgets-time-dial.md) | face SurfaceContainerHighest E6E0E9 / 36343B; selector, hand and centre Primary; toggles corner 8, text 57, chosen PrimaryContainer | measured |

The loading page has no image crop: the endless shape never sits still in either app, so it is checked by the
numbers above. Parity results and what is not matched are in [looks-matter.md](looks-matter.md#parity).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
