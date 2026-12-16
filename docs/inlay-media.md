# Media inlays: web, video, map, camera, PDF, pay

What each OS does behind the kinds of the media plugins. The props, events and commands are in each plugin's `inlays/`
specs ([inlay-specs.md](inlay-specs.md)). The tables are Apple's ([how its Swift works](inlay-apple.md)); the others:
[Android](inlay-media-android.md), [the browser](inlay-media-web.md), [Windows](inlay-windows.md),
[Linux](inlay-linux.md).

**An object owns the state, a view shows it.** `WebSession`, `VideoPlayer` and `CameraSession` live as long as their
handle. Their views come and go: a list recycles a video's view, and the video plays on. What goes wrong with the
content (no network, a wrong password, no permission) is the kind's failure event (`loading_failed`, `playback_failed`,
`camera_failed`, `payment_failed`) and leaves the inlay's placeholder up; the app can fix it and go on. An inlay breaks
for good only when its view can't exist.

## Web

| | iOS and macOS |
|---|---|
| `url`, `html` | `html` wins: `url` is not loaded while it is set. `url` takes a file's path too, and `bundled_asset_address(…)` |
| Made of | `WKWebView`: [WebSession.swift](../plugins/inlay-web-view/apple/WebSession.swift), [WebView.swift](../plugins/inlay-web-view/apple/WebView.swift), [WebDialogs.swift](../plugins/inlay-web-view/apple/WebDialogs.swift) |
| Two views of one session | The last one made has the page; the one before gets it back |
| `evaluate_javascript` before the first page | Waits for it; answered with `succeeded: false` if none comes |
| `page_message_received` | `window.parallax.postMessage(text)`, from the page itself, not from frames in it |
| New windows, `url_schemes_sent_to_app` | Not opened: `link_sent_to_app` has the URL |
| `alert`, `confirm`, `prompt`, file inputs | The OS's own |
| `content_insets` | iOS: the scroll view's. macOS 26 and later; nothing before |
| Not there | Downloads (cancelled), `developer_tools_enabled` before macOS 13.3 |

## Video

| | iOS and macOS |
|---|---|
| Made of | `AVPlayer`: [VideoPlayer.swift](../plugins/inlay-video/apple/VideoPlayer.swift), [VideoView.swift](../plugins/inlay-video/apple/VideoView.swift); `VideoViewWithControls` is `AVPlayerViewController` or `AVPlayerView` |
| Plays | Files and HLS; no DASH. FairPlay ([ContentKeys.swift](../plugins/inlay-video/apple/ContentKeys.swift)); other schemes fail |
| `playing` set again | An ended video starts over; a failed one is tried again where it stood |
| `now_playing_title`, `now_playing_artist` | Either one puts the player on the lock screen and in Control Center ([MediaCenter.swift](../plugins/inlay-video/apple/MediaCenter.swift)); the player that began last has the controls |
| Sound | iOS: other apps' sound plays on until a player is heard. A session that records is left alone |
| Picture in picture, full screen | Go on when the view is recycled; the player's next view takes them back |
| `auto_picture_in_picture` | iOS only |
| `plays_in_background` | iOS: needs `UIBackgroundModes` ([README](../plugins/inlay-video/README.md)). A Mac app always plays on |

## Map

| | iOS and macOS |
|---|---|
| Made of | `MKMapView`: [MapView.swift](../plugins/inlay-map/apple/MapView.swift) |
| `zoom_level` | Web map zoom, turned into the camera's distance (MapKit sees 30° from top to bottom) |
| `camera_moved_by_user` | Once at rest, if the person left the place the app asked for: store it in `camera`, or the next draw moves the map back. Not for `camera`, `animate_camera_to` or a resize, which keeps the centre and zoom |
| `content_insets` | MapKit centres in what is left and keeps its legal line there |
| `marker_tapped` | The pin is let go at once, so it can be tapped again |

## Camera

| | iOS and macOS |
|---|---|
| Made of | `AVCaptureSession` on a queue of its own: [CameraRig.swift](../plugins/inlay-camera/apple/CameraRig.swift), [CameraSession.swift](../plugins/inlay-camera/apple/CameraSession.swift) |
| `facing` | iOS. A Mac uses the camera the person chose |
| `zoom_factor`, `torch_on` | iOS; 1 is the wide lens, also on phones whose camera can go wider. A Mac has neither |
| `scanned_barcode_formats` | iOS, macOS 13 and later. A code is told once while it stays in view |
| `photo_captured` | HEIC where the camera has it, else JPEG, turned upright, a front camera's not mirrored |
| Permission | Asked for at the first use, with the app's sentence ([README](../plugins/inlay-camera/README.md)); refused, `camera_failed` |

## PDF

| | iOS and macOS |
|---|---|
| Made of | PDFKit: [PdfView.swift](../plugins/inlay-pdf/apple/PdfView.swift) |
| `page_index_changed` | Told when the person turns to another |
| Links | `link_tapped` has the URL; links within the document work by themselves |

## Pay

| | iOS and macOS |
|---|---|
| Made of | `PKPaymentButton` and PassKit's sheet: [PayButton.swift](../plugins/inlay-pay-button/apple/PayButton.swift) |
| Needs | The app's merchant ID ([README](../plugins/inlay-pay-button/README.md)) |
| `payment_authorized` | Apple Pay's token as on the web: `paymentData`, `paymentMethod`, `transactionIdentifier` |
| `finish_payment(false)` | The sheet stays for another card |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
