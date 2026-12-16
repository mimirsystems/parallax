// Follows project-robius/robius-location's src/sys/android/mod.rs and LocationCallback.java @ 1974355 (`LocationManager`, `getCurrentLocation`
// on API 30 and later, `requestLocationUpdates`, a callback that is both a `Consumer` and a `LocationListener`; Rust over JNI, here in
// Java). MIT, see third_party/robius/LICENSE. Dropped: the `Handler` trait, the `Access` choice, the pointer-pair callbacks. Changed:
// before API 30 `requestSingleUpdate`; the permission is asked through parallax-permissions' Permissions.java (its words); a fix is JSON.

package io.github.xuckless.parallax.location;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.Build;
import android.os.Looper;
import io.github.xuckless.parallax.permissions.Permissions;
import java.util.List;
import org.json.JSONObject;

/** Where the device is. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class Location {
    private Location() {}

    private static final String FINE = Manifest.permission.ACCESS_FINE_LOCATION;
    private static final String COARSE = Manifest.permission.ACCESS_COARSE_LOCATION;
    private static LocationListener watching;

    /** {@code permission}, {@code ask_permission}, {@code current}, {@code start} or {@code stop}; the argument is the accuracy. */
    public static void call(Context context, long reply, String name, String argument) {
        boolean precise = argument.equals("precise");
        try {
            switch (name) {
                case "permission":
                    nativeAnswer(reply, null, word(context, precise));
                    break;
                case "ask_permission":
                    if (!(context instanceof Activity)) {
                        nativeAnswer(reply, "failed", "asking needs a window");
                        break;
                    }
                    Permissions.ask((Activity) context, new String[] {FINE, COARSE}, w -> nativeAnswer(reply, null, word(context, precise)));
                    break;
                case "current":
                    current(context, reply, precise);
                    break;
                case "start":
                    start(context, precise);
                    nativeAnswer(reply, null, "done");
                    break;
                case "stop":
                    stop(context);
                    nativeAnswer(reply, null, "done");
                    break;
                default:
                    nativeAnswer(reply, "failed", "unknown call");
            }
        } catch (SecurityException e) {
            nativeAnswer(reply, "not_allowed", "the person has not allowed location");
        } catch (Exception e) {
            nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
        }
    }

    /** Nothing to bind: events start with {@code start}. */
    public static void watch(Context context) {}

    private static boolean held(Context context, String permission) {
        return context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED;
    }

    /** The permission's word: fine held is {@code allowed}, coarse alone is {@code limited} when precise was asked. */
    private static String word(Context context, boolean precise) {
        if (held(context, FINE)) return "allowed";
        if (held(context, COARSE)) return precise ? "limited" : "allowed";
        return context instanceof Activity ? Permissions.check((Activity) context, FINE) : "not_asked";
    }

    private static LocationManager manager(Context context) {
        return (LocationManager) context.getSystemService(Context.LOCATION_SERVICE);
    }

    /** GPS for precise when the person gave fine, the network's otherwise. */
    private static String provider(Context context, boolean precise) {
        LocationManager manager = manager(context);
        if (precise && held(context, FINE) && manager.isProviderEnabled(LocationManager.GPS_PROVIDER)) return LocationManager.GPS_PROVIDER;
        if (manager.isProviderEnabled(LocationManager.NETWORK_PROVIDER)) return LocationManager.NETWORK_PROVIDER;
        return null;
    }

    private static String json(android.location.Location at) throws Exception {
        JSONObject out = new JSONObject().put("latitude", at.getLatitude()).put("longitude", at.getLongitude()).put("time", at.getTime());
        if (at.hasAccuracy()) out.put("accuracy", at.getAccuracy());
        if (at.hasAltitude()) out.put("altitude", at.getAltitude());
        if (at.hasSpeed()) out.put("speed", at.getSpeed());
        if (at.hasBearing()) out.put("heading", at.getBearing());
        return out.toString();
    }

    @SuppressWarnings("deprecation")
    private static void current(Context context, long reply, boolean precise) {
        String provider = provider(context, precise);
        if (provider == null) {
            nativeAnswer(reply, "no_fix", "no location provider is on");
            return;
        }
        if (Build.VERSION.SDK_INT >= 30) {
            manager(context).getCurrentLocation(provider, null, context.getMainExecutor(), at -> {
                try {
                    if (at == null) nativeAnswer(reply, "no_fix", "the device could not tell where it is");
                    else nativeAnswer(reply, null, json(at));
                } catch (Exception e) {
                    nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
                }
            });
        } else {
            manager(context).requestSingleUpdate(provider, new Listener(reply), Looper.getMainLooper());
        }
    }

    private static void start(Context context, boolean precise) {
        stop(context);
        String provider = provider(context, precise);
        if (provider == null) throw new IllegalStateException("no location provider is on");
        watching = new Listener(0);
        // A second apart, five metres: the portal's step on the desktop too.
        manager(context).requestLocationUpdates(provider, 1000, 5, watching, Looper.getMainLooper());
    }

    private static void stop(Context context) {
        if (watching != null) manager(context).removeUpdates(watching);
        watching = null;
    }

    /** LocationCallback: one object is both the single answer ({@code reply} set) and the stream's listener. */
    private static final class Listener implements LocationListener {
        private final long reply;

        Listener(long reply) {
            this.reply = reply;
        }

        @Override
        public void onLocationChanged(android.location.Location at) {
            try {
                if (reply != 0) nativeAnswer(reply, null, json(at));
                else nativeEvent("location", json(at));
            } catch (Exception e) {
                if (reply != 0) nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
            }
        }

        // robius-location notes the missing default method on older Android versions.
        @Override
        public void onLocationChanged(List<android.location.Location> locations) {
            for (android.location.Location at : locations) onLocationChanged(at);
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);

    private static native void nativeEvent(String name, String json);
}
