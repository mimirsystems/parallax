// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismPush.java @ d8dad48 (the UnifiedPush parts: `distributors`,
// `distributor`, `token`, `register`, `unregister`, `send`, `meta`, `Receiver`). MIT, see third_party/prism/LICENSE. Dropped: the
// FCM bridge (Push.kt's), `PrismHost`, the service probe and its sandbox flag. Changed: events are told to Push.kt as JSON with the
// subscription's shape; the endpoint is the token.

package io.github.xuckless.parallax.push;

import android.app.BroadcastOptions;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Build;
import android.util.Base64;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.List;
import java.util.UUID;

/**
 * UnifiedPush (an open standard, spec AND_3), for phones without Google's services: a distributor app (ntfy, NextPush, Sunup...)
 * receives Web Push messages for the app. Plain framework code: broadcasts in, broadcasts out. Events go to Rust through Push.kt,
 * with the app open or not.
 */
public final class UnifiedPush {
    static final String REGISTER = "org.unifiedpush.android.distributor.REGISTER";
    static final String UNREGISTER = "org.unifiedpush.android.distributor.UNREGISTER";
    static final String MESSAGE_ACK = "org.unifiedpush.android.distributor.MESSAGE_ACK";
    static final String PREFS = "parallax_unifiedpush";

    private UnifiedPush() {}

    static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    /** UnifiedPush distributors installed on the device (not this app). */
    static List<ResolveInfo> distributors(Context c) {
        List<ResolveInfo> found = c.getPackageManager().queryBroadcastReceivers(
                new Intent(REGISTER), PackageManager.GET_RESOLVED_FILTER);
        found.removeIf(r -> r.activityInfo == null || c.getPackageName().equals(r.activityInfo.packageName));
        return found;
    }

    /** Whether a distributor app is installed. */
    static boolean available(Context c) {
        return !distributors(c).isEmpty();
    }

    /** The distributor to use: the one chosen before if still installed, else the first. */
    static String distributor(Context c) {
        List<ResolveInfo> all = distributors(c);
        String saved = prefs(c).getString("distributor", null);
        for (ResolveInfo r : all) {
            if (r.activityInfo.packageName.equals(saved)) return saved;
        }
        return all.isEmpty() ? null : all.get(0).activityInfo.packageName;
    }

    /** Our registration token with the distributor (random, kept). */
    static String token(Context c) {
        SharedPreferences p = prefs(c);
        String t = p.getString("token", null);
        if (t == null) {
            t = UUID.randomUUID().toString();
            p.edit().putString("token", t).apply();
        }
        return t;
    }

    /** Registers with the distributor; the endpoint comes back to {@link Receiver}. */
    static void register(Context c) {
        String d = distributor(c);
        if (d == null) {
            error(c, "unavailable");
            return;
        }
        prefs(c).edit().putString("distributor", d).apply();
        Intent i = new Intent(REGISTER).setPackage(d)
                .putExtra("token", token(c))
                .putExtra("message", c.getApplicationInfo().loadLabel(c.getPackageManager()).toString());
        String vapid = meta(c, "parallax.push.vapid");
        if (vapid != null) i.putExtra("vapid", vapid);
        send(c, i);
    }

    static void unregister(Context c) {
        String d = prefs(c).getString("distributor", null);
        String t = prefs(c).getString("token", null);
        if (d != null && t != null) send(c, new Intent(UNREGISTER).setPackage(d).putExtra("token", t));
        // The token is dropped even without an answer (AND_3).
        prefs(c).edit().remove("token").remove("endpoint").apply();
    }

    /**
     * Sends to the distributor with our identity: Android 14+ shares it with
     * the broadcast; before, a PendingIntent tells our package (AND_3).
     */
    static void send(Context c, Intent i) {
        if (Build.VERSION.SDK_INT >= 34) {
            BroadcastOptions o = BroadcastOptions.makeBasic();
            o.setShareIdentityEnabled(true);
            c.sendBroadcast(i, null, o.toBundle());
        } else {
            Intent dummy = new Intent("org.unifiedpush.android.distributor.dummy").setPackage("org.unifiedpush.dummy_app");
            i.putExtra("pi", PendingIntent.getBroadcast(c, 0, dummy, PendingIntent.FLAG_IMMUTABLE));
            c.sendBroadcast(i);
        }
    }

