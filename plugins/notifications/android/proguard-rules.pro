# Rust binds nativeAnswer and nativeEvent with RegisterNatives and calls the methods by name; R8 cannot see either.
-keep class io.github.xuckless.parallax.notifications.Notifications { *; }
-keep class io.github.xuckless.parallax.notifications.PublisherReceiver
-keep class io.github.xuckless.parallax.notifications.ActionReceiver
