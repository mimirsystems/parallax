// Ported from flutter/packages packages/quick_actions/quick_actions_android/android/src/main/java/io/flutter/plugins/quickactions/QuickActions.java
// @ d97b6c3 (`setShortcutItems`, `clearShortcutItems`, `shortcutItemMessageToShortcutInfo`, `loadResourceId`, `getIntentToOpenMainActivity`).
// Copyright 2013 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Dropped: the Flutter plugin and Pigeon API,
// AndroidX's ShortcutManagerCompat (the framework's ShortcutManager serves from API 25), `getLaunchAction` and its extra. Changed: a
// shortcut's intent is a VIEW of `parallax-icon-action:<action name>`, which the Activity sends to the one way in (docs/app-opened.md).

package io.github.xuckless.parallax.appicon;

import android.content.Context;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.drawable.Icon;
import android.net.Uri;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

/** The launcher's long-press shortcuts. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class AppIcon {
    private AppIcon() {}

    /** {@code set_actions} (a JSON list of {@code id}, {@code title}, {@code icon}); the badge and progress have no Android call. */
    public static void call(Context context, long reply, String name, String argument) {
        try {
            if (!name.equals("set_actions")) {
                nativeAnswer(reply, "unsupported", "Android has no " + name);
                return;
            }
            ShortcutManager manager = context.getSystemService(ShortcutManager.class);
            JSONArray list = new JSONArray(argument);
            List<ShortcutInfo> shortcuts = new ArrayList<>();
            // Android shows as many as getMaxShortcutCountPerActivity() says (usually four or five).
            for (int i = 0; i < list.length() && i < manager.getMaxShortcutCountPerActivity(); i++) {
                JSONObject item = list.getJSONObject(i);
                String id = item.getString("id");
                Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName())
                        .setAction(Intent.ACTION_VIEW)
                        .setData(Uri.parse("parallax-icon-action:" + id))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
                ShortcutInfo.Builder builder = new ShortcutInfo.Builder(context, id)
                        .setShortLabel(item.getString("title"))
                        .setLongLabel(item.getString("title"))
                        .setIntent(open);
                int resource = item.isNull("icon") ? 0 : resource(context, item.getString("icon"));
                if (resource > 0) builder.setIcon(Icon.createWithResource(context, resource));
                shortcuts.add(builder.build());
            }
            manager.setDynamicShortcuts(shortcuts);
            nativeAnswer(reply, null, "done");
        } catch (Exception e) {
            nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
        }
    }

    /** Nothing is held: actions arrive through the Activity's link. */
    public static void watch(Context context) {}

    /** loadResourceId: the app's drawable, else mipmap, of that name. */
    @SuppressWarnings("DiscouragedApi")
    private static int resource(Context context, String icon) {
        int id = context.getResources().getIdentifier(icon, "drawable", context.getPackageName());
        return id != 0 ? id : context.getResources().getIdentifier(icon, "mipmap", context.getPackageName());
    }

    private static native void nativeAnswer(long reply, String errorName, String text);

    private static native void nativeEvent(String name, String json);
}
