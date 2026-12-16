// Ported from Expo's packages/expo-location/android/src/main/java/expo/modules/location @ e9e324c (Copyright (c) 2015-present 650 Industries, Inc.;
// MIT, third_party/expo/LICENSE): services/BaseForegroundTaskService.kt (the foreground notification and channel, `startForeground`
// rejected as a typed exception, `stop`) and taskConsumers/LocationTaskConsumer.kt (location updates while the service runs).
// Dropped: expo-task-manager and its task consumers, the bound service, geofencing and motion activity, colours and icon meta-data,
// FusedLocation (the framework's LocationManager serves). Changed: Kotlin to Java; one foreground service of type `location`, restarted with
// its options by the system (START_REDELIVER_INTENT); each fix is told to Rust after ParallaxStartWithoutWindow.start.

package io.github.xuckless.parallax.backgroundlocation;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.Build;
import android.os.IBinder;
import android.os.Looper;
import io.github.xuckless.parallax.ParallaxStartWithoutWindow;
import io.github.xuckless.parallax.permissions.Permissions;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONObject;

/** Following the person with the app closed. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class BackgroundLocation {
    private BackgroundLocation() {}

    private static final String BACKGROUND = Manifest.permission.ACCESS_BACKGROUND_LOCATION;
    private static final String CHANNEL = "parallax_background_location";
    private static final List<String[]> held = new ArrayList<>();
    private static boolean listening;
    private static Follow running;

    /** {@code permission}, {@code ask_permission}, {@code start} (the options as JSON) or {@code stop}. */
    public static void call(Context context, long reply, String name, String argument) {
        try {
            switch (name) {
                case "permission":
                    nativeAnswer(reply, null, word(context));
                    break;
                case "ask_permission":
                    if (!(context instanceof Activity)) {
                        nativeAnswer(reply, "failed", "asking needs a window");
                        break;
                    }
                    // Android 11 and later send the person to the app's settings page and answer when they come back.
                    Permissions.ask((Activity) context, BACKGROUND, w -> nativeAnswer(reply, null, word(context)));
                    break;
                case "start":
                    if (!held(context, BACKGROUND)) {
                        nativeAnswer(reply, "not_allowed", "the person has not allowed location all the time");
                        break;
                    }
                    context.startForegroundService(new Intent(context, Follow.class).putExtra("json", argument));
                    nativeAnswer(reply, null, "done");
                    break;
                case "stop":
                    context.stopService(new Intent(context, Follow.class));
                    nativeAnswer(reply, null, "done");
                    break;
                default:
                    nativeAnswer(reply, "failed", "unknown call");
            }
        } catch (Exception e) {
            nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
        }
    }

    /** Sends what was held, and what comes from now on. */
    public static void watch(Context context) {
        listening = true;
        List<String[]> now = new ArrayList<>(held);
        held.clear();
        for (String[] event : now) nativeEvent(event[0], event[1]);
    }

    private static void tell(Context context, String name, String json) {
        if (listening) nativeEvent(name, json);
        else held.add(new String[] {name, json});
        ParallaxStartWithoutWindow.start(context);
    }

    private static boolean held(Context context, String permission) {
        return context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED;
    }

    private static String word(Context context) {
        if (held(context, BACKGROUND)) return "allowed";
        return context instanceof Activity ? Permissions.check((Activity) context, BACKGROUND) : "not_asked";
    }

    private static String json(android.location.Location at) throws Exception {
        JSONObject out = new JSONObject().put("latitude", at.getLatitude()).put("longitude", at.getLongitude()).put("time", at.getTime());
        if (at.hasAccuracy()) out.put("accuracy", at.getAccuracy());
        if (at.hasAltitude()) out.put("altitude", at.getAltitude());
        if (at.hasSpeed()) out.put("speed", at.getSpeed());
        if (at.hasBearing()) out.put("heading", at.getBearing());
        return out.toString();
    }

    /** BaseForegroundTaskService and LocationTaskConsumer: the foreground service that asks the system for fixes. */
    public static final class Follow extends Service implements LocationListener {
        @Override
        public IBinder onBind(Intent intent) {
            return null;
        }

        @Override
        public int onStartCommand(Intent intent, int flags, int startId) {
            running = this;
            try {
                JSONObject options = new JSONObject(intent.getStringExtra("json"));
                NotificationChannel channel = new NotificationChannel(
                        CHANNEL, getApplicationInfo().loadLabel(getPackageManager()), NotificationManager.IMPORTANCE_LOW);
                ((NotificationManager) getSystemService(NOTIFICATION_SERVICE)).createNotificationChannel(channel);
                Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                        .setContentTitle(options.optString("title"))
                        .setContentText(options.optString("text"))
                        .setSmallIcon(getApplicationInfo().icon != 0 ? getApplicationInfo().icon : android.R.drawable.ic_menu_mylocation)
                        .setCategory(Notification.CATEGORY_SERVICE)
                        .setOngoing(true);
                Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
                if (open != null) {
                    open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
                    builder.setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE));
                }
                startForeground(481757, builder.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION);
                LocationManager manager = (LocationManager) getSystemService(LOCATION_SERVICE);
                manager.removeUpdates(this);
                String provider = options.optBoolean("precise", true) && manager.isProviderEnabled(LocationManager.GPS_PROVIDER)
                        ? LocationManager.GPS_PROVIDER : LocationManager.NETWORK_PROVIDER;
                manager.requestLocationUpdates(provider, 1000, (float) options.optDouble("distance", 10), this, Looper.getMainLooper());
            } catch (Exception e) {
                // ForegroundServiceStartNotAllowedException and its kin, or no permission: not started from where Android allows.
                tell(this, "failed", String.valueOf(e.getMessage()));
                stopSelf();
            }
            return START_REDELIVER_INTENT;
        }

        @Override
        public void onLocationChanged(android.location.Location at) {
            try {
                tell(this, "location", json(at));
            } catch (Exception e) {
                tell(this, "failed", String.valueOf(e.getMessage()));
            }
        }

        // Older Android versions have no default for this one (robius-location's note).
        @Override
        public void onLocationChanged(List<android.location.Location> locations) {
            for (android.location.Location at : locations) onLocationChanged(at);
        }

        @Override
        public void onDestroy() {
            ((LocationManager) getSystemService(LOCATION_SERVICE)).removeUpdates(this);
            if (running == this) running = null;
            super.onDestroy();
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);

    private static native void nativeEvent(String name, String json);
}
