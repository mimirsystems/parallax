# Inlays on Linux

The media kinds are Rust ([host.rs](../plugins/inlay/src/host.rs), `InlayImplementedInRust`) and show in Wayland
surfaces of their own under GPUI's ([native-view-wayland.md](native-view-wayland.md)). What each kind does on every OS
is in [inlay-media.md](inlay-media.md); this is what differs here. Controls and chrome on Linux are Parallax widgets.

**The engines are the system's, opened when first needed and never linked.** An app starts on a machine without them:

| Kind | Needs | Without it |
|---|---|---|
| web | WPE WebKit 2.54 or later (`libWPEWebKit-2.0.so.1`) and bubblewrap | `loading_failed`, with what is missing |
| video | GStreamer 1.24 or later, and its plugins for the video (Fedora leaves H.264 to others) | `video_player` is not made; no plugin for the picture is `playback_failed`, one for the sound alone a warning |
| camera | GStreamer with its PipeWire plugin, the desktop's camera portal | `camera_session` is not made, or `camera_failed` |
| PDF | PDFium, see below | `loading_failed` |
| map | a GPU with Vulkan (MapLibre itself is in the app) | the view breaks |
| any view | Wayland | on X11 the view (and a `video_player`) is not made: an error in the log, the placeholder stays |

## How a kind is wired: [linux.rs](../plugins/inlay/src/linux.rs)

- `View` is the surface, made on the main thread; its `Frames` takes pictures from any thread: `show` a dmabuf without a
  copy, or `draw` pixels. A dmabuf the compositor refuses comes back as `Told::Refused`: send pixels from then on.
- Of two views of one object the last to come into sight shows it, and the one before gets it back.
- The last picture is kept and shown again when the view comes back. `Told::Next` paces a kind without a clock.
- `gpu` has the compositor's GPU and the dmabuf formats it takes from it.
- **Glass over a view** refracts the picture the view shows: `View::picture_for_glass` is all a kind forwards. The
  compositor and the glass share a dmabuf, and its producer gets it back when both are done; pixels are copied, made
  smaller, off the main thread. [picture_for_glass.rs](../plugins/inlay/src/picture_for_glass.rs), one for Linux,
  Windows and the web, takes a picture only while glass is over the view, at most 30 a second.
- `Worker` is the kind's thread: orders in, events out through the `InlayEventSender`. It ends when the view goes, and
  is joined when the app quits, before GPUI closes the connection. Never keep its inbox's `Sender`: upgrade the `Weak`
  for each order.
- `system_library!` ([library.rs](../plugins/inlay/src/linux/library.rs)) opens a system library;
  [gst.rs](../plugins/inlay/src/linux/gst.rs) is the GStreamer the kinds share.

## Web: [engine.rs](../plugins/inlay-web-view/src/linux/engine.rs)

- One WebKit per process on one thread; pages are drawn into dmabufs of the compositor's formats.
- Cookies and storage are in `$XDG_DATA_HOME/<executable>/webkit`. WebKit's sandbox must work, or the session fails.
- Keys, clipboard, wheel, cursor and IME reach the page. While it has the focus the app's shortcuts are not heard.
  WebKit doesn't say that Tab went past the last field, so the page is one Tab stop: the app's next Tab leaves it, and a
  click goes to a field. A finger is a mouse.
- A page whose process ends is loaded again; one that ends while it loads again has `loading_failed`.
- No downloads, dialogs, file pickers, context menu or `swipe_navigation_enabled`. Permissions are denied.

## Video: [engine.rs](../plugins/inlay-video/src/linux/engine.rs)

- `playbin3`. A hardware decoder's dmabufs go to the compositor as they are; software pictures are copied once.
- No `drm` (`playback_failed`), no picture in picture, no desktop media controls (MPRIS). `plays_in_background` does
  nothing.

## Camera: [capture.rs](../plugins/inlay-camera/src/linux/capture.rs)

- The portal asks the person the first time. Refused: `camera_failed`; set the camera again to ask again.
- The best of 1080p, 720p and 480p with 24 pictures a second, else whatever the camera has. Only libcamera says which
  way a camera faces; any other is used for both, and shown as a mirror.
- A photo is the preview's last picture, a JPEG in the temporary folder. `zoom_factor` enlarges the picture. No torch (a
  warning).

## PDF: [viewer.rs](../plugins/inlay-pdf/src/viewer.rs)

- As [on Windows](inlay-windows.md#pdf-viewerrs). **Ship `libpdfium.so` beside the executable** (for example from
  [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)); else the system's is used, which few distributions
  have.

## Map: [screen.rs](../plugins/inlay-map/src/linux/screen.rs)

- MapLibre Native, linked into the app, drawing with Vulkan into dmabufs. It picks a discrete GPU where there is one; if
  the compositor's is another, the map is copied through memory.
- **Building downloads MapLibre's library** (37 MB on x86-64; also ARM64, RISC-V 64 and LoongArch 64, glibc or musl)
  from its GitHub release, checked against the digest in the crate. Nothing else is needed: it links only glibc (2.17 or
  later) and opens `libvulkan.so.1` when it starts. Offline, set `MAPLIBRE_NATIVE_FFI_LOCAL_BUILD`.
- `maplibre_style_url`, markers, buttons, wheel and keys are as [on Windows](inlay-windows.md#map-maprs).
  `show_user_location` asks the desktop's location portal; refused or switched off, it is a warning in the log.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
