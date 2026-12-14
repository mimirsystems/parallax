# Core crates' public surface

What `parallax-platform`, `parallax-android`, `parallax-ios` and `parallax-web` expose, so later core changes are not
breaking changes. Apps and plugins reach them through the facade ([`crates/parallax`](../crates/parallax/src/lib.rs));
the versioning rules are in [api-stability.md](api-stability.md).

## Public (Tier A)

| Crate | Items |
|---|---|
| [`parallax-platform`](../crates/platform/src/lib.rs) | `Target`, `CURRENT_TARGET`, `current_platform`, `Error`, `web_init` (wasm) |
| [`behaviour`](../crates/platform/src/behaviour.rs) | the behaviour table: `TABLE`, `Behaviour` and its field types, `behaviour`, `web_behaviour`, `current_behaviour`, `device_behaviour`, `DeviceInput` (`device_input`: `probe`, `primary_input`), `Behaviour::gesture_tuning`, the `k*` sizes, `Haptic` and `Overscroll` re-exports |
| [`parallax-android`](../crates/android/src/lib.rs) | native views (`in_surface`, `with_activity`), `share_text`, `touch_slop`, `jni` (the crate plugins call Java with), `Error` (Android only) |
| [`parallax-web`](../crates/web/src/lib.rs) | `set_semantics_mode`, `SemanticsMode` |
| [`parallax-ios`](../crates/ios/src/lib.rs) | `host_factory`, `Error` (iOS only); apps never name it |

`cargo-parallax` is a binary only: it has no library surface.

## Hidden (`#[doc(hidden)]`)

Public for a sibling crate or for tests outside the crate, never for apps, and not covered by semver:

- `parallax-platform`: `web_platform`, `Behaviour::retune`, `TuningSource` (the facade's `run` and slop hook).
- `parallax-android`: `android_main!`, `on_load`, `TouchSlopChanged` (what the facade's `android_main!` expands
  to), `current_platform` (the platform table's Android arm).
- `parallax-web`: the `semantics` module (the ported Flutter tests in `tests/`) and `Semantics` (the facade's `run`).
- `parallax-ios`: `Adapter`, `SubclassingAdapter`, `QueuedEvents` and the objc2 re-exports (the ported AccessKit
  tests in `tests/integration`).

Everything else is crate-private (`TABLE`, `Row`, `Status` and `lookup` of the platform table,
`detect_operating_system`).

## Rules

- Every public item is documented: each crate has `#![warn(missing_docs)]`, and CI's clippy turns it into an error.
- **Structs that grow** are `#[non_exhaustive]`: `Behaviour`, `SelectionRules`, `Haptics`, and GPUI's
  `GestureTuning` ([patch 0125](../patches/0125-gesture-tuning-non-exhaustive.patch)). Read them, or change fields on
  a copy (`let mut tuning = cx.gesture_tuning(); tuning.touch_slop = px(12.);`); struct literals do not compile
  outside the defining crate.
- **Error enums** are `#[non_exhaustive]`: match them with a final `_` arm.
- **Value enums stay exhaustive** (`Target`, the selection enums, `SemanticsMode`): a new variant is a new line, so
  every `match` keeps telling its author what to handle.
- A new public item needs a reason an app or plugin calls it; otherwise `pub(crate)`, or `#[doc(hidden)]` when a
  sibling crate or an out-of-crate test needs it.

## GPUI types our patches add or grow

They reach apps as `parallax::gpui` (Tier B). `GestureTuning` (apps build it to override the behaviour table, 0125),
`TouchEvent` and `BackGestureEvent` (backends and tests build them; `new` plus `with_*`, 0126) are
`#[non_exhaustive]`. The rest stay as upstream writes them: every backend builds or matches them, so the attribute
would reach into most backend files, against patch rule 4's small-hooks rule. Each new field or variant there is
a next-line change, noted in that line's migration guide:

| Type | Patches | Apps |
|---|---|---|
| `TouchEvent` (grew `device`) | 0003, 0126 | read; tests build it (`TouchEvent::new` + `with_*`) |
| `BackGestureEvent` (grew `source`) | 0008, 0126 | read; tests build it (`BackGestureEvent::new`) |
| `AccessibilityDisplaySettings` | 0039 | read |
| `PointerDevice`, `PointerSource` | 0003 | read, match |
| `ScrollPhysics`, `VelocityTrackerKind`, `Overscroll`, `Haptic`, `TouchDragKind` | 0011, 0012, 0017, 0018, 0044 | build (behaviour rows) |
| `KeyboardType`, `AutofillHint` | 0005 | build |
| `VelocityTracker`, `VelocityEstimate` | 0099 | call |
| `PathFilter` (new, `#[non_exhaustive]`: `new` + `extensions` / `mime`) | 0128 | build |

---
*Last updated: 2026-12-09 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
