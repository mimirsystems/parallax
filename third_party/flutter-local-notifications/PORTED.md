# Code ported from flutter_local_notifications

[MaikuB/flutter_local_notifications](https://github.com/MaikuB/flutter_local_notifications) is BSD-3-Clause (`LICENSE`
here). Pinned commit: `3a81a4214a22fd5e6d83dfdef63940aa61ffd026`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `flutter_local_notifications/android/src/main/java/com/dexterous/flutterlocalnotifications/FlutterLocalNotificationsPlugin.java` (`setProgressStyle`), `models/styles/ProgressStyle*.java` (the fields) | `3a81a42` | `plugins/live-activities/android/java/io/github/xuckless/parallax/liveactivities/LiveUpdates.java` (`promoted`), `plugins/live-activities/src/lib.rs` (`ProgressTrack`) | port | NotificationCompat (→ the platform's API 36 `ProgressStyle`), semantic styles, the tracker, start and end icons, Gson models (→ JSON from Rust) |

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
