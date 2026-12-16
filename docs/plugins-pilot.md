# The plugin pilot

The sample plugin's checks (see [plugins.md](plugins.md)).

[examples/plugin-hello](../examples/plugin-hello/) is the template's output moved into the workspace (path deps).
Its greeting echoes a manifest `<meta-data>` and an Info.plist key, so one run proves each key. Results:

| Target | Check | Result |
|---|---|---|
| Android (emulator API 35, 2026-12-02) | `cargo parallax run android`, logcat `plugin-hello:` | "Hello from Java on Android 15, from the manifest"; `VIBRATE` granted (`dumpsys package`) |
| Android, release | `run android --release` (throwaway key): R8 keeps the class | the same line |
| iOS simulator (iOS 26.5, pixl-mac) | `link_ios`'s exact commands on the template's Swift, linked into a bare Rust binary with `cargo rustc`, run with `simctl spawn` | "Hello from Swift on iOS 26.5" (no bundle, so no Info.plist key). Owed: a full `run ios` of the example |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
