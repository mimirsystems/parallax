# Glass over an inlay on Android

**In short:** glass you draw over a video, a web page or a switch bends what is under it. While glass is there, Android
copies the view, small, up to 30 times a second. Without glass nothing runs.

GPUI can't see the view: it lies behind a hole in GPUI's surface. So it needs a picture of it
([live-images.md](live-images.md)). You do nothing for that: every inlay gives its own.

```rust
div()
    .child(Inlay::new("film", VideoView::new(player)).size_full())
    .child(div().absolute().rounded(px(36.)).backdrop(BackdropMaterial::clear())) // bends the film
```

## How the picture is made

[PictureForGlass.kt](../plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/PictureForGlass.kt), one way for
all kinds: `PixelCopy` into a bitmap of the size the glass asks for. The GPU scales it.

| What the view draws into | Copied by |
|---|---|
| the Activity's window: web, PDF, controls, anything in a `TextureView` | `PixelCopy` of the window |
| a scroll group's surface (API 34+, [groups](native-view-android-groups.md)) | the same, by `PixelCopy.Request.Builder.ofWindow(view)`, which finds the window the view is in |
| a `SurfaceView` in it: video, and camera and map where they use one | `PixelCopy` of that surface, drawn behind the window's copy, so a player's controls stay on top |

A window's copy is that window's own surface. GPUI's surface is another one above it, so neither the glass nor anything
else the app paints is ever in the picture.

- **When.** A window's drawing is heard before each frame (`onPreDraw`): if this view is in what changed, it is copied
  once that frame is in the surface. A `SurfaceView`'s producer tells nobody, so it is looked at 30 times a second, and
  4 times once it showed the same ten times in a row.
- **Not twice.** One copy is under way at a time; what changes meanwhile makes one more. The same pixels again don't
  wake GPUI.
- **Off the main thread.** Before Android 14 `PixelCopy` waits for the GPU on the thread that asks. A thread of its own
  asks, and hands the pixels to Rust, which turns RGBA to BGRA.
- **Cut views.** Only the part inside the window is copied, and Rust is told which part that is.

## What it costs

Android 15 emulator, hardware GPU, clear glass over a 1018 × 572 pixel view (a picture of half that), optimised build:

| | |
|---|---|
| Main thread, per picture | 0.04 to 0.09 ms, and 0.01 ms for each frame the window draws |
| Copying thread, per picture | 1 to 22 ms, nearly all of it waiting for the GPU; 0.1 to 0.4 ms hands the pixels over |
| GPUI | one present per new picture, 24 to 31 a second |

A present with glass took about 10 ms of the main thread on that emulator, most of what the glass costs there. A phone
was not measured. An `AHardwareBuffer` would save only the hand over, so there is none.

## Where the glass has a plain colour

- **Protected video** (DRM in protected buffers): nobody may copy it. Logged once per view.
- **Inlays in a [native island](native-islands-android.md)**: GPUI draws into the window itself there, so a copy would
  have the glass in it.

`SurfaceView.setSecure(true)` alone is not protection here. The app may still copy such a surface, and glass over it
shows up in a screenshot. No kind of ours sets it. A kind of yours that does should have no glass over it.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