    static String meta(Context c, String key) {
        try {
            android.os.Bundle m = c.getPackageManager()
                    .getApplicationInfo(c.getPackageName(), PackageManager.GET_META_DATA).metaData;
            return m == null ? null : m.getString(key);
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    /** Hands an event to Rust. */
    static void deliver(Context c, JSONObject event) {
        String type = event.optString("t");
        JSONObject json = new JSONObject();
        try {
            if (type.equals("push_endpoint")) {
                json.put("service", "unifiedpush").put("token", event.getString("endpoint"));
                // The first endpoint answers `register`; a later one is an event.
                if (!Push.endpoint(c, event.getString("endpoint"))) Push.tell(c, "token", json);
            } else if (type.equals("push_message")) {
                json.put("silent", true).put("data", new JSONObject().put("body", event.getString("body")));
                Push.tell(c, "message", json);
            } else {
                json.put("words", event.optString("err"));
                // A waiting `register` takes the failure as its answer; otherwise it is an event.
                if (!Push.failed(event.optString("err"))) Push.tell(c, "failed", json);
            }
        } catch (JSONException ignored) {
        }
    }

    static void error(Context c, String why) {
        JSONObject e = new JSONObject();
        try {
            e.put("t", "push_err").put("err", why);
        } catch (JSONException ignored) {
        }
        deliver(c, e);
    }

    /** UnifiedPush connector: the distributor's broadcasts. */
    public static final class Receiver extends BroadcastReceiver {
        @Override
        public void onReceive(Context c, Intent intent) {
            String action = intent.getAction();
            String token = intent.getStringExtra("token");
            // Requests for another token (an old registration) are ignored.
            if (action == null || token == null || !token.equals(prefs(c).getString("token", null))) return;
            JSONObject e = new JSONObject();
            try {
                switch (action) {
                    case "org.unifiedpush.android.connector.NEW_ENDPOINT": {
                        String endpoint = intent.getStringExtra("endpoint");
                        if (endpoint == null) return;
                        prefs(c).edit().putString("endpoint", endpoint).apply();
                        e.put("t", "push_endpoint").put("endpoint", endpoint);
                        break;
                    }
                    case "org.unifiedpush.android.connector.MESSAGE": {
                        byte[] body = intent.getByteArrayExtra("bytesMessage");
                        if (body == null) return;
                        e.put("t", "push_message").put("body", Base64.encodeToString(body, Base64.NO_WRAP));
                        break;
                    }
                    case "org.unifiedpush.android.connector.REGISTRATION_FAILED":
                        e.put("t", "push_err").put("err", "registration failed: " + intent.getStringExtra("reason"));
                        break;
                    case "org.unifiedpush.android.connector.UNREGISTERED":
                        prefs(c).edit().remove("endpoint").apply();
                        e.put("t", "push_err").put("err", "unregistered by the distributor");
                        break;
                    case "org.unifiedpush.android.connector.TEMP_UNAVAILABLE":
                        e.put("t", "push_err").put("err", "distributor temporarily unavailable");
                        break;
                    default:
                        return;
                }
            } catch (JSONException ex) {
                return;
            }
            // Acknowledge, so the distributor does not resend.
            String id = intent.getStringExtra("id");
            String d = prefs(c).getString("distributor", null);
            if (id != null && d != null) {
                send(c, new Intent(MESSAGE_ACK).setPackage(d).putExtra("token", token).putExtra("id", id));
            }
            // Keep the process alive while the app handles it.
            PendingResult pending = goAsync();
            deliver(c, e);
            new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(pending::finish, 8000);
        }
    }
}
