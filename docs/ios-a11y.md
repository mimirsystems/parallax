# iOS accessibility: parallax-ios

[`crates/ios`](../crates/ios/) (`parallax-ios`) is AccessKit's iOS adapter, `accesskit_ios`, ported so VoiceOver can
read GPUI's AccessKit tree. It is gpui_platform_ios's accessibility host (patch 0082), installed for every `parallax::run` app:
[ios-a11y-wiring.md](ios-a11y-wiring.md), with Parallax's additions (text fields, native views, show on screen).
Flutter's test rows: [ios-a11y-oracle.md](ios-a11y-oracle.md); live checks and Dynamic Type (patch 0083):
[ios-a11y-checks.md](ios-a11y-checks.md).

## What was ported, and why a port

The fork pins AccessKit 0.25 (`accesskit` 0.25.2, `accesskit_consumer` 0.39), the line 0.7.0 shipped and official
GPUI is on since `dbda355`. AccessKit's iOS adapter uses objc2 0.5; `gpui_platform_ios` uses
objc2 0.6. So its code is copied into `parallax-ios` and moved to objc2 0.6: first `accesskit_ios` 0.1.2 on the 0.24 line, now 0.3.0, with fixes from AccessKit's `main` @ `0977e030` ported
in, one commit each:

| Fix | What changes for VoiceOver |
|---|---|
| #782 | A node whose label is its value (`Role::Label`) reads as its label; live regions announce any labelled node |
| #815 | Moving VoiceOver's cursor no longer sends `Action::Focus` (it moved keyboard focus and opened the keyboard) |
| #839 | Dropping a `SubclassingAdapter` on a view that key-value observing subclassed keeps the view working |
| #862 | Hit testing returns only accessibility elements, never a container or a button's label |
| #873 | A focusable container (list box) exposes its options instead of hiding them |

#776's `html_id` came in at the 0.25 move: it is the `accessibilityIdentifier` before the author id. Ledger, with
every change per file: [third_party/accesskit/PORTED.md](../third_party/accesskit/PORTED.md). Licences:
[NOTICE](../NOTICE).

The port keeps AccessKit's files, names and comments so later AccessKit fixes diff in. Parallax changes, each in
the ledger: panics become [`Error`](../crates/ios/src/lib.rs); the iOS 15/16 `dlsym` lookups go (the minimum is
iOS 17); every Objective-C class gets a `Parallax` prefix (`ParallaxAccessKitNode`, `ParallaxAccessKitSubclassOf…`) so
an app that also links AccessKit's own adapter does not hit a class-name clash.

## objc2 0.5 → 0.6

`declare_class!` → `define_class!` (`#[unsafe(super(..))]`, `#[thread_kind]`, `#[name]`, `#[ivars]`),
`#[method(..)]` → `#[unsafe(method(..))]`, `msg_send_id!` → `msg_send!`, `WeakId` → `Weak` (imported as `WeakId`,
apart from `std::rc::Weak`), `mtm.alloc()` → `Self::alloc(mtm)`, `NSArray::from_vec` → `from_retained_slice`,
CoreGraphics types from `objc2-core-foundation`, `ClassBuilder` from `objc2::runtime` with a `CStr` name, and
`AnyClass::name()` is a `CStr`. Nothing in 0.6 blocked the port. objc2 and the frameworks are pulled without default
features, as `gpui_platform_ios` does.

## How it fits

- **`Adapter`** (low level): one per `UIView`. The view's owner forwards `isAccessibilityElement`,
  `accessibilityElements` and `accessibilityHitTest:` to it, calls `view_did_appear`, and sends each `TreeUpdate`
  through `update_if_active`, raising the returned `QueuedEvents` with no borrow held. gpui_platform_ios's host uses it
  (`host_factory`), giving it the text input view and native views (`set_text_input_view`, `set_native_views`).
- **`SubclassingAdapter`**: the same without touching the view's class code: it subclasses the view at run time.
  It must exist before anything key-value observes the view (`Error::ObservedView` otherwise).
- Which nodes VoiceOver reaches ([filters.rs](../crates/ios/src/filters.rs), `Exposure`): AccessKit's rule (a node
  with a value or actions is a leaf, its children only label it; one with focusable children is a container), except
  that a node with a child to act on (a select's Clear, a toast's close) stands beside its children, as Flutter's
  `SemanticsObjectContainer` ([container.rs](../crates/ios/src/container.rs)) — the window and roles iOS shows as
  containers (lists, groups, landmarks, dialogs: a semantic group) keep AccessKit's rule.
- Activation: the app's tree is first requested when UIKit asks the view for its elements, or when the view
  appears while VoiceOver, Switch Control or Speak Screen runs; when all of them stop (UIKit's status
  notifications), the adapter deactivates. Until the app gives a tree, a placeholder window node answers.

Off iOS the crate is empty (`#![cfg(target_os = "ios")]`), so the workspace builds and tests on Linux unchanged.

## Tests

AccessKit's ported tests are the spec: 70 unit tests (`node.rs`, `filters.rs`: labels, values, traits, containers,
frames, focusability, hit testing) and its 9 `SubclassingAdapter` integration tests (`tests/integration`, a
`harness = false` binary so UIKit runs on the main thread), with Flutter's 35 oracle rows beside them
([ios-a11y-oracle.md](ios-a11y-oracle.md)). They need UIKit, so they run on the iOS simulator, not
the host: the pure rules (`NodeWrapper`, the filters) share files with UIKit code, and splitting them out would
break AccessKit's file layout (AGENTS.md porting rule 2). On a Mac with a booted simulator:

```sh
IPHONEOS_DEPLOYMENT_TARGET=17.0 CARGO_TARGET_AARCH64_APPLE_IOS_SIM_RUNNER="xcrun simctl spawn booted" \
  cargo test -p parallax-ios --target aarch64-apple-ios-sim
cargo clippy -p parallax-ios --target aarch64-apple-ios-sim --all-targets
```

`simctl spawn` runs the test binary inside the booted simulator, no app bundle needed. VoiceOver itself is the
owner's check.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
