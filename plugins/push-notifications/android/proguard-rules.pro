# Rust binds nativeAnswer and nativeEvent with RegisterNatives and calls the methods by name; R8 cannot see either.
-keep class io.github.xuckless.parallax.push.Push { *; }
-keep class io.github.xuckless.parallax.push.PushService
-keep class io.github.xuckless.parallax.push.UnifiedPush$Receiver
# Made by name from the manifest (parallax.intent_reader.*).
-keep class io.github.xuckless.parallax.push.FirebaseTapReader { <init>(); }
