# Rust binds SurfacePress's native and calls `heard` over JNI by name; R8 cannot see it. LiveUpdates and the widgets
# call Surface from other packages.
-keep class io.github.xuckless.parallax.ossurfaces.SurfacePress { *; }
-keep class io.github.xuckless.parallax.ossurfaces.Surface { *; }
