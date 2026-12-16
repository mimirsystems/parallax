# Rust binds nativeAnswer and nativeEvent with RegisterNatives and calls the methods by name; R8 cannot see either.
-keep class io.github.xuckless.parallax.backgroundlocation.BackgroundLocation { *; }
-keep class io.github.xuckless.parallax.backgroundlocation.BackgroundLocation$Follow
