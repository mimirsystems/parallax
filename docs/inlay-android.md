# Inlays on Android

The Kotlin side of [inlays](inlay.md). Generated bases and the contract: [inlay-generated.md](inlay-generated.md). Where
the views go and who gets their touches: [native-view-android.md](native-view-android.md); lists of them:
[native-view-android-groups.md](native-view-android-groups.md).

| File | What it holds |
|---|---|
| [host/android.rs](../plugins/inlay/src/host/android.rs) | The Rust end: binds `Host` on first use through the app's class loader, registers its native, keeps each view's global reference |
| [Runtime.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/Runtime.kt) | `Host` (create, apply, measure), `InlayObject`, `InlayView`, `SizeLimits`, `ScreenProximity` |
| [Wire.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/Wire.kt) | `WireReader` and `WireWriter`, byte for byte [value.rs](../plugins/inlay/src/value.rs) |
| [PictureForGlass.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/PictureForGlass.kt) | What glass over a view refracts: [inlay-android-glass.md](inlay-android-glass.md) |
| [ComposeInlayView.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/ComposeInlayView.kt) | The view of a kind written in Compose |
| [Activities.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/Activities.kt) | What an Activity carries: lifecycle and saved-state owners, one recomposer, the prototypes that measure |
| [Material.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/Material.kt) | `InlayMaterialTheme(tintColor)`: dynamic colour on Android 12+, light or dark by the app's theme, as `ComposeInlayView` sets the configuration; `strokedSvgPath(path)` |

The kinds are one file each: [controls](../plugins/inlay-controls/android/kotlin/io/github/xuckless/parallax/controls/),
[chrome](../plugins/inlay-app-bars/android/kotlin/io/github/xuckless/parallax/chrome/).

## How it works

- **Without the Kotlin, it still runs.** A missing class makes `supports` false and the fallbacks draw.
- **One JNI call per frame.** The batch is lent as a direct `ByteBuffer`; the call returns the ids it destroyed, whose
  references Rust then drops; when the call throws, Rust asks `liveIds` and drops the references of every other inlay.
  Events come back through `nativeEmit` from any thread.
- **Measuring** asks one prototype per kind and Activity, never a live view. Its composition starts over for each
  question, because Compose recomposes a live one only on the next frame.
- **Units.** Kotlin counts device pixels. Rust converts limits and sizes, `requestSize` converts its report.
- **Contexts.** A view is built with its window's Activity, an object with the application.
- **Composition** ends with the inlay, not with its window: a scroll group may move the view to a surface of its own
  and back. So owners and recomposer are set on the view, and shared by the Activity.
- **No blink.** The plugin declares `io.github.xuckless.parallax.NATIVE_VIEWS`
  ([application.xml](../plugins/inlay/android/application.xml)), so GPUI's surface is made translucent at once.

## Writing a kind

```kotlin
class SwitchInlay(context: Context) : SwitchInlayBase(context) {
    private var shown by mutableStateOf(false)                  // not `isOn`: its setter would clash with setIsOn

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) { Switch(shown, { shown = it; sendToggledEvent(it) }, enabled = props.enabled) }
    }

    override fun setIsOn(isOn: Boolean) { shown = isOn }
}
```

- The content runs again after every change, so it reads `props` directly. What the person changes in place is a
  `mutableStateOf` the setter sets. Send only what the person did, and only a value that differs.
- `remember` is dropped when a pooled view changes hands: an open menu or a scroll position belongs there.
- **`staysInActivityWindow`**: override it to `true` for a kind that takes text or anchors a popup, menu or tooltip to
  itself. In a scroll group's surface that popup opens under GPUI's drawing, out of reach
  ([why](native-view-android-groups.md#input-focus-accessibility)). Dialogs are fine.
- Content that grows by itself resizes its inlay: `ComposeInlayView` reports the height, at most once a frame.
- A view in plain Android widgets overrides `view` with it, and `measure` if its own is not the size to ask for.
- A `sized_by_native_view` kind is also measured with no width limit (`SizeLimits.width` null: in a GPUI row). Compose
  throws for a sideways scroller there, and for a layout that takes the whole width, so such a kind's `measure` puts a
  limit in: the inline `date_picker` Material's 360 dp, the `tab_bar` its window's width.

## What to know

- The view is under GPUI, so its see-through pixels show the window, not the row behind: the corners of a switch, and
  the room Material leaves around a small control (a touch target is 48 dp). The theme's `background` fills them, or the
  inlay's `.background_color(…)` where it sits on another colour. It is the view's own background, so it moves with the
  view into a scroll group's surface, and a pooled view changes it with its next inlay. A kind whose `view` is itself a
  `TextureView` (which throws) or a `SurfaceView` (which would be covered) must override `setBackgroundColor`: in an app
  with a theme every inlay gets one.
- A kind whose whole view is one rounded shape says so (`android_corner_radius`, [inlay-specs.md](inlay-specs.md)), and
  its hole is cut to that: the app shows right up to it, and no block stands around a floating button. The hole ends at
  the shape, so a shadow is cut off. `.corner_radii(…)` on the inlay wins.
- The `drags_kept_by_view` of a kind's spec are kept from the list around it. A kind that finds out only during the drag
  calls `view.parent.requestDisallowInterceptTouchEvent(true)`, as Android's own scrollers do
  ([who gets a touch](native-view-android.md#using-it)).
- `button`'s `glass` is the tonal button. `stepper` and `toolbar` are built from Material parts: stable Material 3
  (1.4, from the BOM) has no stepper, and its floating toolbar is not in it yet. The toolbar is one capsule around all
  its groups, because a hole is one shape. `color_picker_button` opens an HSV picker, because Android has none.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
