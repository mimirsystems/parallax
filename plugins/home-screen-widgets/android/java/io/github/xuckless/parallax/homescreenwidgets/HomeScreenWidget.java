// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismWidget.java @ d8dad48. Copyright
// (c) 2026 Prism contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md.
// Parallax changes: names; `reload` takes one kind; the subclasses are written by cargo parallax from the app's
// [[widgets]]; surfaces are parallax-os-surfaces' renderer and their buttons its SurfacePress. Dropped: the refresh hook
// and its alarm (`Refresh`, `refreshAt`, `PrismRefreshPolicy`: our app writes timelines ahead), the `Action` receiver
// (SurfacePress), the bitmap bounds of drawings (our surfaces have none).
package io.github.xuckless.parallax.homescreenwidgets;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Bundle;
import android.util.SizeF;
import android.widget.RemoteViews;

import io.github.xuckless.parallax.ossurfaces.Surface;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;

/**
 * A home-screen widget kind of the app's parallax.toml ([[widgets]]): cargo parallax writes one subclass per kind
 * (`<app id>.widgets.Widget_<kind>`), declared in the manifest with its size. The app sends drawings whenever a
 * widget changes ({@link #reload}); they are kept here, so the launcher can redraw them while the app is closed. A
 * drawing ahead shows from its instant: an alarm draws the widget again at the next one, or when a timer with an
 * `after` text ends.
 */
public class HomeScreenWidget extends AppWidgetProvider {
    static final String PREFS = "parallax.widgets";

    /** Android's widget sizes for the families (dp, like iOS points). */
    static final Map<String, SizeF> FAMILIES = new HashMap<>();
    static {
        FAMILIES.put("systemSmall", new SizeF(110, 110));
        FAMILIES.put("systemMedium", new SizeF(250, 110));
        FAMILIES.put("systemLarge", new SizeF(250, 250));
        FAMILIES.put("systemExtraLarge", new SizeF(500, 250));
    }

    /** `my-widget` → `<app id>.widgets.Widget_my_widget`, the subclass cargo parallax writes. */
    static String className(Context c, String kind) {
        return c.getPackageName() + ".widgets.Widget_" + kind.replaceAll("[^A-Za-z0-9_]", "_");
    }

    /**
     * From the app's Rust (src/android.rs): widget `kind`'s drawing, `{kind, link, families: {systemSmall: node, …},
     * ahead: [{at, families}]}`. Kept, then every placed widget of the kind is drawn again.
     */
    public static void reload(Context c, String kind, String json) throws org.json.JSONException {
        JSONObject snap = new JSONObject(json);
        String name = className(c, kind);
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(name, json).apply();
        AppWidgetManager mgr = AppWidgetManager.getInstance(c);
        ComponentName provider = new ComponentName(c, name);
        int[] ids = mgr.getAppWidgetIds(provider);
        for (int id : ids) {
            mgr.updateAppWidget(id, views(c, snap, mgr.getAppWidgetOptions(id)));
        }
        schedule(c, provider, snap, ids);
    }

    @Override
    public void onUpdate(Context c, AppWidgetManager mgr, int[] ids) {
        JSONObject snap = saved(c);
        for (int id : ids) mgr.updateAppWidget(id, views(c, snap, mgr.getAppWidgetOptions(id)));
        ComponentName provider = new ComponentName(c, getClass());
        int[] all = mgr.getAppWidgetIds(provider);
        schedule(c, provider, snap, all);
    }

    /** The families shown at `now` (ms): the latest drawing ahead whose instant has come, else the ones written. */
    static JSONObject current(JSONObject snap, long now) {
        JSONObject families = snap.optJSONObject("families");
        JSONArray ahead = snap.optJSONArray("ahead");
        for (int i = 0; ahead != null && i < ahead.length(); i++) {
            JSONObject e = ahead.optJSONObject(i);
            if (e == null) continue;
            if (Math.round(e.optDouble("at", 0) * 1000) > now) break;
            JSONObject f = e.optJSONObject("families");
            if (f != null) families = f;
        }
        return families;
    }

    /** When the drawing changes after `now` (ms): the next drawing ahead, or the end of a timer with an `after` text; 0 for never. */
    static long nextChange(JSONObject snap, long now) {
        long next = Long.MAX_VALUE;
        JSONArray ahead = snap.optJSONArray("ahead");
        for (int i = 0; ahead != null && i < ahead.length(); i++) {
            JSONObject e = ahead.optJSONObject(i);
            long at = e == null ? 0 : Math.round(e.optDouble("at", 0) * 1000);
            if (at > now) { next = at; break; }
        }
        JSONObject families = current(snap, now);
        for (Iterator<String> it = families == null ? null : families.keys(); it != null && it.hasNext(); ) {
            next = Math.min(next, timerEnd(families.optJSONObject(it.next()), now));
        }
        return next == Long.MAX_VALUE ? 0 : next;
    }

    /** The first end after `now` (ms) of a timer with an `after` text in `n`, or Long.MAX_VALUE. */
    private static long timerEnd(JSONObject n, long now) {
        if (n == null) return Long.MAX_VALUE;
        long next = Long.MAX_VALUE;
        if ("m".equals(n.optString("k")) && !n.optString("ph").isEmpty()) {
            long end = Math.round(n.optDouble("v", 0) * 1000);
            if (end > now) next = end;
        }
        JSONArray kids = n.optJSONArray("c");
        for (int i = 0; kids != null && i < kids.length(); i++) next = Math.min(next, timerEnd(kids.optJSONObject(i), now));
        return next;
    }

