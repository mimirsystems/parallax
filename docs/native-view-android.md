# Native views on Android

`NativeView` on Android ([native-view.md](native-view.md) is the shared design): the app's `View` or `SurfaceControl`
sits under GPUI's surface and shows through the hole the wgpu renderer cuts (patch
[0047](../patches/0047-wgpu-native-view-hole.patch)). No fork patch: it is all in parallax-android —
[native_view.rs](../crates/android/src/native_view.rs) decides, Java's
[NativeViews](../crates/android/java/io/github/xuckless/parallax/NativeViews.java) acts. How each kind of view is
hosted, and what each costs: [native-view-android-hosting.md](native-view-android-hosting.md). The checks:
[native-view-android-checks.md](native-view-android-checks.md).

## Using it

1. Build the view with the Activity: `parallax::android::with_activity(window, |env, activity| …)`.
2. `NativeView::new(ptr, window, cx)`, `ptr` a JNI reference to one of
   - a **`SurfaceControl`** with a buffer (API 29+), rendered through `new Surface(control)`: video, a browser
     engine's frames, camera. Its buffer size follows the element (in pixels);
   - any parentless **`View`**: a `WebView`, a `MapView`, an ordinary `SurfaceView` (API 28's surface);
   - a `View` wrapped by **`parallax::android::in_surface(env, &view)`** (API 34+; an ordinary `View` below): drawn in
     a surface of its own that moves in step with GPUI's frame. For views without text input (video, a map).
3. Touches: the view's style says whose they are ([native-view-style.md](native-view-style.md#pointer-input)). With
   `PageOnly`, the default, GPUI takes them all: the view's element hears them, positions relative to
   `view.bounds(window)`. With `ViewOnly` each gesture (and mouse wheel turn) that *starts* on the view, no GPUI element
   over it there, goes to the `View` alone, offset into its coordinates.
   `SharedWithPage` shares the gesture: the `View` has it, taps included, while GPUI's core
   (patch [0186](../patches/0186-native-view-touch-arena.patch)) decides each finger by the axes the view keeps and what
   scrolls around it. Once GPUI wins one, the `View` gets `ACTION_CANCEL`, for all its fingers, and the rest is GPUI's.
   A `View` keeps its drag by `requestDisallowInterceptTouchEvent(true)`, as every Android scroller does: GPUI's
   touches are then cancelled, unless the `View`'s scrollers are at their end that way (`NativeViewScrollers`, ported from
   AndroidX's `ViewPager`): the page goes on there. A mouse's gesture is the `View`'s alone. A wheel's scroll goes to who
   can follow it, as GPUI's core says ([native-view-style.md](native-view-shared-input.md#scrolls-over-a-shared-view)).
4. Android focus (keys, the IME) and GPUI's move together, as Flutter's platform views do. A `View` that takes Android
   focus by itself (a text field or a page when tapped; not a switch) gets its handle focused, so a GPUI field loses
   focus. GPUI focusing the handle (a tap it hears on the element, `window.focus(&view.focus_handle(cx), cx)`) gives the
   `View` Android focus. When GPUI focuses anything else, GPUI's view takes it back and the `View`'s keyboard closes.
   Back always goes to GPUI first (`on_back_gesture`); unclaimed, the Activity's back follows.
5. `view.set_background(colour)` paints the underlay: what shows where a view has not caught up with its hole.

[examples/native-view](../examples/native-view/) ([android.rs](../examples/native-view/src/android.rs)) does all of
this (`--es view control|view|hosted` picks the surface's kind, `--ez animate true` moves its slot every frame,
`--ez stack true` shows two overlapping views in place of the WebView; [examples-native-view.md](examples-native-view.md)).

## What happens

| Event | Java does |
|---|---|
| first `NativeView` attached (or at creation, where the app's manifest has the `<meta-data>` `io.github.xuckless.parallax.NATIVE_VIEWS`) | GPUI's `SurfaceView` goes `setZOrderOnTop(true)` + `TRANSLUCENT` (posted: the format change recreates GPUI's surface, and the renderer re-attaches as after Home); back to opaque and below the window when the last one goes |
| first frame showing a view on GL (API 30+) | the renderer is rebuilt on Vulkan, keeping its atlas: GL surfaces have no alpha ([hosting](native-view-android-hosting.md#gl-and-vulkan)) |
| `View` attached | added `GONE` to the underlay, a `FrameLayout` under GPUI's view in the Activity's content |
| `SurfaceControl` attached | reparented under GPUI's surface, under GPUI's buffer; again on every new GPUI surface |
| the Activity goes | its views are let go on its thread: a surface of a view's own is a window Android keeps, and the Activity with it, until it is released |
| a frame moves / resizes / restacks / shows / hides views | one JNI call before the renderer draws: `View`s get a translation, Z and clip bounds (and layout only for a new size) or `GONE`; a scroll group moves as one ([groups](native-view-android-groups.md)); `SurfaceControl`s get position, layer, crop (API 33+) and visibility in a transaction applied with GPUI's next buffer (`applyTransactionToFrame`, API 34+; at once on 29–33) and their buffer size at once |
| Android focus moves | `NativeViews.followFocus`: a `View` that has it becomes [TextInputPlugin](../crates/android/java/io/github/xuckless/parallax/TextInputPlugin.java)'s input target (GPUI's view offers the IME nothing, a blurred GPUI field doesn't hide the keyboard), one that lost it stops being it and the keyboard closes; then GPUI hears which (`on_native_view_focused`) |
| GPUI focuses a view's handle, or something else | the part of the `View` that had it before, or its first or last for Tab, requests focus, or GPUI's view does; a `View` that isn't shown yet is asked once it is |
| Tab leaves the last part of a `View` | `NativeViewSlots.focusSearch` answers "nowhere" and GPUI goes on to its next Tab stop ([native-view-focus.md](native-view-focus.md)) |
| a `View` of the app around an island takes focus | GPUI's window turns inactive: its field blurs |
| the focused `View` is hidden | GPUI's view takes focus, so keys and Back reach GPUI |
| Back while a `View` has focus | the underlay hands it to GPUI's view first (`KeyboardManager`, as without views) |
| touch down, wheel turn | `NativeViewTouchDispatcher` (React Native's `JSTouchDispatcher`, ported) asks Rust's hit test (`on_hit_test_native_view`) and the view's touch mode; the gesture goes to that view until up or cancel, besides GPUI or instead of it, or until GPUI wins it. Fingers on several views, or a view and the page, are a gesture each: `MotionEventSplitter` gives each its own pointers, as a ViewGroup does |
| a mouse hovers | GPUI hears it, and the view it is over, if that takes touches: a web page learns from it what a wheel would scroll |

Frames that change no placement call nothing, so the view's own frames never wake GPUI.

## Limits

- A plain `View` moves with the window's frame, not GPUI's: while it moves every frame the hole may lead by a frame
  (`in_surface` hosting and, on API 34+, scroll groups move in step, at the cost of focus and the IME).
- A `SurfaceControl` clipped by a content mask shows whole on API 29–32 (no crop before 33).
- While a `View` has focus, keys reach it directly: GPUI's key bindings don't see them (Back excepted).
- Accessibility: a `View` is read in place by TalkBack; a `SurfaceControl` or an `in_surface` View only through a
  graft ([android-a11y.md](android-a11y.md#native-views)).

## Tests

[native_view_placement.rs](../crates/android/src/native_view_placement.rs): placements (with layer and clip) reach
Java only when they change, and the background as a colour int (the rules are the core's,
[native-view-placement.md](native-view-placement.md)); [backend.rs](../crates/android/src/backend.rs): when a GL
renderer moves to Vulkan (host `cargo test -p parallax-android`). Robolectric ([android-tests.md](android-tests.md)):
`NativeViewTouchDispatcherTest`, one row per gesture and wheel rule per touch mode; `NativeViewsTest`, focus,
stacking, clip and accessibility-importance rows.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
