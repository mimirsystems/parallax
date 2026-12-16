// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismSurface.java (its Live Activities
// part: `activity`, the channel, the tag, how long an ended one stays) @ d8dad48. Copyright (c) 2026 Prism
// contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. And from MaikuB/flutter_local_notifications
// flutter_local_notifications/android/.../FlutterLocalNotificationsPlugin.java (`setProgressStyle`) @ 3a81a42.
// Copyright 2018 Michael Bui. BSD-3-Clause, see third_party/flutter-local-notifications/LICENSE. Ledgers:
// third_party/prism/PORTED.md, third_party/flutter-local-notifications/PORTED.md. Parallax changes: names; the content
// comes as ActivityContent's JSON with its id; Android 16's promoted Live Updates with a progress track (the platform's
// ProgressStyle, not NotificationCompat's; dropped: semantic styles and the tracker, start and end icons); results
// instead of PrismDevice.whenAllowed.
package io.github.xuckless.parallax.liveactivities;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.Context;
import android.os.Build;
import android.os.Bundle;
import android.service.notification.StatusBarNotification;
import android.util.DisplayMetrics;

import io.github.xuckless.parallax.ossurfaces.Surface;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Live Activities on Android: ongoing notifications drawn from a surface, or Live Updates with a progress track. */
public final class LiveUpdates {
    private LiveUpdates() {}

    static final String CHANNEL = "parallax.live";
    static final String TAG = "parallax.activity";
    /** The notification's extras: the activity's id (Rust's `ActivityId`) and `kind`, which `running` reads back after a relaunch. */
    static final String EXTRA_ID = "parallax.live.id", EXTRA_KIND = "parallax.live.kind";
    /** How long an ended activity stays (iOS keeps them up to four hours). */
    static final long ENDED_FOR_MS = 4 * 3600 * 1000L;

    /** What {@link #show} did; Rust reads the same numbers (src/android.rs). */
    static final int SHOWN = 0, TURNED_OFF = 1, NEEDS_ANDROID_16 = 2;
    /** `state`: running, ended (stays a while), ended and removed at once. */
    static final int LIVE = 0, ENDED = 1, ENDED_IMMEDIATELY = 2;

    static boolean available(Context c) {
        return c.getSystemService(NotificationManager.class).areNotificationsEnabled();
    }

    /**
     * Shows activity `key`: `json` is its content (ActivityContent::to_json, null to remove it), `track` its progress
     * track or null. With a track it is a promoted Live Update (Android 16), else an ongoing notification drawing the
     * lock-screen surface. `kind` is what Rust started it with; null keeps the kind the notification has already.
     */
    static int show(Context c, String key, String json, String track, int state, String kind) throws JSONException {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (json == null || state == ENDED_IMMEDIATELY) {
            nm.cancel(TAG, key.hashCode());
            return SHOWN;
        }
        if (track != null && Build.VERSION.SDK_INT < 36) return NEEDS_ANDROID_16;
        if (!nm.areNotificationsEnabled()) return TURNED_OFF;
        if (nm.getNotificationChannel(CHANNEL) == null) {
            // Quiet: it changes often and must not ring.
            nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Live", NotificationManager.IMPORTANCE_LOW));
        }
        JSONObject content = new JSONObject(json);
        boolean ended = state == ENDED;
        Notification.Builder b = new Notification.Builder(c, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_popup_reminder)
                .setContentTitle(content.optString("sm"))
                .setOnlyAlertOnce(true)
                .setOngoing(!ended)
                .setShowWhen(false)
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setContentIntent(Surface.open(c, content.optString("l", "")));
        // The tint colours the notification's icon and app name.
        Surface s = new Surface(c).budget(Surface.NOTIFICATION_BUDGET);
        Object tn = content.opt("tn");
        Integer tint = tn instanceof JSONArray ? Surface.hex(((JSONArray) tn).optString(0)) : tn instanceof String ? Surface.hex((String) tn) : null;
        if (tint != null) b.setColor(tint);
        JSONObject ls = content.optJSONObject("ls");
        if (track != null) {
            if (Build.VERSION.SDK_INT >= 36) promoted(b, new JSONObject(track), !ended);
        } else if (ls != null) {
            // The decorated style's content area: the shade's width less its margins (16 dp each side for the card,
            // 16 dp for the content). One bitmap budget for the collapsed and expanded views.
            DisplayMetrics m = c.getResources().getDisplayMetrics();
            float w = Math.min(m.widthPixels, m.heightPixels) / m.density - 64;
            b.setCustomContentView(s.render(ls, w, 64))
                    .setCustomBigContentView(s.render(ls, w, 256))
                    .setStyle(new Notification.DecoratedCustomViewStyle());
        }
        Bundle extras = new Bundle();
        extras.putString(EXTRA_ID, key);
        extras.putString(EXTRA_KIND, kind != null ? kind : kindOf(nm, key));
        b.addExtras(extras);
        if (ended) b.setTimeoutAfter(ENDED_FOR_MS);
        nm.notify(TAG, key.hashCode(), b.build());
        return SHOWN;
    }

