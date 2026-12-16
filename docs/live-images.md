# Live images

**In short:** `LiveImage` is a picture that keeps changing: a video, a camera, a game. A new frame shows without your
`render` running again. Given to a native view as its picture, it also lets glass over that view bend and blur it.

Most pictures in an app are still. A video is not: 60 times a second there is a new one, and nothing around it has
changed. Laying the page out again each time is wasted work, and so is a new image in the atlas for a picture nobody
sees twice. A live image is a frame on the wall whose picture you swap: the wall stays as it is.

Glass over a video had another problem. The video is the system's own view behind a hole in the window; GPUI can't read
it, so glass over it was a plain colour. Hand GPUI a small copy of what it shows and the glass has something to bend.

```rust
use parallax::gpui::{LiveImage, LiveImageFrame, live_image};

let video = LiveImage::new();                     // keep it; clones are the same picture
live_image(&video).size_full().rounded(px(12.))   // in render: sized and fitted as img() is

// Anywhere, on any thread, for each new picture. Rows are top down.
video.show(LiveImageFrame::bgra8(size, stride, bytes)?);
video.clear();                                    // nothing to show
```

## What a frame can be

Alpha is premultiplied in all of them. `frame.part(..)` shows a part of one, or mirrors it, without a copy.

| `LiveImageFrame::` | Where | Copies |
|---|---|---|
| `bgra8(size, stride, bytes)` | everywhere | one upload |
| `linear_f16(size, pixels, peak)`: linear light, 1 = SDR white, up to `peak` | everywhere | one upload; tone mapped on the GPU with [HDR images'](hdr-images.md) curve |
| `from_dmabuf(LiveImageDmabuf, hold)`: RGBA, BGRA, RGB10, NV12 or P010 | Linux on Vulkan | none; `hold` drops when the GPU is done with the frame |
| `from_web_source(video, canvas or bitmap)` | web | the browser's own, on the GPU |
| `from_cv_pixel_buffer`, `from_d3d11_texture` | Apple, Windows | none |

A form the renderer can't draw logs why, once, and counts as no frame: keep `bgra8` as the way back.

## Glass over a native view

```rust
view.set_picture_for_glass(Some(picture.clone()), cx);
view.on_picture_for_glass_wanted(move |wanted, _, _| match wanted {
    Some(wanted) => player.copy_frames_at(wanted.size),   // show() each on `picture`
    None => player.stop_copying(),                        // no glass reaches the view
});
```

- Only glass reads the picture: the view itself stays what you see, at its own frame rate, through its hole.
- `wanted.size` is enough, not a rule: half the view's size behind clear glass, a quarter from 4 px of blur, an eighth
  from 24, and at most 1024 pixels a side.
- While the picture has no frame the glass draws its fallback colour. So it stays for pictures nobody can make: a
  cross-origin `<iframe>`, a protected (DRM) video.

## What a new frame costs

- `show` wakes the window, which presents the scene it has: no `render`, no layout, no paint. Only the first frame, a new
  size and `clear` draw again. Frames that come faster than the display are dropped, the newest shown.
- A frame is uploaded once, into a texture that stays while the size and format do. An unchanged one is not uploaded
  again, and glass over it reuses its blur ([material-cache.md](material-cache.md)).
- The picture of a view is drawn into the glass's capture only, behind whatever the window has there, so the window's
  own pixels never hold it ([material-wgpu.md](material-wgpu.md)).

Per present of the demo below (900 × 600, 60 new pictures a second), RTX 5060, Vulkan, release build, two runs on a busy
machine:

| | GPU | CPU to submit |
|---|---|---|
| two live images, no glass | 0.012, 0.011 ms | 0.3, 0.5 ms |
| and five panes over them and the view | 0.069, 0.070 ms | 0.5, 0.8 ms |
| two still ones over the playing view, no glass | nothing presents | none |

## See it

`cargo run -p native-view -- --glass` on Wayland: panes over a live view and over two live images, 8-bit and linear
light ([glass.rs](../examples/native-view/src/glass.rs)); `--glass still` shows one frame and stops. The core and the
wgpu renderer are fork patch [0214](../patches/0214-live-images.patch); open ends: [known gaps](known-gaps.md).

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
