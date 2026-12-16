# Code ported from tauri-plugin-notifications

[Choochmeque/tauri-plugin-notifications](https://github.com/Choochmeque/tauri-plugin-notifications) is `MIT` (`LICENSE` here, shipped as
`LICENSE-TAURI-NOTIFICATIONS`). One row per file that ports it (AGENTS.md porting rules 3, 4, 10). Pinned commit: `c542e20`. No Tauri
framework code is taken.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `android/src/main/java/app/tauri/notification/TauriNotificationManager.kt` (`buildNotification`, `createActionIntents`, `triggerScheduledNotification`, `setExactIfPossible`, `cancel`, `areNotificationsEnabled`, `TimedNotificationPublisher`), `ChannelManager.kt` (`createChannel`) | `c542e20` | `plugins/notifications/android/kotlin/io/github/xuckless/parallax/notifications/Notifications.kt` | port (Kotlin) | Tauri's plugin and `Invoke`, `Logger`, Jackson, the `Interval` and repeating `At` schedules (`NotificationSchedule.kt`'s `DateMatch`), stored notifications and their restore after a restart (`NotificationStorage.kt`, `LocalNotificationRestoreReceiver`), attachments, groups, big text and inbox styles, sounds, icon colours, the dismiss receiver, action groups. Changed: platform classes instead of AndroidX; a tap is a `parallax-notification:` link and a button a broadcast that starts the app with no window |
| `ios/Sources/NotificationHandler.swift`, `NotificationManager.swift`, `NotificationPlugin.swift` (`requestPermissions`, `checkPermissions`, trigger kinds, categories, text input actions, `willPresent`, `didReceive`) | `c542e20` | `plugins/notifications/apple/Notifications.swift` | port (Swift), with GPUI's `gpui_platform_macos/src/system_notifications.rs` as the oracle | the Tauri plugin and channels, attachments, groups, sounds, stored actions, the app delegate swizzle. Changed: one C entry point with a callback; the delegate is set on the iPhone only; the Mac's responses are GPUI's |
