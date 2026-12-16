# Make your own inlay

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** write one small file that says what the view takes and what it tells you. A command turns it into Rust,
Swift and Kotlin with the wiring done. You fill in the only part nobody can generate: the OS view itself.

## The story

You want Apple's spinning wheel, the one for picking a flavour, and we don't ship it. In the old days this is where
the fun stopped. You would write Swift that calls C that calls Rust, do it all again for Android, pass numbers by hand
across three languages, and spend a week on the crash that happens only when the list scrolls.

None of that plumbing is about wheels. It is the same every time, so a machine should write it. You describe the wheel
once, as if to a colleague: "it takes a list of words and which one is chosen; it tells me when that changes". From
that, `cargo parallax inlays` writes both ends. What is left is ten lines of SwiftUI and ten of Kotlin, written the way
Apple and Google teach it.

The whole example is an ordinary app: [examples/inlay-wheel](../examples/inlay-wheel/). No plugin crate needed.

## Keep the files like this

```text
my-app/
  Cargo.toml                  where your Swift and Kotlin are
  inlays/wheel.toml           1. what a wheel is                 you write
  src/generated.rs            2. the Rust end                    generated
  apple/Generated.swift       2. the Swift end                   generated
  android/kotlin/…/Generated.kt  2. the Kotlin end               generated
  apple/Wheel.swift           3. the view on iOS and macOS       you write
  android/kotlin/…/WheelInlay.kt 3. the view on Android          you write
  src/fallback.rs             4. what shows everywhere else      you write
  src/lib.rs                  5. your app uses it                you write
```

```toml
# Cargo.toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"

[package.metadata.parallax.apple]
sources = "apple"

[package.metadata.parallax.android]
kotlin = "android/kotlin"

[package.metadata.parallax.inlays]
android_package = "com.example.wheel"
```

## 1. Say what it is

```toml
# inlays/wheel.toml
kind = "wheel"
doc = "The OS's spinning wheel: one choice of a list."
constructor_props = ["items", "selected_index"]   # what Wheel::new takes
pointer_input = "shared_with_page"   # taps are the OS view's, and so are the drags named next
drags_kept_by_view = ["vertical"]    # the page would otherwise scroll by them
sized_by_native_view = true          # the OS view says how big it is
pooled_views_made_ahead = 1          # so the first doesn't wait
parallax_fallback = true             # src/fallback.rs draws it where there is no OS view
apple = "swiftui"
android = true

[props]                          # what goes in
items = { array = "str" }
selected_index = { i32 = 0 }

[events]                         # what comes out
selected_index_changed = { value = "i32", updates_prop = "selected_index" }
```

`updates_prop` says the person's choice *is* the prop: the wheel has already turned by the time you hear of it, and turns
back if you don't keep the new value.

## 2. Generate the wiring

```sh
cargo parallax inlays
```

Commit the files it writes, and never edit them: change the spec and run it again.

## 3. Write the OS view

The generated base class has `props`, one setter per prop and one `send…Event` per event. Override what you need.

```swift
// apple/Wheel.swift
import SwiftUI
import parallax_inlay

final class WheelInlay: WheelInlayBase {
  override var body: AnyView {
    let selection = Binding(get: { self.props.selectedIndex }, set: { self.sendSelectedIndexChangedEvent($0) })
    let picker = Picker("", selection: selection) {
      ForEach(Array(props.items.enumerated()), id: \.offset) { Text($0.element).tag($0.offset) }
    }
    #if os(iOS)
    return AnyView(picker.pickerStyle(.wheel))
    #else
    return AnyView(picker.labelsHidden())
    #endif
  }
}
```

```kotlin
// android/kotlin/com/example/wheel/WheelInlay.kt
class WheelInlay(context: Context) : WheelInlayBase(context) {
    override val view = NumberPicker(context).apply {
        wrapSelectorWheel = false
        setOnValueChangedListener { _, _, now -> sendSelectedIndexChangedEvent(now) }
    }

    override fun setItems(items: List<String>) {
        view.displayedValues = null // it must never hold fewer words than its range
        view.maxValue = (items.size - 1).coerceAtLeast(0)
        view.displayedValues = items.toTypedArray().ifEmpty { null }
    }

    override fun setSelectedIndex(selectedIndex: Int) {
        if (view.value != selectedIndex) view.value = selectedIndex
    }
}
```

UIKit, AppKit and Jetpack Compose work too ([base classes](../docs/inlay-generated.md)).

## 4. Say what shows everywhere else

Windows, Linux and the web have no such wheel. One function per kind, in `src/fallback.rs`, draws one of Parallax's
widgets and sends the same events. `None` leaves the placeholder.

```rust
pub(crate) fn wheel(
    props: &Wheel,
    accessibility_label: Option<&SharedString>,
    send_event: SendEventToApp<WheelEvent>,
    _: &mut Window,
    _: &mut App,
) -> Option<AnyElement> {
    let chosen = usize::try_from(props.selected_index).ok();
    let select = Select::new("wheel", chosen, props.items.clone()).on_change(move |index, window, cx| {
        if let Some(index) = index {
            send_event(WheelEvent::SelectedIndexChanged(*index as i32), window, cx);
        }
    });
    let select = match accessibility_label {
        Some(label) => select.label(label.clone()),
        None => select,
    };
    Some(select.into_any_element())
}
```

## 5. Use it

```rust
mod fallback;
mod generated;
use generated::{Wheel, WheelInlayExt as _};
use parallax_inlay::Inlay;

Inlay::new("flavour", Wheel::new(items, self.flavour))
    .accessibility_label("Flavour")
    .background_color(cx.theme().colors.background)
    .on_selected_index_changed(cx.listener(|this, index: &i32, _, cx| { this.flavour = *index; cx.notify() }))
```

Run it with `cargo parallax run ios`. A plain `cargo run` builds no Swift, so it shows the fallback.

## When something looks wrong

| You see | Because |
|---|---|
| the fallback on a Mac or a phone | the Swift or Kotlin wasn't built in: run with `cargo parallax`, check `sources` and `kotlin` in Cargo.toml |
| the page scrolls when you drag the view | the axis is missing from `drags_kept_by_view` |
| an edge in another colour | the inlay sits on something else than the theme's background: set `.background_color(..)`. Black: the app has no theme |
| an old view's text flashes in a new one | a pooled view is reused: reset what isn't a prop in `resetForNextInlay` |
| the app hangs | an OS callback waited for Rust. Send an event and return |

State that must outlive the view (a player, a session) is an *object* kind: `native_object = true`. To share your inlay,
move the same folders into a plugin crate: `cargo parallax new --plugin <name>` ([plugins](../docs/plugins.md)).

Reference: [spec format](../docs/inlay-specs.md), [what it generates](../docs/inlay-generated.md), [the command](../docs/cli-inlays.md), [Apple](../docs/inlay-apple.md),
[Android](../docs/inlay-android.md).

Next: [Native islands](native-islands.md), the other direction. Up: [Inlays](inlays.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
