# What an inlay's spec generates

From [inlay-specs.md](inlay-specs.md)'s `switch`, by `cargo parallax inlays` ([cli-inlays.md](cli-inlays.md)).
Everything public is `#[non_exhaustive]` in Rust.

| File | Holds |
|---|---|
| `src/generated.rs`, for apps | The props struct `Switch` (`new`, one method per prop), `SwitchEvent::Toggled(bool)`, `SwitchCommand`, and `SwitchInlayExt` with `on_toggled(…)` on `Inlay<Switch>`. Each record an app makes: `new` with the fields without a default, a method per other field, and `From<&str>` if `new` takes one string |
| `src/generated.rs`, for the kind's Rust (`rust_targets = […]`) | `SwitchProps::read_changed(mask, reader)`, with a constant per prop's bit (`SwitchProps::IS_ON`); `SwitchCommand::read_from(index, reader)`; `SwitchEvent::send_to_app(&event_sender)`. No number of the spec's order is ever written by hand |
| `apple/Generated.swift` | `SwitchProps`, enums, records, `open class SwitchInlayBase: InlayView`, and `@objc(PLXMake_switch) final class` whose `make()` returns your `SwitchInlay()` |
| `android/kotlin/<package>/Generated.kt` | the same: `abstract class SwitchInlayBase(context: Context) : InlayView(context)`; your `class SwitchInlay(context: Context)`. Variants are `Size.Regular` |

The base class decodes a props op, stores `props`, calls `setIsOn(…)` for each set bit in spec order, then
`propsChanged()`. The first op after creation has every bit set. Commands call `flash()`, `seekToSeconds(value)`. Events
are `sendToggledEvent(value)`, from any thread; one that `updates_prop` also sets that in `props`, as the engine does on
its side, so it goes out on the main thread. A handle prop arrives as the object itself, `VideoPlayerInlay?`. You
override what you need; setters default to nothing.

```swift
final class SwitchInlay: SwitchInlayBase {                // import parallax_inlay
  let control = UISwitch()
  override var view: PlatformView { control }
  override func setIsOn(_ isOn: Bool) { control.setOn(isOn, animated: true) }
  override func measure(_ limits: SizeLimits) -> CGSize { control.intrinsicContentSize }
}
```

The runtime base classes, one shape on both sides (`apple/Runtime.swift`, `android/kotlin/…/Runtime.kt` in
[plugins/inlay](../plugins/inlay); Rust's is [`InlayImplementedInRust`](../plugins/inlay/src/host.rs)):

| Member | |
|---|---|
| `InlayObject` | `applyProps(mask, reader)` and `runCommand(index, reader)` (generated overrides), `sendEvent(index, writer)`, `screenProximityChanged(ScreenProximity)`, `resetForNextInlay()` (from the pool to another inlay), `willBeDestroyed()` (release every listener), `liveInlay(id)` (a handle's object) |
| `InlayView: InlayObject` | `view`, `measure(SizeLimits)` (`nil`/`null` is unbounded), `firstFrameDrawn()`, `requestSize(size)`, `viewFailed(why)` |
| `SwiftUIInlayView` | the `InlayView` that `apple = "swiftui"` kinds extend: they give a SwiftUI `body`, re-run when props change |
| `ComposeInlayView` | a view, not a base class: `override val view = ComposeInlayView(this) { … }`, re-run when props change |
| `WireReader`, `WireWriter` | [value.rs](../plugins/inlay/src/value.rs)'s wire types, a method each |

| Spec | Rust | Swift | Kotlin |
|---|---|---|---|
| `bool`, `i32`, `f64` | the same | `Bool`, `Int`, `Double` | `Boolean`, `Int`, `Double` |
| `str` | `SharedString` | `String` | `String` |
| `color` | `Hsla` | `PlatformColor` | `Int`, ARGB |
| `insets` | `Edges<f64>` | `PlatformInsets` | `Insets` (the runtime's) |
| `InlayIcon` | `parallax_inlay::InlayIcon` | `InlayIcon`, whose `image` is the symbol | `InlayIcon`, whose `svgPath` `strokedSvgPath` draws |
| `option`, `array` | `Option`, `Vec` | `T?`, `[T]` | `T?`, `List<T>` |
| `native_object` | `NativeObject<VideoPlayer>` | `VideoPlayerInlay?` | `VideoPlayerInlay?` |

The table itself, with each type's reader, writer and literal: [types.rs](../crates/inlay-code-generator/src/types.rs).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
