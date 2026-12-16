# Glass over inlays on iOS and macOS

Parallax's glass bends what is under it. The OS draws an inlay, so GPUI never has its pixels: the inlay hands over small
pictures of itself, and only while glass lies over it. You write nothing for this; every Parallax kind does it.

The shared part is [PictureForGlass.swift](../plugins/inlay/apple/PictureForGlass.swift) and
`InlayView.setPictureForGlass` in [Runtime.swift](../plugins/inlay/apple/Runtime.swift). See it move in the
["Glass over views" page](../plugins/inlay/example/README.md) of the inlay example.

## When a picture is taken

| Rule | Value |
|---|---|
| Nothing over the view | No timer, no capture, no video output |
| While it changes | At most 30 a second, the next one only after the last one came back |
| Ten the same in a row | 4 a second until it changes. The same pixels are never sent on, so the glass keeps its blur |
| A view slow to draw | Less often: captures take at most a fifth of the main thread |
| App in the background, window covered (macOS) | None |

The size is the glass's to ask for: half of the view's pixels behind clear glass, down to an eighth behind frost. The
buffers come from a pool and reach the GPU without a copy.

## Where it comes from

Found by looking at each kind: `drawHierarchy` and `cacheDisplay` draw blank for what another process or Metal draws.

| Kind | iOS | macOS |
|---|---|---|
| Video, with or without the OS's controls | the player's frames (`AVPlayerItemVideoOutput`), without the controls | the same |
| Camera | the session's frames (`AVCaptureVideoDataOutput`), added with the first glass | the same |
| Web view | `WKWebView.takeSnapshot`, small | the same |
| Map | `drawHierarchy` | `MKMapSnapshotter` under the pins, since `cacheDisplay` has no map in it |
| PDF | `drawHierarchy` | its pages, drawn by PDFKit, since `cacheDisplay` has white paper |
| Controls, bars, SwiftUI, your own kinds | `drawHierarchy` | `cacheDisplay` |

A video with `drm` gives no picture: the glass shows its fallback colour, as it does before the first picture.

## What it costs

iPhone 17 Pro simulator (iOS 27.2) on an M2 Pro, a 378 x 200 pt view, two runs within 2 %:

| Under clear glass | Pictures a second | Main thread each | Until it is ready |
|---|---|---|---|
| Video, playing | 28 | under 0.01 ms | 3.0 ms |
| Web page, animating | 28 | under 0.01 ms | 3.9 ms |
| Map, still | 0 new (4 looked at) | 10 ms | 11 ms |
| Date picker, PDF, still | 0 new (4 looked at) | 10 ms | 11 ms |

`drawHierarchy` takes its 10 ms at any picture size, so a map the person pans under glass updates 12 to 15 times a second.
With the glass taken away the page presented no frames at all. On macOS a map snapshot takes about 0.3 s off the main
thread, so the glass trails a map in motion. Phones are not measured yet.

## For a kind of yours

The default draws the view. Override it when that comes out blank, or when you have something cheaper:

```swift
override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
  guard let frame = camera.newestFrame else { return .same }
  return await canvas.draw(frame, .cover)          // or canvas.draw(cgImage), canvas.drawOnMainThread { context in … }
}

/// The glass is gone: stop what the pictures needed.
override func pictureForGlassNoLongerWanted() { camera.stopFrames() }
```

`.same` costs nothing further, `.unavailable` gives the glass its fallback colour.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
