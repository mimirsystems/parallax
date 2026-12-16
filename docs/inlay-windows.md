# Inlays on Windows

The media kinds are Rust ([host.rs](../plugins/inlay/src/host.rs), `InlayImplementedInRust`) and show in GPUI's own
DirectComposition tree, never in a child window, which would cover everything GPUI draws. What each kind does on every
OS is in [inlay-media.md](inlay-media.md); this is what differs here. Controls and chrome on Windows are Parallax
widgets: WinUI controls were considered and dropped (owner, 2026-12-11).

**None of this has run yet.** It compiles for `x86_64-pc-windows-gnu`; it has not been linked, nor seen on a Windows PC.

## How a kind is wired

- [windows.rs](../plugins/inlay/src/windows.rs) has the shared parts: `View` (a visual on GPUI's device), `SwapChain`,
  `Canvas` (a picture made on the CPU), `direct3d_device` (hardware, else WARP), `MediaFoundation`.
- GPUI commits only for its own frames. Change a visual outside of one and call `View::commit`, but not in
  `view_resized`: GPUI commits that frame's place and clip with it.
- Size, place, focus and input come through [hear.rs](../plugins/inlay/src/hear.rs). `handle_input` says whether the
  kind took the event.
- Work that can wait (Media Foundation, PDFium, MapLibre) has a thread of its own: orders in through a channel, events
  out through the `InlayEventSender`. Dropping the view ends it.
- **Glass over a view** refracts a copy of what it shows. Camera, PDF and map: `View::picture_for_glass` copies the swap
  chain's presented buffer into a texture shared with GPUI. Video asks the engine for its frame, which Microsoft documents
  only for an engine that presents nothing itself: if it refuses, the glass has its fallback colour. Web is DevTools'
  screencast ([screencast.rs](../plugins/inlay-web-view/src/windows/screencast.rs)), small JPEGs.
- A lost GPU: GPUI's loss sends `event::GRAPHICS_DEVICE_LOST`, which destroys the view, pooled or not, and the next
  frame makes another. Objects live on: the video's engine and the camera make their own devices again.

## Web: [session.rs](../plugins/inlay-web-view/src/windows/session.rs)

- WebView2 in visual hosting mode, with the installed runtime. Without one: `loading_failed`, and the view breaks.
- Cookies and caches are in `%LOCALAPPDATA%\<executable>\WebView2`.
- `loading_progress_changed` is 0.1, 0.5 and 1. `html` can be 2 MB. `content_insets` are padding on the page, set by a
  script.
- The page has the keyboard while it has the focus: the app's shortcuts are not heard then. Tab enters the page at its
  first or last field and leaves at its ends ([native-view-focus.md](native-view-focus.md)).
- A finger is a mouse to the page. Screen readers don't find the page in the app's tree.

## Video: [engine.rs](../plugins/inlay-video/src/windows/engine.rs)

- Media Foundation's Media Engine: what Windows has codecs for, and HLS. No `drm` (`playback_failed`), no `http_headers`
  (a warning).
- No picture in picture. `plays_in_background` does nothing: a desktop app plays on.
- `now_playing_title` or `now_playing_artist` puts the player in Windows' media overlay, with play and pause. A window
  has one: of its titled players, the one that began to play last has it.

## Camera: [capture.rs](../plugins/inlay-camera/src/windows/capture.rs)

- Media Foundation's source reader. Codes are read by `rxing` on another thread
  ([scan.rs](../plugins/inlay-camera/src/scan.rs)).
- A photo is the preview's next picture (at most 1080p), a JPEG in the temporary folder. `zoom_factor` enlarges the
  picture.
- No torch (a warning). A camera that doesn't say which way it faces is shown as a mirror. Turning a tablet is not
  followed.
- Switched off in Windows' privacy settings: `camera_failed`. Set `running` again to try again.

## PDF: [viewer.rs](../plugins/inlay-pdf/src/viewer.rs)

- **The app ships `pdfium.dll` beside its executable**, PDFium 8179 or later (for example from
  [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)); it is loaded from nowhere else. Without it:
  `loading_failed`, until the app starts again.
- Scroll (at its edge the page around it goes on), zoom (Ctrl with the wheel, +, - or 0), select, copy, follow links. No scrollbar, no typing in forms.

## Map: [map.rs](../plugins/inlay-map/src/map.rs)

- MapLibre Native, drawing with Vulkan into shared Direct3D textures
  ([screen.rs](../plugins/inlay-map/src/windows/screen.rs)). A PC without Vulkan has no map: the view breaks.
- **Building downloads MapLibre's library** (about 34 MB) from its GitHub release, checked against the digest in the
  crate. Offline, set `MAPLIBRE_NATIVE_FFI_LOCAL_BUILD`.
- `maplibre_style_url` is the map: a URL, or the JSON itself. `style` does nothing. One that doesn't load is
  `loading_failed`; the placeholder stays.
- Markers are dots without their `title`. `show_user_location` follows Windows' location setting.
- Right drag, or Ctrl and drag, turns and tilts. Wheel, keys and double click are MapLibre GL JS'. Tiles are kept in
  memory only. With `scroll_gesture_enabled` or `zoom_gesture_enabled` off, the wheel and pinches it may not use go to
  the page around it.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