    /**
     * Draws the widgets of `provider` again when their drawing changes, with an
     * inexact alarm (no permission needed; Doze may delay it a little): an
     * update broadcast to the provider, which picks the drawing of that time.
     */
    static void schedule(Context c, ComponentName provider, JSONObject snap, int[] ids) {
        AlarmManager alarms = c.getSystemService(AlarmManager.class);
        if (alarms == null) return;
        android.content.Intent i = new android.content.Intent(AppWidgetManager.ACTION_APPWIDGET_UPDATE)
                .setComponent(provider)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_IDS, ids);
        PendingIntent pending = PendingIntent.getBroadcast(c, provider.getClassName().hashCode(), i,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        long next = snap == null || ids.length == 0 ? 0 : nextChange(snap, System.currentTimeMillis());
        if (next == 0) alarms.cancel(pending);
        else alarms.set(AlarmManager.RTC, next, pending);
    }

    @Override
    public void onAppWidgetOptionsChanged(Context c, AppWidgetManager mgr, int id, Bundle options) {
        mgr.updateAppWidget(id, views(c, saved(c), options));
    }

    private JSONObject saved(Context c) {
        String json = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(getClass().getName(), null);
        try {
            return json == null ? null : new JSONObject(json);
        } catch (org.json.JSONException e) {
            return null;
        }
    }

    /** One layout per family: Android 12+ picks by size; before, by the widget's width. */
    static RemoteViews views(Context c, JSONObject snap, Bundle options) {
        if (snap == null) return placeholder(c);
        JSONObject families = current(snap, System.currentTimeMillis());
        if (families == null || families.length() == 0) return placeholder(c);
        String link = snap.optString("link", "/");
        // One bitmap budget for every size: the RemoteViews carries them all.
        Surface surface = new Surface(c);
        Map<SizeF, RemoteViews> bySize = new HashMap<>();
        java.util.List<SizeF> sizes = new java.util.ArrayList<>();
        for (Iterator<String> it = families.keys(); it.hasNext(); ) {
            SizeF size = FAMILIES.get(it.next());
            if (size != null) sizes.add(size);
        }
        java.util.List<SizeF> actual = actualSizes(options);
        String smallest = null;
        for (Iterator<String> it = families.keys(); it.hasNext(); ) {
            String family = it.next();
            SizeF size = FAMILIES.get(family);
            JSONObject node = families.optJSONObject(family);
            if (size == null || node == null) continue; // Lock-screen families: none on Android.
            SizeF bounds = bounds(size, sizes, actual);
            bySize.put(size, root(c, surface, node, link, bounds));
            if (smallest == null || size.getWidth() < FAMILIES.get(smallest).getWidth()) smallest = family;
        }
        if (bySize.isEmpty()) return placeholder(c);
        if (Build.VERSION.SDK_INT >= 31) return new RemoteViews(bySize);
        float width = options == null ? 0 : options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0);
        SizeF best = FAMILIES.get(smallest);
        for (SizeF s : bySize.keySet()) {
            if (s.getWidth() <= width && s.getWidth() > best.getWidth()) best = s;
        }
        return bySize.get(best);
    }

    /** The sizes the launcher gives this widget (dp): portrait and landscape cells. */
    private static java.util.List<SizeF> actualSizes(Bundle options) {
        java.util.List<SizeF> out = new java.util.ArrayList<>();
        if (options == null) return out;
        if (Build.VERSION.SDK_INT >= 33) {
            java.util.ArrayList<SizeF> sizes =
                    options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES, SizeF.class);
            if (sizes != null) out.addAll(sizes);
        } else if (Build.VERSION.SDK_INT >= 31) {
            @SuppressWarnings("deprecation")
            java.util.ArrayList<SizeF> sizes = options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES);
            if (sizes != null) out.addAll(sizes);
        }
        if (out.isEmpty()) {
            int w = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0);
            int h = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 0);
            if (w > 0 && h > 0) out.add(new SizeF(w, h));
        }
        return out;
    }

    /**
     * What a family's layout will be drawn in: the largest real size that
     * picks it (the system takes the largest layout that fits), else its
     * nominal size. Drawings (charts) are rendered for it.
     */
    private static SizeF bounds(SizeF family, java.util.List<SizeF> families, java.util.List<SizeF> actual) {
        SizeF best = null;
        for (SizeF a : actual) {
            SizeF pick = null;
            for (SizeF f : families) {
                if (f.getWidth() <= a.getWidth() && f.getHeight() <= a.getHeight()
                        && (pick == null || f.getWidth() * f.getHeight() > pick.getWidth() * pick.getHeight())) {
                    pick = f;
                }
            }
            if (family.equals(pick) && (best == null || a.getWidth() > best.getWidth())) best = a;
        }
        return best != null ? best : family;
    }

    /** The widget's card: the app's background unless the snapshot has one; taps open `link`. */
    private static RemoteViews root(Context c, Surface surface, JSONObject node, String link, SizeF bounds) {
        try {
            if (!node.has("bg")) node.put("bg", new JSONArray().put("#FFFFFFFF").put("#1C1C1EFF"));
            if (!node.has("pd")) node.put("pd", new JSONArray().put(12).put(12).put(12).put(12));
            if (!node.has("r")) node.put("r", 20);
        } catch (org.json.JSONException ignored) {
        }
        RemoteViews v = surface.render(node, bounds.getWidth(), bounds.getHeight());
        v.setOnClickPendingIntent(surface.node, Surface.open(c, link));
        return v;
    }

    /** Before the app first ran: its name; a tap opens it. */
    private static RemoteViews placeholder(Context c) {
        JSONObject n = new JSONObject();
        try {
            n.put("k", "t");
            n.put("s", c.getApplicationInfo().loadLabel(c.getPackageManager()).toString());
            n.put("ta", "c");
        } catch (org.json.JSONException ignored) {
        }
        Surface surface = new Surface(c);
        return root(c, surface, n, "/", FAMILIES.get("systemSmall"));
    }
}
