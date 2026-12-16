# Android keys

How a key press becomes a GPUI event in [`parallax-android`](../crates/android/src/lib.rs). The backend around it:
[android.md](android.md); the touch path it mirrors: [android-touch.md](android-touch.md). Why the Java is Flutter's:
[porting rules](rules/porting.md); ledger rows in
[PORTED.md](../third_party/flutter/PORTED.md).

## The path

1. **View.** [`ParallaxSurfaceView`](../crates/android/java/io/github/xuckless/parallax/ParallaxSurfaceView.java) is
   focusable and takes focus when attached (without focus keys stop at the DecorView). `dispatchKeyEvent` is
   `FlutterView`'s: start or end key tracking, then hand the event to the `KeyboardManager`.
2. **Java, ported.** [`KeyboardManager`](../crates/android/java/io/github/xuckless/parallax/KeyboardManager.java) offers
   each event to its one responder, [`KeyEmbedderResponder`](../crates/android/java/io/github/xuckless/parallax/KeyEmbedderResponder.java),
   which maps scan code and key code to Flutter's physical and logical keys with
   [`KeyboardMap`](../crates/android/java/io/github/xuckless/parallax/KeyboardMap.java), synthesizes the events that bring
   Shift, Ctrl, Alt and Caps Lock in line with the event's meta state, and packs each event with
   [`KeyData.toBytes`](../crates/android/java/io/github/xuckless/parallax/KeyData.java). The changes: the packet goes
   to the static native `nativeDispatchKeyData(activity, buffer, canceled)` instead of the `flutter/keydata` channel, and its return value
   is the framework's reply, synchronously (GPUI runs on the main thread).
3. **Unhandled keys.** As in Flutter, `KeyboardManager` then offers a key GPUI did not handle to the text input
   (`ViewDelegate.onTextInputKeyEvent` → `TextInputPlugin.handleKeyEvent`, [android-text-input.md](android-text-input.md)), and otherwise redispatches it to the root
   view, which hands it on to Android: volume to the system, an unclaimed back to the Activity.
4. **JNI.** A row in `natives` in [host.rs](../crates/android/src/host.rs) borrows the buffer for the call and hands
   it to `Shell::key` with the Android event's `isCanceled()` and `getMetaState()` (`KeyEventExtras`: key data has
   no field for them), which returns GPUI's answer. Keys from a view whose Activity does not own the window are
   dropped unhandled ([android-lifecycle.md](android-lifecycle.md#several-activities)).
5. **Decoder and table.** [keys.rs](../crates/android/src/keys.rs) reads the packet with Flutter's layout (the `Field`
   enum: `charSize`, then `key_data.h`'s `KeyData` in order, then the UTF-8 character). The `KEYS` table maps a Flutter
   logical key to GPUI: a key name (`left`, `enter`, `f5`), a modifier, Caps Lock or Back; printable keys in Flutter's
   Unicode plane are their own character. Logical keys without a row send nothing and go back to Android.
6. **GPUI.** `Keyboard::input` decides, `Keyboard::reply` reads GPUI's answer; the keyboard is not borrowed while GPUI
   runs. Keys become `KeyDown` (repeat: `is_held`) and `KeyUp` with the held modifiers; `key_char` is Flutter's character
   unless it is a control character. A keystroke's modifiers are the held ones plus its own event's meta state
   (the `META` table): Flutter 3.50.1's responder trusts a virtual keyboard's meta state and synthesizes no modifier
   events for it, and Gboard's select mode (text-editing panel, Select on) sends arrows with `META_SHIFT_ON` and no
   Shift held. A Shift + arrow GPUI leaves unhandled goes to the ported `InputConnectionAdaptor`, which extends the
   selection as Flutter does. Modifier keys become `ModifiersChanged` only, as on GPUI's other platforms; Caps
   Lock toggles on its down. `PlatformWindow::modifiers` and `capslock` read the same state.

## Back

Moved to [android-back-key.md](android-back-key.md).

## Not yet

- **Keyboard layout.** `keyboard_layout` and `keyboard_mapper` are still stubs ([android-stubs.md](android-stubs.md)).
- The device type field. (API 33+ back goes to the Activity's back callback instead of the key path:
  [android-predictive-back.md](android-predictive-back.md).)

## Changing it

- **Flutter changes a file** (`scripts/flutter-diff.sh`): port the Java change; for `key_data.h` edit `Field` or
  `KEY_EVENT_TYPES` in Flutter's order. `KeyboardMap.java` is generated: copy it again whole.
- **Map another key:** add a row to `KEYS` with its value and name from `KeyboardMap.keyCodeToLogical`, and a test row.
- **Check on the emulator:** `adb shell input keyevent 29` (a), `21` (left), `4` (back); `input keycombination 59 29`
  (shift+a). `Shell::key` logs each packet and its step with `log::debug!`. Injected events have meta state 0 on the
  virtual keyboard device, so the responder (as in Flutter) synthesizes a Shift release right after the press; a hardware
  keyboard keeps it held.
- Tests: `cargo test -p parallax-android` (`keys::tests`: one row per key sequence and per packet case) and
  `scripts/java-test.sh` (Flutter's `KeyboardManagerTest` on Robolectric, [android-tests.md](android-tests.md)).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
