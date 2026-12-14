# Code ported from Android's frameworks/base

[platform/frameworks/base](https://android.googlesource.com/platform/frameworks/base) (AOSP) is Apache-2.0 (`LICENSE`
here). Pin: `android-14.0.0_r1`, commit `299fe6f5d6fc6f1af7c3411dcf4e5efdf7217368`: later releases split events in C++.

| Upstream file | Commit | Ours | Kind | Left out or changed |
|---|---|---|---|---|
| `core/java/android/view/MotionEvent.java` (`split`) | `android-14.0.0_r1` | `crates/android/java/io/github/xuckless/parallax/MotionEventSplitter.java` | port | hidden API, so over the public one: times in ms, no display id, classification or cursor position; the pointers are a list of ids instead of bits; null when the event has none of them |
