// Follows Expo's packages/expo-location/android/src/main/java/expo/modules/location/services/BaseForegroundTaskService.kt @ e9e324c (Copyright
// (c) 2015-present 650 Industries, Inc., MIT, third_party/expo/LICENSE): a foreground service with a low-importance channel, a tap that
// opens the app, `startForeground` rejected as a typed exception, `stop`. Dropped: Expo's bound service, task consumers, colours, icon
// meta-data, `killService`. Changed: one service for every job, typed `dataSync` (the reason Google Play asks for), a progress bar
// and a Stop action, answers to Rust's pointer.

package io.github.xuckless.parallax.longrunning;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import io.github.xuckless.parallax.ParallaxStartWithoutWindow;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONObject;

/** Jobs the person started, as a foreground service. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class LongRunning {
    private LongRunning() {}

    private static final String CHANNEL = "parallax_long_running";
    private static final String STOP = "parallax.long_running.stop";
    private static final Map<String, Notification.Builder> jobs = new HashMap<>();
    private static final List<String[]> held = new ArrayList<>();
    private static boolean listening;
    private static Job service;

    /** {@code start} (JSON), {@code progress} ({@code id, fraction, text}) or {@code finish} ({@code id, ok}). */
    public static void call(Context context, long reply, String name, String argument) {
        try {
            JSONObject json = new JSONObject(argument);
            String id = json.getString("id");
            switch (name) {
                case "start":
                    context.startForegroundService(new Intent(context, Job.class).putExtra("json", argument));
                    break;
                case "progress":
                    Notification.Builder builder = jobs.get(id);
                    if (builder == null) throw new Exception("no such job: " + id);
                    builder.setProgress(1000, (int) Math.round(json.getDouble("fraction") * 1000), false);
                    if (!json.isNull("text")) builder.setContentText(json.getString("text"));
                    manager(context).notify(id.hashCode(), builder.build());
                    break;
                case "finish":
                    jobs.remove(id);
                    manager(context).cancel(id.hashCode());
                    if (jobs.isEmpty() && service != null) service.stop();
                    break;
                default:
                    nativeAnswer(reply, "failed", "unknown call");
                    return;
            }
            nativeAnswer(reply, null, "done");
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

    private static void tell(Context context, String name, String id) {
        String json = "{\"id\":" + JSONObject.quote(id) + "}";
        if (listening) nativeEvent(name, json);
        else held.add(new String[] {name, json});
        ParallaxStartWithoutWindow.start(context);
    }

    private static NotificationManager manager(Context context) {
        return (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
    }

    /** BaseForegroundTaskService: the foreground service all jobs share. */
    public static final class Job extends Service {
        @Override
        public IBinder onBind(Intent intent) {
            return null;
        }

        @Override
        public int onStartCommand(Intent intent, int flags, int startId) {
            service = this;
            if (STOP.equals(intent.getAction())) {
                tell(this, "stop", intent.getStringExtra("id"));
                return START_NOT_STICKY;
            }
            try {
                JSONObject json = new JSONObject(intent.getStringExtra("json"));
                String id = json.getString("id");
                NotificationChannel channel = new NotificationChannel(
                        CHANNEL, getApplicationInfo().loadLabel(getPackageManager()), NotificationManager.IMPORTANCE_LOW);
                manager(this).createNotificationChannel(channel);
                Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                        .setContentTitle(json.optString("title"))
                        .setContentText(json.optString("text"))
                        .setSmallIcon(getApplicationInfo().icon != 0 ? getApplicationInfo().icon : android.R.drawable.stat_sys_download)
                        .setCategory(Notification.CATEGORY_PROGRESS)
                        .setOngoing(true)
                        .setProgress(1000, 0, false);
                Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
                if (open != null) {
                    open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
                    builder.setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE));
                }
                Intent stop = new Intent(this, Job.class).setAction(STOP).putExtra("id", id);
                builder.addAction(new Notification.Action.Builder(null, getString(android.R.string.cancel),
                        PendingIntent.getService(this, id.hashCode(), stop, PendingIntent.FLAG_IMMUTABLE)).build());
                jobs.put(id, builder);
                // dataSync: the type Google Play wants a reason for (docs/services-phone.md).
                startForeground(id.hashCode(), builder.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } catch (Exception e) {
                // ForegroundServiceStartNotAllowedException and its kin: not started from where Android allows.
                stopSelf();
            }
            return START_NOT_STICKY;
        }

        void stop() {
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
            if (service == this) service = null;
        }

        @Override
        public void onDestroy() {
            if (service == this) service = null;
            super.onDestroy();
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);

    private static native void nativeEvent(String name, String json);
}
