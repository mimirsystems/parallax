// Follows expo/expo packages/expo-screen-capture/android/.../ScreenCaptureModule.kt (`FLAG_SECURE`),
// packages/expo-keep-awake/android/.../ExpoKeepAwakeManager.kt (`FLAG_KEEP_SCREEN_ON`) and
// packages/expo-screen-orientation/android/.../enums/OrientationAttr.kt (`ActivityInfo` constants) @ e9e324c, Kotlin to Java.
// Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE. Dropped: ExpoModulesCore,
// the screenshot listener, the permission request, tags, orientation change events.

package io.github.xuckless.parallax.screencontrol;

import android.app.Activity;
import android.content.pm.ActivityInfo;
import android.view.WindowManager;

/** Window flags and the requested orientation. {@code reply} is Rust's pointer (src/android.rs), given back once. */
public final class ScreenControl {
    private ScreenControl() {}

    public static void call(Activity activity, long reply, String name, String argument) {
        activity.runOnUiThread(() -> {
            boolean on = argument.equals("1");
            switch (name) {
                case "hide_from_capture":
                    flag(activity, WindowManager.LayoutParams.FLAG_SECURE, on);
                    break;
                case "keep_screen_on":
                    flag(activity, WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON, on);
                    break;
                case "lock_orientation":
                    activity.setRequestedOrientation(orientation(argument));
                    break;
                default:
                    nativeAnswer(reply, "failed", "unknown call");
                    return;
            }
            nativeAnswer(reply, null, "ok");
        });
    }

    private static void flag(Activity activity, int flag, boolean on) {
        if (on) activity.getWindow().addFlags(flag);
        else activity.getWindow().clearFlags(flag);
    }

    private static int orientation(String name) {
        switch (name) {
            case "portrait": return ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
            case "portrait_reversed": return ActivityInfo.SCREEN_ORIENTATION_REVERSE_PORTRAIT;
            case "landscape": return ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE;
            case "landscape_reversed": return ActivityInfo.SCREEN_ORIENTATION_REVERSE_LANDSCAPE;
            default: return ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);
}
