# Rust binds nativeAnswer and nativeEvent with RegisterNatives and calls the methods by name; R8 cannot see either.
-keep class io.github.xuckless.parallax.background.BackgroundTasks { *; }
-keep class io.github.xuckless.parallax.background.BackgroundTasks$Job
