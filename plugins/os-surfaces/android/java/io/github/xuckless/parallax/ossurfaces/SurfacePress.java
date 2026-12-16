// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismWidget.java (`Action`, the widget
// button's broadcast) @ d8dad48. Copyright (c) 2026 Prism contributors. MIT OR Apache-2.0, see
// third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md. Parallax changes: names; the app is started
// with ParallaxStartWithoutWindow and the press goes to Rust's one way in; dropped: the async job and its finishing
// (dispatching an action is synchronous).
package io.github.xuckless.parallax.ossurfaces;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;

import io.github.xuckless.parallax.ParallaxStartWithoutWindow;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * A surface button's press: a broadcast here, in the app's process, without opening the app. The app's Rust side is
 * started without a window when it is not running, then hears the press (src/android.rs). Declared in
 * android/application.xml.
 */
public final class SurfacePress extends BroadcastReceiver {
    /** Presses Rust could not hear yet (its natives are bound on its first call); main thread. */
    private static final List<String[]> waiting = new ArrayList<>();

    /** The broadcast a button sends: `{k: kind, a: action, p: payload}`. */
    static PendingIntent intent(Context c, JSONObject action) {
        String kind = action.optString("k"), name = action.optString("a"), payload = action.optString("p");
        Intent i = new Intent(c, SurfacePress.class)
                .putExtra("kind", kind).putExtra("action", name).putExtra("payload", payload);
        // One pending intent per action and payload (extras do not tell them apart).
        i.setData(Uri.parse("parallax-surface-press:" + Uri.encode(kind) + "/" + Uri.encode(name) + "/"
                + Uri.encode(payload)));
        return PendingIntent.getBroadcast(c, (kind + "\n" + name + "\n" + payload).hashCode(), i,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    /** Runs `action` in the app as a button's press does; for a control's tile (parallax-home-screen-widgets). */
    public static void send(Context c, String kind, String action, String payload) {
        c.sendBroadcast(new Intent(c, SurfacePress.class)
                .putExtra("kind", kind).putExtra("action", action).putExtra("payload", payload));
    }

    @Override
    public void onReceive(Context c, Intent i) {
        // On the main thread: the app's launch runs now when it was not running.
        ParallaxStartWithoutWindow.start(c);
        String action = i.getStringExtra("action"), payload = i.getStringExtra("payload");
        if (action == null) return;
        String[] press = {action, payload == null ? "" : payload};
        try {
            nativePressed(press[0], press[1]);
        } catch (UnsatisfiedLinkError notBound) {
            waiting.add(press);
        }
    }

    /** From Rust, once it bound the natives: the presses that waited. */
    static void heard() {
        List<String[]> presses = new ArrayList<>(waiting);
        waiting.clear();
        for (String[] press : presses) nativePressed(press[0], press[1]);
    }

    private static native void nativePressed(String action, String payload);
}
