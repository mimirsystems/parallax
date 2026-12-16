# Code ported from permission-handler

[Baseflow/flutter-permission-handler](https://github.com/Baseflow/flutter-permission-handler) is `MIT` (`LICENSE` here, shipped as
`LICENSE-PERMISSION-HANDLER`). One row per file that ports it (AGENTS.md porting rules 3, 4, 10). Pinned commit: `a19f4bf`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `permission_handler_android/android/src/main/java/com/baseflow/permissionhandler/AppSettingsManager.java` (`openAppSettings`) | `a19f4bf` | `plugins/permissions/android/java/io/github/xuckless/parallax/permissions/Permissions.java` | port (Java) | the Flutter channel, the success and error callbacks. Changed: answers to Rust's pointer |
| `permission_handler_android/android/src/main/java/com/baseflow/permissionhandler/PermissionUtils.java` (`toPermissionStatus`, `wasPermissionDeniedBefore`, `setPermissionDenied`, `clearPermissionDenied`) | `a19f4bf` | `plugins/permissions/android/java/io/github/xuckless/parallax/permissions/Permissions.java` | port (Java) | every permission group and manifest check, `strictestStatus`, services. Changed: statuses are words; one headless Fragment asks for one permission |
| `permission_handler_apple/ios/permission_handler_apple/Sources/permission_handler_apple/PermissionManager.m` (`openAppSettings`) | `a19f4bf` | `plugins/permissions/apple/Permissions.swift` | port (Objective-C to Swift) | the Flutter channel and every permission strategy (each service crate asks for its own). Added: macOS, a C entry point with a callback |
