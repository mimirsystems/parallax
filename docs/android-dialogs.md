# Android dialogs, links and file prompts

GPUI's `Window::prompt`, `App::open_url` and the file prompts (`prompt_for_paths`, `prompt_for_new_path` and their
`_filtered` forms from [patch 0128](os-dialogs.md)) on Android. Each `ParallaxActivity` holds three ported Java
modules; Rust ([services.rs](../crates/android/src/services.rs)) calls them over JNI and gets the answer later, on its
own looper turn, through `nativeDialogResult` / `nativePathsResult` with the token it opened the request under.

| GPUI | Java | Ported from | What the app gets |
|---|---|---|---|
| `prompt` | [DialogModule](../crates/android/java/io/github/xuckless/parallax/DialogModule.java) | React Native `DialogModule.kt`, `AlertFragment.kt` | the answer's index; a platform `AlertDialog`, no androidx |
| `open_url` | [UrlLauncher](../crates/android/java/io/github/xuckless/parallax/UrlLauncher.java) | Flutter `url_launcher_android` | an `ACTION_VIEW` intent; no app for it is logged |
| file prompts | [FilePicker](../crates/android/java/io/github/xuckless/parallax/FilePicker.java) | Tauri dialog plugin, Expo document picker | paths in the app's cache; `None` for back |

Ledgers: [react-native](../third_party/react-native/PORTED.md), [flutter](../third_party/flutter/PORTED.md),
[tauri](../third_party/tauri/PORTED.md), [expo](../third_party/expo/PORTED.md).

## Alerts

[dialog.rs](../crates/android/src/dialog.rs) decides the layout, a table tested on the host. Up to three answers go on
Android's buttons: the first answer (GPUI's default) is positive (`android:id/button1`), a Cancel answer negative
(`button2`), the rest fill the free buttons in that order (neutral is `button3`). More than three become a list, and
then `detail` is not shown (Android shows a message or a list, never both). Back or a tap outside picks the first
Cancel answer; an alert without one cannot be dismissed. The level has no Android form. A second alert dismisses the
first, which answers its Cancel (or nothing). An Activity being destroyed dismisses its alert.

## File prompts

`ACTION_OPEN_DOCUMENT` / `ACTION_CREATE_DOCUMENT` on the newest Activity, one prompt at a time (a second answers
`Error::Busy`). Filters become MIME types: each filter's `mime`, then its `extensions` through `MimeTypeMap` (Tauri's
`parseFiltersOption`); one type is the intent's type, several go in `EXTRA_MIME_TYPES`; filter names are not shown.

- **Open:** each picked document is copied to `cache/DocumentPicker/<uuid>/<its display name>` (Expo's copy), on the
  main thread, so a very large file stalls the UI while it copies. Folders (`files: false`) are tree URIs, not paths:
  `Error::NotYet`. The app owns the copies; Android may clear the cache.
- **Save:** the path is an empty `cache/parallax-save/<uuid>/<name>`, not the document. An app that writes it calls
  `parallax::android::commit_saved_file(window, &path)` right after: it copies the file to the chosen document on
  the main thread and returns the copy's error (parallax-system's `save_file` does, and answers `Saved` only
  then). Otherwise a `FileObserver` on the file's directory copies it whenever the app closes it after writing
  (`CLOSE_WRITE`) or renames a file onto it (`MOVED_TO`: an atomic write), and can only log a failure. Writes after
  the Activity is destroyed are not copied. `directory` is ignored: the picker opens where it last was.
- Process death while the picker is open loses the answer (Flutter's `retrieveLostData`: later).

## Plugins

The same hook serves plugins: `ParallaxActivity.addActivityResultListener` / `addOnDestroyListener`
([plugins.md](plugins.md#activity-results)).

## Checks

Robolectric ([android-tests.md](android-tests.md)): `DialogModuleTest`, `UrlLauncherTest`, `FilePickerTest`,
`ActivityListenersTest`. Emulator, API 35 and API 28 (2026-12-03, a throwaway app; buttons found by
`android:id/button1..3` as appium-uiautomator2-server's `AlertHelpers` does):

| Step | API 35 | API 28 |
|---|---|---|
| Save / Don't Save / Cancel: button1, button2, button3 | 0, 2, 1 | 0, 2, 1 |
| four answers: list item D | 3 | 3 |
| OK / Cancel: back | 1 | 1 |
| open with a `txt` filter: the `adb push`ed file in DocumentsUI | cache copy, contents match | the same |
| open, back | `Ok(None)` | `Ok(None)` |
| save `c-check-out.txt`, app writes the path | Downloads file holds the text | the same |
| `open_url("https://example.com/…")` | Chrome in front | Chrome in front |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
