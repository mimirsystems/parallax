# Inlays: the OS's own views in your app

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** an inlay is a real view of the operating system (Apple's map, Android's switch, a web page) sitting in
your Parallax page like any other element. You give it values, it tells you what the person did.

## The story

Some things you should never draw yourself. A map is years of somebody's work. A web page needs a browser. Apple Pay
must be Apple's own button, or Apple says no. And a person who has used an iPhone for ten years knows exactly how its
date wheel feels.

The trouble is that Parallax paints your whole app like one picture on one sheet of glass, and you can't glue a living
map onto a painting. So an inlay does the next best thing: it cuts a window in the sheet, exactly the shape of the
view, and the system's real view shows through from behind. Your app still paints on the sheet, so your own menu can
drop down over the map.

For the person using the app there is nothing to notice, and that is the point: the map pinches like the map they know,
the switch flips like every other switch on their phone, and the video has the controls they are used to.

## Use one

Add the engine and the family you need:

```toml
parallax-inlay = "0.10"
parallax-inlay-controls = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_controls::{Switch, SwitchInlayExt as _};

Inlay::new("wifi", Switch::new(self.wifi))          // an id, and what to show
    .accessibility_label("Wi-Fi")                   // what a screen reader says
    .background_color(cx.theme().colors.background) // the colour it sits on: this is the default
    .on_toggled(cx.listener(|this, on: &bool, _, cx| { this.wifi = *on; cx.notify() }))
```

You keep the value, as with every Parallax widget. If you don't store the change, the switch goes back. Give a map or
a video a size like any element (`.w_full().h(px(240.))`); a switch or a button knows its own.

## Ready-made ones

| Crate | Shows | Apple | Android | Windows, Linux | Web |
|---|---|---|---|---|---|
| `parallax-inlay-controls` | `Switch`, `Slider`, `Stepper`, `SegmentedControl`, `Button`, `MenuButton`, `DatePicker`, `ColorPickerButton` | UIKit, AppKit | Material | our widget | our widget |
| `parallax-inlay-app-bars` | `TabBar`, `Toolbar`, `FloatingActionButton` | Liquid Glass from OS 26 | Material | our widget | our widget |
| `parallax-inlay-web-view` | `WebView` of a `WebSession` | WKWebView | WebView | WebView2, WPE WebKit | `iframe` |
| `parallax-inlay-video` | `VideoView`, `VideoViewWithControls` of a `VideoPlayer` | AVPlayer | Media3 | Media Foundation, GStreamer | `<video>` |
| `parallax-inlay-map` | `MapView` | MapKit | Google Maps | MapLibre | MapLibre |
| `parallax-inlay-camera` | `CameraPreview` of a `CameraSession` | AVFoundation | CameraX | Media Foundation, the desktop portal | the browser's |
| `parallax-inlay-pdf` | `PdfView` | PDFKit | the OS's renderer | PDFium | the browser's |
| `parallax-inlay-pay-button` | `PayButton` | Apple Pay | Google Pay | your placeholder | your placeholder |

Some need a word from you first: a camera sentence for iOS, a Google Maps key, a merchant ID. Each crate's README says
which. On Linux inlays need Wayland. On Windows they compile but have not been run on a real PC yet. None of these
fit? [Make your own](make-an-inlay.md).

## Things that outlive their view

Scroll a playing video off the screen and it shouldn't die. So the *player* and the *picture of it* are two things: a
`NativeObject` you keep, and an inlay that shows it.

```rust
use parallax_inlay::NativeObject;
use parallax_inlay_web_view::{WebSession, WebSessionCommand, WebView};

let page = NativeObject::new(WebSession::new("https://example.com"), window, cx)?;   // once; keep it in your view
page.send_command(WebSessionCommand::Reload, cx);                                    // tell it to do something

Inlay::new("page", WebView::new(page.clone())).placeholder(loading()).size_full()    // wherever it shows
```

`VideoPlayer` with `VideoView`, and `CameraSession` with `CameraPreview`, work the same way.

## The rest of the controls

| Call | For |
|---|---|
| `.placeholder(element)` | what shows until the view is ready, and where a system has none |
| `.corner_radii(px(16.))`, `.corner_shape(..)` | the shape of the window it shows through |
| `.on_event(\|event, window, cx\| ..)` | every event of the kind, as an enum to match |
| `InlayScrollGroup::new(id, list)` | around a scrolling page with many inlays: they move as one with the scroll |
| `.pointer_input(NativeViewPointerInput::PageOnly)` | who gets a finger, in place of the kind's own choice: here the page alone, for a map that is only a picture |
| `.stacking(NativeViewStacking::AboveGpuiContent)` | above your app's pixels, for glass bars. Bars do this by themselves |

## Good to know

- **Set `.background_color(..)`** where the inlay sits on a colour of its own, such as a card. A switch has see-through
  corners, and they show the theme's background unless you say otherwise.
- **Your own glass can't blur an inlay behind it**: Parallax doesn't have its pixels. Plain elements on top are fine.
- **Who gets a finger?** The inlay has taps and the drags it needs (a map both ways, a slider sideways); your page
  scrolls along the others.

Reference: [how inlays work](../docs/inlay.md), [media on Apple](../docs/inlay-media.md),
[Android](../docs/inlay-media-android.md), [web](../docs/inlay-media-web.md), [Windows](../docs/inlay-windows.md),
[Linux](../docs/inlay-linux.md). Working code: Paraphrase's Labs, [examples/demo](../examples/demo/).

Next: [Make your own inlay](make-an-inlay.md). Up: [Which way round?](which-way-round.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
