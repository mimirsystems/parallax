# Native islands on Android

Part of [native-islands.md](native-islands.md). The backend: [android.md](android.md).

## Using the library

`cargo parallax build android [--release] --native-islands-package` in the app crate writes a Maven repository,
`target/parallax/android-native-islands/<crate>/repo`, with one AAR: the `.so` per ABI, Parallax's Java,
`ParallaxNativeIsland`, and every plugin's Java, Kotlin, resources, permissions, `<application>` fragment and keep
rules. Maven libraries are in its POM. No key, icon or splash: those are the host's. After Flutter's `build aar`;
source: [android.rs](../crates/cli/src/android.rs) (`LIBRARY_FILES`).

```groovy
repositories { maven { url = uri('<path>/repo') } }             // settings.gradle
implementation '<app.id>:<crate name>:<app.version>'            // the app module
```

The host needs `minSdk` 28 or more, Kotlin 2.1 or newer (the AAR is built with 2.2.10), and an `app.id` unlike its own
`namespace`. Debug and release builds replace each other in the repository. Compose is always among the dependencies.
Its manifest sets, as [the example's](../examples/native-islands/hosts/android/app/src/main/AndroidManifest.xml):

| Where | What | Without it |
|---|---|---|
| `<application>` | `android:enableOnBackInvokedCallback="true"` (the host's own back code then goes through `OnBackInvokedDispatcher` or androidx's) | Android 13 to 15: back leaves the page while an island has a sheet open |
| `<activity>` | `configChanges`, the example's list | A rotation recreates the Activity, and its islands start anew |
| `<activity>` | `android:supportsPictureInPicture="true"` | An island's video has no picture in picture |

## What assumed GPUI owns the app

| Was | Now |
|---|---|
| `ParallaxActivity` loads the library and `JNI_OnLoad` (from `android_main!`) binds the natives | `ParallaxNativeIslandView` loads it and calls `nativeIslands`, which `native_islands!` defines ([embedded.rs](../crates/android/src/embedded.rs) `load_into_host_app`) |
| `ParallaxSurfaceView` was the view and all its input code | [ParallaxViewDelegate](../crates/android/java/io/github/xuckless/parallax/ParallaxViewDelegate.java) has the code, for that view and for `ParallaxTextureView` |
| The app's `open_window` opens each Activity's window | An island brings its own opener (`open_window_with`), run on its first surface |
| Plugins and dialogs cast the Activity to `ParallaxActivity` | [ParallaxActivityHost](../crates/android/java/io/github/xuckless/parallax/ParallaxActivityHost.java): that Activity itself, or a headless fragment added to any other, which hears its lifecycle and results ([plugins-android.md](plugins-android.md)) |

## How an island runs

- [ParallaxNativeIslandView](../crates/android/java/io/github/xuckless/parallax/ParallaxNativeIslandView.java) is a
  `FrameLayout`. Each island has an Activity id of its own in Rust, which the view walks through the real Activity's
  lifecycle. `ParallaxNativeIsland`
  ([Kotlin](../crates/parallax/android/kotlin/io/github/xuckless/parallax/ParallaxNativeIsland.kt)) wraps it.
- **A texture, not a surface.** With native views under it, a `SurfaceView` goes above the whole window and ignores the
  page's clips and rounded corners. `ParallaxTextureView` (Flutter's `FlutterTextureView`) draws in the page's order.
- **Where it is** comes from a pre-draw listener: every scroll and animation draws, an idle page does not. An island
  out of sight gets no vsync, since a texture nobody draws takes no frames and GPUI would wait for it on the main thread.
- **Insets**: the island hears only the part of a bar or the keyboard that covers it.
- **Back** goes to the island while it handles it (an open sheet), without the predictive preview.
- **A view removed from the page** counts as out of sight, so the cap can close it; `closeIsland()` ends it.
- `ISLAND_ONLY` asks the parents not to intercept. The page's scroll wins otherwise, after its own slop.

## Limits

- A Compose page is one view to `ParallaxNativeIslandView`: an island clipped away inside it (not scrolled out of the
  window) still counts as in sight.
- Native views that need a surface of their own under GPUI's are refused, with a line in the log; the others work.
- Before Android 13 back reaches an island only as a key, while it has the focus.
- The host's own fragments must not clear the framework `FragmentManager`.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
