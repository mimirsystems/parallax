# Inlays: OS views inside Parallax

`parallax-inlay` ([plugins/inlay](../plugins/inlay/src/lib.rs)) shows real OS views (a switch, a map, a video, a glass
tab bar) as ordinary elements, on GPUI's [NativeView](native-view.md). Specs and generated code:
[inlay-specs.md](inlay-specs.md). Its mirror, Parallax inside a host page: [web-islands.md](web-islands.md).

```rust
Inlay::new("wifi", Switch::new(self.on))                       // a kind and its props
    .accessibility_label("Wi-Fi")                              // for screen readers; a fallback has it too
    .background_color(theme.card)                              // what it sits on; the theme's background without it
    .on_toggled(cx.listener(|this, on, _, cx| { this.on = *on; cx.notify() }))
```

## What an app uses

| | |
|---|---|
| `.on_<event>(…)` | One per event, in the kind's `…InlayExt` trait. A handler takes `(&value, window, cx)`, as `cx.listener` makes it: `&bool`, `&SharedString`, the event's record, or `&()` for an event without a value. `.on_event` hears all of them as one enum |
| `.corner_radii(px(16.))`, `.corner_shape(…)` | The hole: the view shows, and is touched, inside it only |
| `.placeholder(element)` | Stands in until the view draws, and for good where the kind has neither a view nor a widget (a map on X11) |
| `.pointer_input(NativeViewPointerInput::ViewOnly)` | Who gets the pointer over it, in place of the kind's own ([below](#the-pieces)): the view alone, the page alone (`PageOnly`: a map as a picture in a feed), or both |
| `.stacking(NativeViewStacking::BelowGpuiContent)` | Puts glass under a page of the app's own that covers it. Dialogs, sheets, drawers, popovers and menus need nothing: the inlay goes below them by itself |
| `.command_sender(&sender)` | Connects an `InlayCommandSender` to the live view: `sender.send_command(MapViewCommand::AnimateCameraTo(to), cx)` |
| `.on_native_view_attached(\|view, window, cx\| …)` | The real OS object, for what the spec doesn't cover |
| `NativeObject::new(props, window, cx)` | A video player, a web session, a camera session: OS state the app holds, and gives to a view as a prop. `update_props`, `send_command`, `on_event`; a listener that needs the object holds its `downgrade()`, since a clone would keep it for good |
| `InlayScrollGroup::new(id, scroller)` | Round a list: the pooled inlays in it scroll as one OS container |
| `InlayIcon::new("house.fill", "house")` | Apple's symbol, and a Parallax icon's name for the other targets |
| `bundled_asset_address("video/intro.mp4")` | A shipped file's address ([cli-assets.md](cli-assets.md)), for a player, a PDF view or a web session |

Enums, records and events may grow in a patch release: build records with `new` and their methods, and give a `match` a
`_` arm ([api-stability.md](api-stability.md)).

## Why it is cheap

| Rule | Where |
|---|---|
| Pay for what is visible: views exist for inlays in sight or within 120 px of it | [visibility_lifecycle.rs](../crates/parallax/src/visibility_lifecycle.rs), the lifecycle table native islands use too |
| Create before you need: a pool per kind and window, warmed one view per 32 ms after the kind's first frame | `Engine::warm`, `lend`, `take_back` |
| One crossing per frame: every inlay's changes are one byte batch | [wire.rs](../plugins/inlay/src/wire.rs) |
| Measure synchronously inside layout, once per kind, props, size limits, text scale and language (`Language::generation`) | `Engine::measure` |
| GPUI's paint order is the z-order | `NativeView`'s hole; `AboveGpuiContent` only for chrome, whose glass samples the app |

## The pieces

| Piece | What it does |
|---|---|
| [inlay.rs](../plugins/inlay/src/inlay.rs) | The element. Each prepaint: proximity → life step → mount or release, then the props that differ |
| [engine.rs](../plugins/inlay/src/engine.rs) | One per app: pools, batch, size cache, event routes, the cap on kept-alive views |
| [group.rs](../plugins/inlay/src/group.rs) | `InlayScrollGroup`: one op per scroll step. The offset is read off the inlays, so any scroller works |
| [object.rs](../plugins/inlay/src/object.rs) | `NativeObject<K>`: OS state that outlives a view |
| [host.rs](../plugins/inlay/src/host.rs) | The OS side per target: Swift (macOS, iOS), Kotlin (Android), [`InlayImplementedInRust`](../plugins/inlay/src/host/rust.rs) (Windows, Linux, the web) |
| [kind.rs](../plugins/inlay/src/kind.rs) | What a kind is; generated from its spec |

- **Pooled or kept** (`OffScreenPolicy`). A pooled kind's view goes back the moment its inlay leaves; a kind with
  `max_live_views` (a page, a map) keeps its view asleep, and past the cap the one out of sight longest is destroyed.
- **Generations.** A view that changes hands gets a new generation; events from its past life are dropped.
- **See-through views.** The app's pixels are cut away under a view, so a switch's corners or a slider's track would
  show the window, which is black: the view paints `.background_color` behind itself, inside `.corner_radii`. Without one
  it paints the theme's `background`; only a view above GPUI's content (glass, on macOS and iOS) stays see-through.
- **Above is above everything.** An inlay `AboveGpuiContent` (a tab bar, a toolbar) covers all of the window's GPUI
  content, so it goes below while `Root` shows an overlay.
- **Pointer input** is one policy on every target ([native-view-style.md](native-view-style.md#pointer-input)). Videos
  and the camera are the page's. The rest is shared: controls keep the drags they live by, a map both, a web page and a
  PDF none. On Windows and Wayland the inlay's element passes on what the policy grants: an event a shared view
  doesn't use goes on to the page. A press belongs to the view it went down on: if that view is replaced, or the policy
  stops giving it the pointer, that view hears a `MouseUp` and a `MouseExited`, and a new view hears nothing of it.
- **Light and dark.** OS views follow the app's theme, not the OS's setting.
- **Refused changes.** A switch flips itself before the app hears of it. An event that `updates_prop` updates the
  engine's copy, so an app that keeps the old value has it sent back.
- **Fallback.** Where the target has no OS view for a kind, or the binary was built without the plugin's native code,
  the kind's Parallax widget stands in with the same events and label (controls and chrome). The media kinds have no
  widget: their placeholder stays.
- **Batches cross** when the frame's update ends, in the same turn of the OS run loop.

Never: block or call into GPUI from an OS callback (send an event), send one during measure (Compose crashes), fade
glass in from opacity 0 (iOS drops the effect for good).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
