# Android back key

How Android's back key and button reach GPUI and an app's `on_back_gesture` ([android-keys.md](android-keys.md) has the key path; predictive back: [android-predictive-back.md](android-predictive-back.md)).

**An app that takes back must say so.** Call `window.set_framework_handles_back(true)` on every draw while an element
claims back (`on_back_gesture`), as Flutter's `SystemNavigator.setFrameworkHandlesBack` ([patch 0100](../patches/0100-framework-handles-back.patch),
ORed over the draw; parallax-motion's navigator does it for its page stack). On Android 13+ with predictive back
(`enableOnBackInvokedCallback`, which Parallax's manifest sets) `KEYCODE_BACK` no longer reaches the view: back arrives
through the Activity's back callback, which is registered only while the app says it handles back
([android-predictive-back.md](android-predictive-back.md)). Without the call, back finishes the Activity there.

`KEYCODE_BACK` (Flutter's `goBack`; below API 33, or 33+ while no callback is registered) becomes upstream's
[`BackGestureEvent`](../upstream/gpui/src/gestures.rs): `Started` on the press, at
`BackGestureEvent::key_press_position` (the window's left edge, mid-height: GPUI hit-tests back gestures and a key has
no position), with `source: BackGestureSource::Key`, so
`Window::pointer_source()` is `None` during it ([patch 0008](../patches/0008-back-gesture-source.patch), [0003](pointer-source.md)). An element with `on_back_gesture` claims it
(`default_prevented`); then repeats are swallowed and the release sends `Committed`, or `Cancelled` when Android
cancelled it (`FLAG_CANCELED`, passed next to the packet because key data has no field for it). Unclaimed, the press and release
go to Android, whose default finishes the Activity. One state enum, `Back::{Idle, Offered, Claimed}`, and one
`Back::next(state, BackEvent) → (state, Outcome)` that both `Keyboard::input` (back key events) and `Keyboard::reply`
(GPUI's answers) call; `keys::tests::back_transitions` has a row per (state, event).

Claiming works after typing because of [patch 0006](../patches/0006-claim-back-gesture-after-key-input.patch):
upstream's `on_back_gesture` tested `hitbox.is_hovered`, which is false while the last input was a key (keyboard
modality hides hover), and a back gesture does not change the modality, so no element could claim a back press until
the next touch. The patch hit-tests the gesture's own position regardless of modality; its window test has a row per
preceding input (key press, touch).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
