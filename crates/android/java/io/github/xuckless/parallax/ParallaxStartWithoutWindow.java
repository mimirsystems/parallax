// Starts the app's Rust side with no Activity: a push, a scheduled job or a location update can run
// the app (its launch, globals, entities and timers) while no window is shown. A window opens later,
// when an Activity shows, as on any other start (docs/run-without-a-window.md).
//
// Its shape follows expo's TaskService.executeTask (expo/expo
// packages/expo-task-manager/android/src/main/java/expo/modules/taskmanager/TaskService.java @
// e9e324c, MIT): whoever the OS woke loads the app if it is not running yet, then hands its event
// over. Nothing of it is copied.
package io.github.xuckless.parallax;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;

/** For a plugin's Service, BroadcastReceiver or Worker that needs the app's Rust side running. */
public final class ParallaxStartWithoutWindow {
  private ParallaxStartWithoutWindow() {}

  /**
   * Loads the app's library and runs its launch, without a window, if it is not running yet. From
   * any {@link Context} and any thread: Rust is started on the main thread, at once when called
   * there, otherwise on its next turn. Calling it again, or with an Activity shown, does nothing.
   */
  public static void start(Context context) {
    Context app = context.getApplicationContext() == null ? context : context.getApplicationContext();
    Runnable start =
        () -> {
          // Once per process; loading again does nothing. The app's JNI_OnLoad binds the natives.
          System.loadLibrary(ParallaxActivity.libName(app));
          ParallaxSurfaceView.nativeApplicationContext(app);
          ParallaxSurfaceView.nativeStartWithoutWindow(
              app.getResources().getConfiguration().getLocales().toLanguageTags());
        };
    if (Looper.myLooper() == Looper.getMainLooper()) {
      start.run();
    } else {
      new Handler(Looper.getMainLooper()).post(start);
    }
  }
}
