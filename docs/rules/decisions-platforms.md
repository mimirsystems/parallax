# Decisions: Android, iOS, touch and platform feel

Up: [AGENTS.md](../../AGENTS.md) · See also: [Android](../android.md), [behaviour table](../behaviour.md), [desktop touch](../desktop-touch-behaviour.md)

Settled: do not reopen without the owner.

| Topic | Decision |
|---|---|
| Minimum OS | iOS 17. Android API 28 (Android 9). |
| Android glue | Own small Activity and View; Flutter's self-contained touch, keyboard and text-input files ported as Java; Rust over JNI. No GameActivity. |
| Android threading | GPUI runs on the Android main (UI) thread, like `gpui_platform_ios` on UIKit's. IME queries are answered synchronously. No second UI thread. |
| Android fonts | Loaded on the main thread at startup. Measure; move off it only if startup exceeds the budget. |
| Android renderer startup | The wgpu renderer is created on the main thread (about 0.5 s on the emulator). Same rule as fonts: measure, move only if over budget. |
| Android emoji | Emoji glyphs are rasterized by Android itself (Canvas/Typeface over JNI) inside our Android text system and handed to GPUI's atlas, so every Android version draws its own colour emoji (COLRv1 included). |
| iOS text input limit | Fixes go in as patches to `gpui_platform_ios` until they total about 800 lines (ported test tables don't count) (the "Zed rejects 3" trigger returns if upstreaming resumes). Past that, iOS text input moves into its own Parallax crate. |
| iOS text selection | Native `UITextInteraction` on iOS. Flutter's selection behaviour is ported for Android and touch desktops. |
| Touch → mouse | On by default (upstream behaviour) on every target, explicit opt-out per element (`.on_touch`, deepest wins). Every pointer event's device (mouse, touch, pen) and whether it was synthesized are queryable; see [pointer-source.md](../pointer-source.md). |
| Platform feel | One visible target → behaviour table ([behaviour.md](../behaviour.md)), Flutter's per-platform values (they win over GPUI's until upstream matures on touch). Applied automatically by every Parallax entry point (`parallax::run`, the facade's `android_main!`) before app code; apps override with `parallax::set_gesture_tuning(cx, …)`, which keeps the override across device touch slop changes. |
| Desktop touch | First-class and always compiled in. No `touch` cargo feature. Behaviour depends on pointer type at runtime, never on OS. |
| Gesture parity | Checked by replaying recorded touch traces (Android emulator, iOS simulator, browser until the owner has devices) through the gesture and physics test tables; outcomes must match on every platform. |

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
