# System colours

parallax-platform's [system_colors.rs](../crates/platform/src/system_colors.rs) gives an app the OS's live colours as
one neutral snapshot, so a look can follow the user's accent, light/dark and contrast settings. Additive (Tier A);
no GPUI patch. Looks build on it ([looks.md](looks.md)); the light/dark switch alone stays
`Theme::sync_system_appearance` ([widgets-theme.md](widgets-theme.md)).

| Call | What it does | Port source |
|---|---|---|
| `observe_system_colors(window, cx, f)` | `f(SystemColors, window, cx)` now and after each change, while the subscription lives | `Theme::sync_system_appearance`'s shape |
| `system_color(window, name)` | one colour by its OS name, `None` if unknown | React Native `PlatformColor` |
| `DynamicColor { light, dark, high_contrast_* }.resolve(appearance, contrast)` | an app's own adaptive colour | React Native `DynamicColorIOS` |

`SystemColors` (`#[non_exhaustive]`): `accent`, `accent_text`, `label`, `secondary_label`, `background`,
`secondary_background`, `separator`, `selection`, `link`, and `contrast: Contrast { Standard, More }`.

## The role table

[roles.rs](../crates/platform/src/system_colors/roles.rs) has one table per target: each role's OS name for light and
dark, and the fixed value used when the OS has no colour by that name (Android before API 31, a desktop without a
portal, an older browser). A pure `resolve` reads it; the target's shell only answers "what is this name now".

| Target | Names read (shell) | Change signal | Contrast |
|---|---|---|---|
| macOS | `NSColor` semantic names (react-native-macos), sRGB inside the view's effective appearance ([macos.rs](../crates/platform/src/system_colors/macos.rs)) | `NSSystemColorsDidChangeNotification`, accessibility display options, appearance | `accessibilityDisplayShouldIncreaseContrast` |
| iOS | asset catalog, then `UIColor` semantic names (RN `RCTConvert`), resolved with the view's trait collection ([ios.rs](../crates/platform/src/system_colors/ios.rs)) | gpui_platform_ios's trait change (style and contrast) | `accessibilityContrast` |
| Android | resource paths through `ColorPropConverter.java` (RN, ported): Material 3's dynamic `system_*` colours ([android.rs](../crates/platform/src/system_colors/android.rs)) | `onConfigurationChanged` and `UiModeManager.addContrastChangeListener` (API 34, `SystemColors.watchContrast`) → the window's appearance (parallax-android) | `UiModeManager.getContrast()` (API 34) |
| Windows | `UISettings` colour types and element colours, WinUI resources (RNW's resolver, [windows_names.rs](../crates/platform/src/system_colors/windows_names.rs)) | `UISettings::ColorValuesChanged` (background thread, sent to the foreground) | `SPI_GETHIGHCONTRAST` |
| Linux | the portal's `org.freedesktop.appearance` `accent-color` via ashpd; libadwaita's named colours otherwise ([linux.rs](../crates/platform/src/system_colors/linux.rs)) | `SettingChanged` | portal `contrast` |
| Web | CSS system colours from a probe element in the window's colour scheme ([web.rs](../crates/platform/src/system_colors/web.rs)) | `prefers-contrast` and `prefers-color-scheme` | `prefers-contrast: more` |

Each shell signals a task through a channel and the snapshot is read on GPUI's foreground; no global state. A window
of GPUI's test platform has no OS behind it (its native handle is `NotSupported`): fixed values, no watcher. On Linux
the first call has the fixed accent; the portal's answer follows in the next call. Browsers fire no accent event, so
the web re-reads on appearance and contrast changes.

To add a role: a `SystemColors` field, a `Role` variant and a row in every table (the
`every_table_has_each_role_once` test checks). To add a name: a row in the target's name map (`apple_names.rs`,
`windows_names.rs`); Android and the web take any resource path or CSS colour.

## Android dark mode

parallax-android reports each Activity's `Configuration.uiMode` (RN's `UiModeUtils.isDarkMode`) from the view's
constructor and every configuration change; the window's appearance changes only when it differs (RN's
`AppearanceModule.onConfigurationChanged` rule), and GPUI's appearance observers run.

## Tests and checks

- Pure rows: `cargo test -p parallax-platform system_colors` (role tables, resolve, Apple name rule, RNW resolver,
  CSS, portal and Android contrast converters, `DynamicColor`); Java: `scripts/java-test.sh testDebugUnitTest
  --tests '*SystemColorsTest*'` (`ColorPropConverter`, `isDarkMode`, contrast).
- [examples/widgets](examples-widgets.md) shows the accent and label beside the theme switch and every role on the
  Colour screen, and logs each snapshot (`widgets: system colours …`).
- Linux, live: [system-colors-checks.sh](../scripts/system-colors-checks.sh) runs the demo in headless Weston with
  [portal-mock.py](../scripts/portal-mock.py) serving Settings, changes the accent, contrast and colour scheme, and
  checks the screenshots and snapshots. Run it in the headless Weston container (it needs Weston's build).
- Web, live: `system-colors-checks.sh web` ([system-colors-web.mjs](../scripts/system-colors-web.mjs)) switches
  Chromium's emulated `prefers-color-scheme` and `prefers-contrast` and waits for a snapshot showing each.
- macOS: `cargo test -p parallax-platform system_colors` on a Mac resolves names under AppKit's Aqua and DarkAqua
  appearances (no window server). iOS: run the demo on a simulator and switch `xcrun simctl ui <udid> appearance` and
  `increase_contrast`.
- Windows: `scripts/system-colors-windows-check.sh` (CI `essentials windows`) changes the accent live (the Explorer\Accent
  registry values, then `WM_SETTINGCHANGE` "ImmersiveColorSet") under the running widgets demo and checks its snapshot
  log and its Accent chip pixels (the old accent may not fill a 20 px row or column: ClearType text fringes match it).
- Android: the contrast level is no configuration change; `SystemColors.watchContrast` (`UiModeManager`'s contrast
  listener, API 34) tells the window's appearance observers. Robolectric: `SystemColorsTest.watchContrast_rows`.

Ledgers: [third_party/react-native/PORTED.md](../third_party/react-native/PORTED.md).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
