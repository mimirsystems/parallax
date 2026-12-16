# Rust calls `reload` over JNI by name, and cargo parallax's generated subclasses extend the class; R8 cannot see it.
-keep class io.github.xuckless.parallax.homescreenwidgets.HomeScreenWidget { *; }
-keep class io.github.xuckless.parallax.homescreenwidgets.ControlTile { *; }