    /** The kind the notification of activity `key` carries, or "" when there is none. */
    private static String kindOf(NotificationManager nm, String key) {
        for (StatusBarNotification n : nm.getActiveNotifications()) {
            Bundle extras = n.getNotification().extras;
            if (TAG.equals(n.getTag()) && key.equals(extras.getString(EXTRA_ID))) return extras.getString(EXTRA_KIND, "");
        }
        return "";
    }

    /**
     * The activities still running, as JSON `[{"id","kind"}]`: this plugin's notifications that are not ended (an ended one
     * is no longer ongoing). The ids and kinds come from the notifications' extras, so they survive a relaunch.
     */
    static String running(Context c) throws JSONException {
        JSONArray listed = new JSONArray();
        for (StatusBarNotification n : c.getSystemService(NotificationManager.class).getActiveNotifications()) {
            Bundle extras = n.getNotification().extras;
            String id = extras.getString(EXTRA_ID);
            if (!TAG.equals(n.getTag()) || id == null || (n.getNotification().flags & Notification.FLAG_ONGOING_EVENT) == 0) continue;
            listed.put(new JSONObject().put("id", id).put("kind", extras.getString(EXTRA_KIND, "")));
        }
        return listed.toString();
    }

    /**
     * A Live Update: the platform's ProgressStyle from `track` (`v` progress, `i` indeterminate, `sp` styled by
     * progress, `sg` segments and `pt` points as [length or position, colour or null]), promoted while it runs.
     */
    @android.annotation.TargetApi(36)
    private static void promoted(Notification.Builder b, JSONObject track, boolean running) {
        Notification.ProgressStyle progressStyle = new Notification.ProgressStyle();
        progressStyle.setProgress(track.optInt("v", 0));
        progressStyle.setProgressIndeterminate(track.optBoolean("i", false));
        progressStyle.setStyledByProgress(track.optBoolean("sp", true));
        JSONArray sg = track.optJSONArray("sg");
        if (sg != null) {
            List<Notification.ProgressStyle.Segment> segments = new ArrayList<>();
            for (int i = 0; i < sg.length(); i++) {
                JSONArray segment = sg.optJSONArray(i);
                if (segment == null) continue;
                Notification.ProgressStyle.Segment builtSegment = new Notification.ProgressStyle.Segment(segment.optInt(0));
                Integer colour = Surface.hex(segment.optString(1));
                if (colour != null) builtSegment = builtSegment.setColor(colour);
                segments.add(builtSegment);
            }
            progressStyle.setProgressSegments(segments);
        }
        JSONArray pt = track.optJSONArray("pt");
        if (pt != null) {
            List<Notification.ProgressStyle.Point> points = new ArrayList<>();
            for (int i = 0; i < pt.length(); i++) {
                JSONArray point = pt.optJSONArray(i);
                if (point == null) continue;
                Notification.ProgressStyle.Point builtPoint = new Notification.ProgressStyle.Point(point.optInt(0));
                Integer colour = Surface.hex(point.optString(1));
                if (colour != null) builtPoint = builtPoint.setColor(colour);
                points.add(builtPoint);
            }
            progressStyle.setProgressPoints(points);
        }
        b.setStyle(progressStyle);
        b.setFlag(Notification.FLAG_PROMOTED_ONGOING, running);
    }
}
