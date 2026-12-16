# System UI on Android

[parallax-system](system.md)'s Android side. GPUI's own hooks (`window.prompt`, the file prompts) are
parallax-android's ([android-dialogs.md](android-dialogs.md)), so `alert`, `pick_files` and `save_file` go through
them. The rest is the plugin's Java in
[android/java/…/system/](../plugins/system/android/java/io/github/xuckless/parallax/system/), declared in
`[package.metadata.parallax.android]` ([plugins.md](plugins.md)): cargo-parallax compiles it into the app, adds the
`<provider>` of [application.xml](../plugins/system/android/application.xml) and the keep rule.

| Call | Android UI | Ported from |
|---|---|---|
| `action_sheet` | the Activity's list dialog (parallax-android's `DialogModule`, `ParallaxActivity.dialogModule()`): one row per action, the `Cancel` action the negative button | React Native `DialogModule` (core) |
| `popup_menu`, `native_context_menu` | `PopupMenu` on a 1×1 anchor at the point ([MenuView](../plugins/system/android/java/io/github/xuckless/parallax/system/MenuView.java)); the context menu opens on a right click or GPUI's long press | react-native-menu `MenuView.kt` |
| `pick_date` | `DatePickerDialog`, `TimePickerDialog` with minute snapping; DateTime is the day, then the time | datetimepicker's Android modules |
| `share` | the chooser (`ACTION_SEND` / `SEND_MULTIPLE`), files as content URIs of the plugin's `FileProvider`; the chosen target through the chooser's `IntentSender` | React Native `ShareModule`, Expo sharing, share_plus `shareWithResult`, AndroidX `FileProvider` |
| `pick_images` | the photo picker (`ACTION_PICK_IMAGES`, API 33+ or SDK extension 2), else an OEM's, else `ACTION_OPEN_DOCUMENT` | image-picker `launchImageLibrary`, AndroidX `PickVisualMedia` |
| `pick_colour` | none: the widgets `ColorPicker` (route `Fallback`) | — |

Ledgers: [react-native-community](../third_party/react-native-community/PORTED.md),
[androidx](../third_party/androidx/PORTED.md), [react-native](../third_party/react-native/PORTED.md),
[expo](../third_party/expo/PORTED.md), [plus-plugins](../third_party/plus-plugins/PORTED.md).

## How a call runs

[android.rs](../plugins/system/src/android.rs) decides in pure functions (the sheet's rows and their indices, the
menu's JSON, civil time ↔ milliseconds, the tables of date modes and media types), then calls a static method of
[SystemUi](../plugins/system/android/java/io/github/xuckless/parallax/system/SystemUi.java) with the Activity of
`parallax::android::with_activity` and the presentation's token. Its natives (`nativeIndex`, `nativeMenuItem`,
`nativeDate`, `nativeShared`, `nativeFiles`, `nativeCancelled`, `nativeFailed`) are bound with `RegisterNatives` on
every call, so no `#[no_mangle]` symbol has to survive the app's link; each ends the presentation in
[pending.rs](../plugins/system/src/pending.rs). Results and destruction reach the modules through
`ParallaxActivity`'s listeners ([plugins-android.md](plugins-android.md)); request codes: share 8524 (Expo's), photos
13003 (image-picker's).

- **Dates** cross as milliseconds of the civil time read in GMT, so the dialogs show exactly the `DateTime` given;
  `min`/`max` bound the days the date dialog offers (passed in the device's zone, which `DatePicker` reads), and
  every mode clamps its answer to them (Android's time dialog has no bounds). Minute intervals that do not divide 60
  are 1.
- **Share** answers when the chooser closes: `Shared { target }` with the chosen app's component
  (`com.example/.Send` form, share_plus's `SharePlusPendingIntent`, a receiver the plugin's manifest declares), or
  `Dismissed` when none was chosen (a chooser action such as Copy, too). Files are copied into `cache/parallax-share/<uuid>/`,
  the provider's one root, on the main thread; each share first deletes the last share's copies and revokes their
  read grants (share_plus's rule), and refuses a file inside that root.
- **Photos** are copied into the cache by image-picker's single-thread executor; `PickedFile.name` is the name the
  picker gives (the photo picker names its own), `mime` its type.
- **Menus**: Android nests one level of submenus, so a submenu's separators and submenus are left out; a separator
  is a group divider. The menu shows once its anchor is laid out; a menu with no row to show (empty, separators or
  hidden rows only) answers a dismissal. The anchor view is removed once, when the menu closes or the Activity goes.
- An Activity destroyed while a dialog or menu is up dismisses it (the call answers a dismissal).

## Checks

Robolectric ([android-tests.md](android-tests.md)): `plugins/system/ci.sh` (CI's plugin job) runs
[android/java-tests](../plugins/system/android/java-tests/build.gradle), which compiles the plugin's Java beside
parallax-android's: `ShareModuleTest` (React Native's two cases + 8 rows), `FileProviderTest` (21 of AndroidX's 25),
`DateTimePickerTest` (9 of datetimepicker's Android end-to-end cases + 4 rows), `SystemUiTest` (the glue, MenuView and
image-picker, which ship no Android tests). Host: `cargo test -p parallax-system` (`sheet_layout_rows`,
`menu_json_rows`, `date_rows`, `table_rows`).

Device: `scripts/widgets-checks.sh --app system android` runs the table's `android` rows
([system-checks.md](system-checks.md)) after pushing `picked.txt` and `picked.png` to Download.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
