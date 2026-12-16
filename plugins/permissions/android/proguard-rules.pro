# Rust binds nativeAnswer with RegisterNatives and calls the methods by name; R8 cannot see either.
-keep class io.github.xuckless.parallax.permissions.Permissions { *; }
-keep class io.github.xuckless.parallax.permissions.Permissions$* { *; }
