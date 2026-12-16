# Running without a window

Up: [facade.md](facade.md) · See also: [android-multi-window.md](android-multi-window.md),
[android-lifecycle.md](android-lifecycle.md), [app-opened.md](app-opened.md)

A push, a background task or a location change can start the app while nothing is on screen. The app's Rust side then
runs as always (its `launch`, globals, entities, timers and tasks), with no window. A window opens when the person
opens the app.

So an app keeps its setup and its window apart:

| Target | Entry point | `launch` | `open_window` |
|---|---|---|---|
| Android | [`android_main!(launch, open_window)`](../crates/parallax/src/lib.rs) | once per process: the first Activity's first surface, or earlier from `ParallaxStartWithoutWindow` | each Activity's first surface |
| iOS | [`parallax::run_with_window_when_shown(launch, open_window)`](../crates/parallax/src/lib.rs) | when the app finishes launching, also in the background | the first `Foreground`: a scene connected |
| desktop, web | the same | at start | right after `launch` |

`parallax::app` and `android_app!` start this way. `parallax::run(launch)` still works: on iOS its `launch` now runs
before a scene connects, and a window it opens shows once the scene comes.

## Android

[ParallaxStartWithoutWindow](../crates/android/java/io/github/xuckless/parallax/ParallaxStartWithoutWindow.java)`.start(context)`
is for a plugin's Service, BroadcastReceiver or Worker. From any `Context` and any thread, it loads the app's library
(as the manifest's `parallax.lib_name` names it) and, on the main thread, calls `nativeStartWithoutWindow`. In Rust
that is `MainThreadHost::start_without_window` ([host.rs](../crates/android/src/host.rs)): `NotStarted → Running`
with the app's `launch` only. When an Activity shows later, its first surface finds the app running and runs just
`open_window` (`request_window`). Started already: nothing happens. Its shape follows expo's `TaskService`; nothing
of it is copied.

Both it and every Activity's create hand Rust the app's `Application` (`nativeApplicationContext`), which the shell
holds as a global ref for the process's life: never an Activity, which would leak. With no Activity shown,
`parallax::android::with_application` uses it, so a plugin's calls (a Live Activity, a widget's button) work in an app
started without a window.

## Windows

A WNS push for a closed MSIX app starts it with the manifest's push COM server. `parallax_push_notifications::started_by_push()`
is true then: skip `open_window`. `listen` hands the app the push that started it and completes Windows' deferral once the
handler returned, and the process quits if no window is open. Not run on a PC yet.

## iOS

GPUI ran its launch only when a scene connected, and iOS connects none in a background start. Patch
[0223](../patches/0223-ios-launch-without-scene.patch) runs it in `application:didFinishLaunchingWithOptions:`
instead. A window opened before the scene is made without one and attached when the scene connects
(`attach_to_scene`), as a reconnected scene's windows always were. `run_with_window_when_shown` waits for the first
`AppLifecyclePhase::Foreground`, which iOS sends right after a scene connects, so it never makes a window in the
background.

The OS gives a background start about 30 seconds; how long a cold start takes inside it is not measured yet.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
