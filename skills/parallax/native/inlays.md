# Use an OS view: inlays

Up: [SKILL.md](../SKILL.md) · See also: [make your own](make-an-inlay.md), [which way round](which-way-round.md), [guide page](../../../guide/inlays.md), [how they work](../../../docs/inlay.md)

**What it is:** a real OS view shown as an element, through a hole cut in GPUI's surface. Props go in, events come out.

```rust
use parallax_inlay::Inlay;                                        // parallax-inlay = "0.10"
use parallax_inlay_controls::{Switch, SwitchInlayExt as _};       // each kind's `on_…` methods are in its trait

Inlay::new("wifi", Switch::new(self.wifi))
    .accessibility_label("Wi-Fi")                                 // always
    .background_color(cx.theme().colors.background)               // the default; set it where it sits on another colour
    .on_toggled(cx.listener(|this, on: &bool, _, cx| { this.wifi = *on; cx.notify() }))
```

| Crate | Kinds |
|---|---|
| `parallax-inlay-controls` | `Switch`, `Slider`, `Stepper`, `SegmentedControl`, `Button`, `MenuButton`, `DatePicker`, `ColorPickerButton` |
| `parallax-inlay-app-bars` | `TabBar`, `Toolbar`, `FloatingActionButton` |
| `parallax-inlay-web-view`, `-video`, `-camera` | `WebView` of a `WebSession`; `VideoView`, `VideoViewWithControls` of a `VideoPlayer`; `CameraPreview` of a `CameraSession` |
| `parallax-inlay-map`, `-pdf`, `-pay-button` | `MapView`; `PdfView`; `PayButton` |

- Session-like things are **objects** that outlive their view: `let player = NativeObject::new(VideoPlayer::new(url), window,
  cx)?` once, kept in your view; `Inlay::new("v", VideoView::new(player.clone()))` where it shows;
  `player.send_command(..)`, `.update_props(..)`.
- Maps, video, pages need a size and a `.placeholder(..)`; controls size themselves. A scrolling page with many inlays goes
  in `InlayScrollGroup::new(id, scroller)`.
- What each OS needs (keys, permissions, merchant ID): the crate's README. Full table per OS:
  [inlays](../../../guide/inlays.md).
