# Android backend

[`parallax-android`](../crates/android/src/lib.rs) runs GPUI on Android. Rules: [AGENTS.md](../AGENTS.md) (Android glue, Android threading, Renderer).

## How it fits together

- **Activity → JNI → Platform.** [`ParallaxActivity`](../crates/android/java/io/github/xuckless/parallax/ParallaxActivity.java)
  reads `parallax.lib_name` from `<application>` meta-data, `System.loadLibrary`s the app, sets edge to edge and shows
  [`ParallaxSurfaceView`](../crates/android/java/io/github/xuckless/parallax/ParallaxSurfaceView.java), whose input,
  insets and frames are [`ParallaxViewDelegate`](../crates/android/java/io/github/xuckless/parallax/ParallaxViewDelegate.java)'s,
  shared with the view of a [native island](native-islands-android.md). The app's
  `JNI_OnLoad` binds the view's static natives from one table (`natives` in [host.rs](../crates/android/src/host.rs)).
  On the first surface, `host.rs` builds the platform ([platform.rs](../crates/android/src/platform.rs)) and starts
  GPUI with `Application::run_embedded`; the app's `launch` runs, then its `open_window` opens that Activity's window
  ([window.rs](../crates/android/src/window.rs)). Each Activity has its own window: `launch` runs once per process,
  `open_window` once per Activity ([android-multi-window.md](android-multi-window.md)).
- **Main thread only.** All JNI calls, GPUI and the renderer run on the Android main thread. They find their state in
  one thread-local, `MainThreadHost` in `host.rs` (why: static JNI methods carry no user pointer), and each
  Activity's window by the id Java tags every call with.
- **Looper dispatcher.** [dispatcher.rs](../crates/android/src/dispatcher.rs): main-thread runnables go into GPUI's
  priority queue (`PriorityQueueSender`/`Receiver`, which GPUI
  exports on Android too); an eventfd registered with `ALooper_addFd` wakes the Looper, which drains it. Workers and one timer thread as on Linux.
- **Frames.** `Choreographer` calls `nativeFrame` every vsync between `onResume` and `onPause`; GPUI draws if dirty,
  then Java pulls GPUI's framework calls (`nativeFrameworkCalls`: text input, [android-text-input.md](android-text-input.md), and haptics, [haptics.md](haptics.md)) and runs them. The loop parks when a tick
  presents nothing and GPUI asked for nothing more ([frame_demand.rs](../crates/android/src/frame_demand.rs), as
  X11's refresh timer parks): input, insets, surface events and GPUI's frame waker post the next vsync again.
- **Layout direction.** The view resolves the OS direction (`Configuration.getLayoutDirection()`, the first
  locale's for INHERIT/FIRSTSTRONG) and sends it at construction and on every configuration change; the facade
  sets the widgets' `LayoutDirection` global from it at launch and follows later changes.
- **Surface state machine** (one per Activity's window). [surface.rs](../crates/android/src/surface.rs): `Surface::{None, Ready(window), Recovering, Lost}`,
  one `next(state, event) → (state, action)` for the `SurfaceHolder` callbacks, vsync frames and recovery outcomes.
  The shell applies the action: `replace_surface` on a new window (Home → back), `unconfigure_surface` before Android
  destroys it, device recovery after device loss. Tested row by row on the host (`cargo test -p parallax-android`).
- **Renderer table.** `Device::backends` ([backend.rs](../crates/android/src/backend.rs)): Vulkan then GL; GL first on
  virtual devices (`ro.hardware` `ranchu`, `goldfish`: the emulator, whose Vulkan drew black on API 33 and whose GL is
  16-bit, wgpu's EGL config; `cutf_cvm`, `vsoc`: Cuttlefish; `vbox86`: Genymotion), read once at startup.
  `parallax::android::gpu_backends()` gives the row to apps' own wgpu renderers ([plugin-3d.md](plugin-3d.md)).
  The first that configures the surface seeds the shared `GpuContext`, at startup and after device loss
  ([android-surface.md](android-surface.md#device-loss)). Made on the main thread ([renderer.rs](../crates/android/src/renderer.rs)).
- **Lifecycle.** Activity callbacks, focus and trim-memory go through one state machine
  ([lifecycle.rs](../crates/android/src/lifecycle.rs)) to upstream's `on_app_lifecycle`, `on_memory_warning`, window
  activity and visibility; `onDestroy` is `Disconnected`. Details: [android-lifecycle.md](android-lifecycle.md).
- **Insets.** The view sends `systemBars | displayCutout` and `ime` insets in pixels; GPUI reads them through
  `Window::insets()` and gets `on_insets_changed`. API 28–29 has no `ime` type: the view sends the system-window
  insets and the cutout, and a keyboard-sized bottom inset (Flutter's `guessBottomKeyboardInset`) as the `ime` one.
  The keyboard reaches those insets only with the manifest's `adjustResize` (Flutter's app template's).
- **Clipboard.** Plain text through the ported `PlatformPlugin` over JNI: [android-clipboard.md](android-clipboard.md).
- **Rotation** keeps the Activity (manifest `configChanges`, as Flutter); [a new surface](android-surface.md#resize). Android's default focus highlight is off: it greyed the whole frame out of touch mode.
- **Touch.** `onTouchEvent` → Flutter's `AndroidTouchProcessor` (ported Java) packs a pointer data packet →
  `nativeDispatchPointerDataPacket` → [pointer.rs](../crates/android/src/pointer.rs) decodes it into upstream
  `TouchEvent`s for `Callbacks::input`; upstream turns a tap into a click. Details: [android-touch.md](android-touch.md).
- **Native views.** The app's `View` or `SurfaceControl` under GPUI's surface, through the renderer's hole:
  [native-view-android.md](native-view-android.md).
- **Fonts.** At startup the platform reads `/system/etc/fonts.xml`, memory-maps the system fonts into upstream's
  `CosmicTextSystem` and orders CJK by the app's current locales. Details: [android-fonts.md](android-fonts.md).
- **Keys.** `dispatchKeyEvent` → Flutter's `KeyboardManager` and `KeyEmbedderResponder` (ported Java) →
  `nativeDispatchKeyData` → [keys.rs](../crates/android/src/keys.rs): key, modifier and back events. Details: [android-keys.md](android-keys.md).
- **OS settings.** Java's `AccessibilityInfoModule` (React Native's, ported) sends the animation scales;
  "Remove animations" becomes `App::reduce_motion` ([os-settings.md](os-settings.md)).
- **Accessibility.** The view's `AccessibilityNodeProvider` and TalkBack's hovers → AccessKit's Android adapter (ported)
  over GPUI's AccessKit tree; the font scale is GPUI's text scale factor. Details: [android-a11y.md](android-a11y.md).
- **Text input.** Flutter's `TextInputPlugin` and `InputConnectionAdaptor` (ported Java) serve the IME; GPUI's `InputHandler` answers on the same thread
  ([text_input.rs](../crates/android/src/text_input.rs)), IME edits synchronously, GPUI's changes after each frame. Details: [android-text-input.md](android-text-input.md).

The app's entry point and running it on the emulator: [android-entry-point.md](android-entry-point.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
