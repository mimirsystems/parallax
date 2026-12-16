# Rust calls these over JNI by name and binds SurfacePress's native; R8 cannot see it.
-keep class io.github.xuckless.parallax.liveactivities.LiveUpdates { *; }
-keep class io.github.xuckless.parallax.liveactivities.SurfacePress { *; }
