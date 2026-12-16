# Media inlays in the browser

What is behind the kinds of [inlay-media.md](inlay-media.md) on the web: Rust on DOM elements under GPUI's canvas
([native-view-web.md](native-view-web.md)). Pay has no web kind.

**One element, moved.** A session's `<iframe>`, a player's or camera's `<video>` belongs to the object. A view is a box
the element moves into, with `moveBefore` where the browser has it; elsewhere a moved page loads again and a video
leaves picture in picture. Without a view the element waits in a hidden `<parallax-parked>`.

**Glass over a view.** The app's glass refracts a video, the camera and a map: the browser copies them to a small
`<canvas>` (`VideoForGlass`, `DrawnCanvasForGlass` in [web.rs](../plugins/inlay/src/web.rs)), a video at each picture it
plays, a map right after it draws. The browser lets no page read an `<iframe>`, so over a web page or a PDF the glass
has its fallback colour. So it does over a video from another site that came without CORS (a warning in the console).
A map's markers and buttons are page elements over its canvas, and not in its picture.

## Web

An `<iframe>`: [web.rs](../plugins/inlay-web-view/src/web.rs). **The browser hides another site's page from the app:**

| | The app's own site, or `html` | Another site |
|---|---|---|
| `page_state_changed` | The page's | The URL the app asked for, no title |
| `can_go_back`, `go_back` | Right with the Navigation API | Counted from the loads; `go_back` moves the app page's shared history |
| `scripts_run_before_page`, `evaluate_javascript` | Run; before the page's own only with `html` | Never; `evaluate_javascript` answers `succeeded: false` |
| `link_sent_to_app` | Links to other windows and `url_schemes_sent_to_app` | The browser opens them itself |
| `page_message_received` | `window.parallax.postMessage(text)` | Only if the page sends `parent.postMessage({ parallax: { message: text } }, "*")` |
| `stop_loading`, `content_insets` | Work | Do nothing |

A page that can't be reached looks loaded: `loading_failed` can't say. A site may refuse to be framed
(`X-Frame-Options`). `user_agent`, `developer_tools_enabled` and `swipe_navigation_enabled` do nothing.
`private_browsing` needs `credentialless` frames (Chromium); elsewhere `loading_failed`. A page can't take the app's
page elsewhere, nor use the app's camera, microphone or place.

## Video

`<video>`: [web.rs](../plugins/inlay-video/src/web.rs).

- Plays what the browser does: MP4 and WebM, HLS in Safari and new Chromium, no DASH, no protected video
  (`playback_failed`), no `http_headers`.
- Sound can't start before the person has touched the page: `playing_changed_by_system(false)` comes back at once. Start
  muted.
- `auto_picture_in_picture` is Safari's alone; `enter_picture_in_picture` must follow the person's click.

## Map

MapLibre GL JS 4 or 5: [web.rs](../plugins/inlay-map/src/web.rs). **The app brings it**; nothing is loaded from a CDN.
Either put `maplibre-gl.js` and `maplibre-gl.css` in the app's assets (`assets/` next to `index.html`,
[cli-assets.md](cli-assets.md)), or load both in the app's own `web.index` page, from any URL. With neither, the map
breaks and the log says so. A style that does not load gives `loading_failed` and leaves the placeholder; tiles that
don't come leave gaps.

`maplibre_style_url` is the style; `style` does nothing. The contract's zoom counts 256 px tiles, MapLibre 512: one
less. Pitch goes to 60°.

## Camera

getUserMedia: [web.rs](../plugins/inlay-camera/src/web.rs). The page needs HTTPS. Photos are JPEG `blob:` URLs of the
video's frame; the browser keeps each until the app gives it back with `URL.revokeObjectURL`. Scanning needs
`BarcodeDetector` (Chromium on Android and macOS); elsewhere the page may bring one under that name, else
`camera_failed`. `torch_on` and `zoom_factor` work where the track has them.

## PDF

The browser's viewer in an `<iframe>`: [web.rs](../plugins/inlay-pdf/src/web.rs). It tells nothing: no
`document_opened`, `page_index_changed` or `link_tapped`, and it asks for the password itself. A phone's browser without
a viewer gives `loading_failed`; Safari on iOS shows the first page.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
