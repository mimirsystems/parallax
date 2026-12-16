# Android multi-window

Each `ParallaxActivity` owns one GPUI window (owner decision): two of the app's Activities side by side in
split screen both draw and both take touch and text. All windows run on the one Android main thread, as desktop GPUI's
windows share one thread. The lifecycle behind it: [android-lifecycle.md](android-lifecycle.md); each window's
surface: [android-surface.md](android-surface.md). Rules: [AGENTS.md](../AGENTS.md) (Explicit state).

## The pieces

- **App side** (`Shell` in [host.rs](../crates/android/src/host.rs)): the lifecycle of every live Activity, the
  shared wgpu `GpuContext` (every window's renderer draws with it, as on GPUI's other wgpu platforms) and a map of
  Activity id → `ActivityWindow`. The map's keys follow the lifecycle's live Activities, set after each transition in
  `Shell::lifecycle`: `onCreate`'s new Activity gets a window, and one the lifecycle no longer holds (`onDestroy`)
  loses it and its GPUI window closes (`on_close`, so GPUI drops it on its next turn).
- **Window side** ([activity_window.rs](../crates/android/src/activity_window.rs)): one Activity's surface state
  machine, metrics (size, density, touch slop, insets), pointer and keyboard state, IME session, haptics and GPUI's
  callbacks. Where its GPUI window is, one enum with one transition function, `Gpui::next` in
  [gpui_window.rs](../crates/android/src/gpui_window.rs): `Waiting → Requested → Open → Finishing`; the renderer
  lives only in `Open`.
- **Routing.** Java tags every native call with the id `nativeActivityCreated` gave the Activity. `with_window` in
  host.rs hands surface, frame, inset, touch, key and text-input calls to that Activity's window; a destroyed
  Activity's late calls find none and are dropped (a key goes back to Android unhandled).
- **Lifecycle.** Each window's `is_active` and `visibility` follow its own Activity's stage; the app's phase
  (`on_app_lifecycle`) follows its most foreground Activity, so focus moving between the two halves of a split screen
  is `Inactive`, then `Active`. `Platform::active_window` is the resumed, focused Activity's window.

## Opening a window

The app hands `android_main!(launch, open_window)` two functions, both required, so no Activity can fall back to
a hidden default. `launch` runs once per process, as desktop GPUI's launch does: it binds keys and sets globals.
`open_window` opens one window and is the one path for every Activity (the first, split screen, a deep link, a
relaunch after the last Activity was destroyed in the same process), as a desktop app opens a window from a reopen
callback:

1. The first Activity's first surface starts GPUI (`run_embedded`: `launch`, then `open_window`) and replays the
   phases it missed.
2. A later Activity's first surface runs `open_window` in the running app.

Before either the window moves `Waiting → Requested`; `Platform::open_window` binds the newest `Requested` window
(`Requested → Open`) and builds its renderer on the Activity's surface. GPUI opens windows asynchronously, so
`Platform::open_window` runs on the executor's next turn, not inside the app's `open_window`; an `open_window` that
opens no window leaves the Activity black (logged once the open task has had its turn); opening a window with no Activity waiting is `Error::NoActivityForWindow`, since
Android opens windows only through Activities.

The facade's `parallax::android_main!` applies the behaviour table before `launch` ([behaviour.md](behaviour.md)).
On desktop the same app runs `parallax::run(|cx| { launch(cx); open_window(cx) })`, as hello does.

## Closing a window

`onDestroy` closes the Activity's window: its view state goes with it, as a desktop window's does. Rotation and other
handled configuration changes keep the Activity (manifest `configChanges`), so they keep the window.

When the app closes its own window (`window.remove_window()`), GPUI drops it, which drops the renderer, and the
Activity finishes at once (`Open → Finishing`): Rust calls the ported `PlatformPlugin.popSystemNavigator` (Flutter's
`SystemNavigator.pop`, `Activity.finish()`) over JNI, whatever the Activity's stage, so one closed while paused or
stopped leaves Recents then too. No empty Activity stays on screen; the other Activities and their windows keep
running.

This is `AndroidWindow`'s `Drop`, the one `Drop` that does more than free a resource ([window.rs](../crates/android/src/window.rs)):
an accepted exception to AGENTS.md's "No hidden behaviour", because upstream's macOS and iOS windows close on drop
too, and apps rely on it.

## Touch slop

Each view reports its own density and touch slop. A moved slop calls the facade's `TouchSlopChanged` hook with that
Activity's window (`None` before it opens): the app's tuning (for windows opened later) and that window's own are
retuned.

Checking it on an emulator: [android-multi-window-check.md](android-multi-window-check.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
