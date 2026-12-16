// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismSurface.java @ d8dad48.
// Copyright (c) 2026 Prism contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger:
// third_party/prism/PORTED.md. Parallax changes: names; the layouts are the plugin's resources
// (android/res/layout/parallax_surface_<kind>_<size>.xml, written once from Prism's android-run.sh loop); dropped:
// gradients and drawn shapes (charts) as bitmaps, text transforms (our surfaces have none of them), PrismHost's
// dark mode (the Context's night mode); an SF Symbol has no Android glyph and shows its `gl` text, else a dot; added:
// images from the app's assets (`im`).
package io.github.xuckless.parallax.ossurfaces;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.SystemClock;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.TextPaint;
import android.text.style.StyleSpan;
import android.text.style.TypefaceSpan;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.view.Gravity;
import android.widget.RemoteViews;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Draws a surface (the compact JSON of parallax-os-surfaces' src/surface.rs, Prism's `SNode` keys) as
 * RemoteViews, for ongoing notifications and home-screen widgets. Mirrors ParallaxRenderer.swift (iOS).
 *
 * RemoteViews only inflate layout resources: `parallax_surface_<kind>_<size>.xml` for each kind (col, row, text,
 * chrono, progress, image, space) and size (wrap, fill, growh, growv, both), each rooted at `@id/parallax_surface_node`.
 * Images count against a memory budget (see {@link #widgetBudget} and {@link #NOTIFICATION_BUDGET}).
 */
public final class Surface {
    private final Context c;
    private final String pkg;
    private final float density;
    private final boolean dark;
    /** Android 12+: colors resolve against the host's night mode (day/night pairs). */
    private final boolean dayNight = Build.VERSION.SDK_INT >= 31;
    /** Bytes of bitmaps this surface may still create. */
    private long budget;
    /** `@id/parallax_surface_node`: the root of every generated layout. */
    public final int node;

    /**
     * Ongoing notifications: NotificationManagerService warns about custom
     * views over 2 000 000 bytes and strips them over 5 000 000
     * (`config_notificationWarnRemoteViewSizeBytes`,
     * `config_notificationStripRemoteViewSizeBytes`); stay under the warning,
     * for the collapsed and expanded views together.
     */
    public static final long NOTIFICATION_BUDGET = 2_000_000L;

    public Surface(Context c) {
        this.c = c;
        this.pkg = c.getPackageName();
        this.density = c.getResources().getDisplayMetrics().density;
        this.dark = (c.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
        this.node = c.getResources().getIdentifier("parallax_surface_node", "id", pkg);
        this.budget = widgetBudget(c);
    }

    /**
     * AppWidgetManager.updateAppWidget: "The combined memory used by the
     * Bitmaps and Icons in the RemoteViews object must not exceed memory that
     * is required to fill the screen 1.5 times, ie. (screen width x screen
     * height x 4 x 1.5) bytes" (an error from Android 17).
     */
    public static long widgetBudget(Context c) {
        DisplayMetrics m = c.getResources().getDisplayMetrics();
        return (long) m.widthPixels * m.heightPixels * 4 * 3 / 2;
    }

    public Surface budget(long bytes) {
        budget = bytes;
        return this;
    }

    /** The root fills what the host gives it (a widget cell, a notification), `w` × `h` dp. */
    public RemoteViews render(JSONObject n, float w, float h) {
        return build(n, "both", w, h);
    }

    private RemoteViews inflate(String kind, String size) {
        int id = c.getResources().getIdentifier("parallax_surface_" + kind + "_" + size, "layout", pkg);
        return new RemoteViews(pkg, id);
    }

    private int px(double dp) {
        return Math.round((float) dp * density);
    }

    /** `"#RRGGBB[AA]"`. */
    public static Integer hex(String s) {
        s = s.replace("#", "");
        if (s.length() == 6) s += "FF";
        if (s.length() != 8) return null;
        try {
            long rgba = Long.parseLong(s, 16);
            return Color.argb((int) (rgba & 0xFF), (int) (rgba >> 24 & 0xFF), (int) (rgba >> 16 & 0xFF), (int) (rgba >> 8 & 0xFF));
        } catch (NumberFormatException e) {
            return null;
        }
    }

    /** `"#RRGGBBAA"` or `["#light", "#dark"]` as {light, dark}. */
    private static int[] colors(Object v) {
        if (v instanceof JSONArray) {
            JSONArray pair = (JSONArray) v;
            if (pair.length() < 2) return null;
            Integer l = hex(pair.optString(0)), d = hex(pair.optString(1));
            return l == null || d == null ? null : new int[]{l, d};
        }
        if (!(v instanceof String)) return null;
        Integer c = hex((String) v);
        return c == null ? null : new int[]{c, c};
    }

    /** The color for the current mode (before Android 12, or where a single color is needed). */
    private Integer color(Object v) {
        int[] c = colors(v);
        return c == null ? null : c[dark ? 1 : 0];
    }

    /** Sets an int color with `method`: day/night on Android 12+, else the current mode. */
    private void setColor(RemoteViews v, String method, int[] c) {
        if (dayNight) v.setColorInt(node, method, c[0], c[1]);
        else v.setInt(node, method, c[dark ? 1 : 0]);
    }

    private RemoteViews build(JSONObject n, String size, float w, float h) {
        RemoteViews v = content(n, size, w, h);
        inside(v, n);
        decorate(v, n, size);
        return v;
    }

    private RemoteViews content(JSONObject n, String size, float w, float h) {
        String k = n.optString("k", "v");
        RemoteViews v;
        switch (k) {
            case "t":
            case "i":
                v = inflate("text", size);
                text(v, n, k.equals("i") ? n.optString("gl", "\u2022") : n.optString("s"));
                break;
            case "m": {
                long remaining = Math.max(0, Math.round(n.optDouble("v", 0) * 1000) - System.currentTimeMillis());
                // Ended: its `after` text, when it has one (#281).
                String after = n.optString("ph");
                if (remaining <= 500 && !after.isEmpty()) {
                    v = inflate("text", size);
                    text(v, n, after);
                    break;
                }
                v = inflate("chrono", size);
                v.setChronometer(node, SystemClock.elapsedRealtime() + remaining, null, remaining > 0);
                v.setChronometerCountDown(node, true);
                text(v, n, null);
                break;
            }
            case "p": {
                v = inflate("progress", size);
                double value = Math.min(1, Math.max(0, n.optDouble("v", 0)));
                v.setProgressBar(node, 1000, (int) Math.round(value * 1000), false);
                int[] fg = colors(n.opt("fg"));
                if (fg != null && dayNight) {
                    v.setColorStateList(node, "setProgressTintList",
                            ColorStateList.valueOf(fg[0]), ColorStateList.valueOf(fg[1]));
                }
                break;
            }
            case "im":
                v = inflate("image", size);
                image(v, n, w, h);
                break;
            default:
                v = container(n, size, w, h);
        }
        return v;
    }

    private void text(RemoteViews v, JSONObject n, String s) {
        if (s != null) {
            SpannableString span = new SpannableString(s);
            int all = Spanned.SPAN_EXCLUSIVE_EXCLUSIVE, len = s.length();
            // Parcelable spans only (the launcher draws them): weight as bold
            // or medium, families by name, decorations.
            int w = weight(n);
            boolean italic = n.optInt("it", 0) == 1;
            int style = (w >= 600 ? Typeface.BOLD : 0) | (italic ? Typeface.ITALIC : 0);
            if (style != 0) span.setSpan(new StyleSpan(style), 0, len, all);
            String ff = n.optString("ff");
            String family = ff.equals("mono") ? "monospace" : ff.equals("serif") ? "serif"
                    : w == 500 && ff.isEmpty() ? "sans-serif-medium" : !ff.isEmpty() && !ff.equals("rounded") && !ff.equals("system") ? ff : null;
            if (family != null) span.setSpan(new TypefaceSpan(family), 0, len, all);
            if (n.optInt("ul", 0) == 1) span.setSpan(new android.text.style.UnderlineSpan(), 0, len, all);
            if (n.optInt("st", 0) == 1) span.setSpan(new android.text.style.StrikethroughSpan(), 0, len, all);
            v.setTextViewText(node, span);
        }
        int maxLines = n.optInt("ml", 0);
        if (maxLines > 0) v.setInt(node, "setMaxLines", maxLines);
        else if (n.optInt("nw", 0) == 1) v.setInt(node, "setMaxLines", 1);
        v.setTextViewTextSize(node, TypedValue.COMPLEX_UNIT_DIP, (float) n.optDouble("fs", 16));
        int[] fg = colors(n.opt("fg"));
        setColor(v, "setTextColor", fg != null ? fg : new int[]{0xFF1C1C1E, 0xFFF2F2F7});
        String ta = n.optString("ta");
        v.setInt(node, "setGravity", ta.equals("c") ? Gravity.CENTER_HORIZONTAL : ta.equals("r") ? Gravity.END : Gravity.START);
    }

    /** `fw`: 1–3 medium/semibold/bold, larger values a CSS weight (100–900). */
    private static int weight(JSONObject n) {
        int fw = n.optInt("fw", 0);
        switch (fw) {
            case 0: return 400;
            case 1: return 500;
            case 2: return 600;
            case 3: return 700;
            default: return fw;
        }
    }

    /** A flexbox container as a LinearLayout; gaps and `justify-content` as spacers. */
    private RemoteViews container(JSONObject n, String size, float w, float h) {
        boolean row = n.optInt("d", 0) == 1;
        RemoteViews v = inflate(row ? "row" : "col", size);
        // Hosts reapply updates onto the views they have: start empty.
        v.removeAllViews(node);
        String ai = n.optString("ai"), jc = n.optString("jc");
        int gravity = row
                ? (ai.equals("s") ? Gravity.TOP : ai.equals("e") ? Gravity.BOTTOM : Gravity.CENTER_VERTICAL)
                : (ai.equals("c") ? Gravity.CENTER_HORIZONTAL : ai.equals("e") ? Gravity.END : Gravity.START);
        v.setInt(node, "setGravity", gravity);
        JSONArray kids = n.optJSONArray("c");
        int count = kids == null ? 0 : kids.length();
        double gap = n.optDouble("g", 0);
        String grow = row ? "growh" : "growv";
        // The space inside: what children are laid out in (dp).
        JSONArray pd = n.optJSONArray("pd");
        float innerW = fixed(n, "w", w) - (pd == null ? 0 : (float) (pd.optDouble(1) + pd.optDouble(3)));
        float innerH = fixed(n, "h", h) - (pd == null ? 0 : (float) (pd.optDouble(0) + pd.optDouble(2)));
        // Rows: flexible children share what fixed ones and gaps leave.
        float rest = innerW - (float) gap * Math.max(0, count - 1), weights = 0;
        if (row) {
            for (int i = 0; i < count; i++) {
                JSONObject child = kids.optJSONObject(i);
                if (child == null) continue;
                float weight = flex(child);
                if (weight > 0) weights += weight;
                else rest -= measure(child);
            }
        }
        boolean around = jc.equals("a") || jc.equals("v");
        if (jc.equals("e") || jc.equals("c") || around) v.addView(node, inflate("space", grow));
        for (int i = 0; i < count; i++) {
            JSONObject child = kids.optJSONObject(i);
            if (child == null) continue;
            if (i > 0) {
                if (jc.equals("b") || around) v.addView(node, inflate("space", grow));
                if (gap > 0) v.addView(node, spacer(row, gap));
            }
            String childSize;
            if (child.optDouble("f", 0) > 0) childSize = grow;
            else if (!row && ai.isEmpty()) childSize = "fill"; // align-items: stretch
            else if ("f".equals(child.optString("w"))) childSize = row ? "growh" : "fill";
            else childSize = "wrap";
            float childW = row
                    ? (flex(child) > 0 ? Math.max(0, rest) * flex(child) / weights : measure(child))
                    : innerW - marginX(child);
            v.addView(node, build(child, childSize, childW, innerH));
        }
        if (jc.equals("c") || around) v.addView(node, inflate("space", grow));
        return v;
    }

    /** A fixed size (`w`/`h` in dp), else what the parent offers. */
    private static float fixed(JSONObject n, String key, float offered) {
        Object v = n.opt(key);
        return v instanceof Number ? ((Number) v).floatValue() : offered;
    }

    /** Flex weight in a row: `f`, or 1 for a fill width (laid out as `growh`). */
    private static float flex(JSONObject n) {
        double f = n.optDouble("f", 0);
        if (f > 0) return (float) f;
        return "f".equals(n.optString("w")) ? 1 : 0;
    }

    private static float marginX(JSONObject n) {
        JSONArray m = n.optJSONArray("m");
        return m == null ? 0 : (float) (m.optDouble(1) + m.optDouble(3));
    }

    /** The width of a node in dp: its natural width, at least its `min_w`. */
    private float measure(JSONObject n) {
        float w = natural(n);
        Object mw = n.opt("mw");
        if (mw instanceof Number && !(n.opt("w") instanceof Number)) {
            w = Math.max(w, ((Number) mw).floatValue() + marginX(n));
        }
        return w;
    }

    /** The natural width of a node, in dp (an estimate: what wrap_content would give). */
    private float natural(JSONObject n) {
        Object w = n.opt("w");
        if (w instanceof Number) return ((Number) w).floatValue() + marginX(n);
        JSONArray pd = n.optJSONArray("pd");
        float pad = (pd == null ? 0 : (float) (pd.optDouble(1) + pd.optDouble(3))) + marginX(n);
        String k = n.optString("k", "v");
        float fs = (float) n.optDouble("fs", 16);
        switch (k) {
            case "t":
            case "i":
            case "m": {
                TextPaint p = new TextPaint(Paint.ANTI_ALIAS_FLAG);
                p.setTextSize(fs * density);
                String ff = n.optString("ff");
                p.setTypeface(Typeface.create(ff.equals("mono") ? Typeface.MONOSPACE : ff.equals("serif") ? Typeface.SERIF : Typeface.DEFAULT,
                        weight(n), n.optInt("it", 0) == 1));
                p.setLetterSpacing(fs > 0 ? (float) n.optDouble("ls", 0) / fs : 0);
                String s = k.equals("t") ? n.optString("s")
                        : k.equals("i") ? n.optString("gl", "\u2022") : "00:00";
                // A timer is as wide as its digits or its `after` text (#281).
                float width = p.measureText(s);
                if (k.equals("m")) width = Math.max(width, p.measureText(n.optString("ph")));
                return width / density + pad;
            }
            case "p":
                return pad;
            case "im":
                return fixed(n, "w", 0) + pad;
            default: {
                JSONArray kids = n.optJSONArray("c");
                boolean row = n.optInt("d", 0) == 1;
                float total = 0;
                int count = kids == null ? 0 : kids.length();
                for (int i = 0; i < count; i++) {
                    JSONObject child = kids.optJSONObject(i);
                    if (child == null) continue;
                    float cw = measure(child);
                    total = row ? total + cw : Math.max(total, cw);
                }
                if (row && count > 1) total += (float) n.optDouble("g", 0) * (count - 1);
                return total + pad;
            }
        }
    }

    // --- Layout parameters ------------------------------------------------------------------

    private RemoteViews spacer(boolean row, double gap) {
        RemoteViews s = inflate("space", "wrap");
        int p = px(gap);
        s.setViewPadding(node, row ? p : 0, row ? 0 : p, 0, 0);
        return s;
    }

    /** What stays on the node itself: its padding and a text's minimum sizes. */
    private void inside(RemoteViews v, JSONObject n) {
        JSONArray pd = n.optJSONArray("pd");
        if (pd != null && pd.length() == 4) {
            // [top, right, bottom, left]
            v.setViewPadding(node, px(pd.optDouble(3)), px(pd.optDouble(0)), px(pd.optDouble(1)), px(pd.optDouble(2)));
        }
        // Minimum sizes (`min_w`, `min_h`, #321): a text's own.
        if (text(n)) {
            Object mw = n.has("w") ? null : n.opt("mw"), mh = n.has("h") ? null : n.opt("mh");
            if (mw instanceof Number) v.setInt(node, "setMinWidth", px(((Number) mw).doubleValue()));
            if (mh instanceof Number) v.setInt(node, "setMinHeight", px(((Number) mh).doubleValue()));
        }
    }

    private static boolean text(JSONObject n) {
        String k = n.optString("k", "v");
        return k.equals("t") || k.equals("i") || k.equals("m");
    }

    /**
     * The node's box on `v`: its size, margins, background, rounding,
     * opacity, label and taps.
     */
    private void decorate(RemoteViews v, JSONObject n, String size) {
        // Minimum sizes (#321): a box wrapping its content as wide as
        // `min_w` when narrower.
        boolean text = text(n);
        Object mw = n.has("w") ? null : n.opt("mw");
        if (Build.VERSION.SDK_INT >= 31) {
            if (n.has("w") && !"f".equals(n.optString("w"))) v.setViewLayoutWidth(node, (float) n.optDouble("w"), TypedValue.COMPLEX_UNIT_DIP);
            else if (!text && mw instanceof Number && "wrap".equals(size)
                    && natural(n) - marginX(n) < ((Number) mw).floatValue()) {
                v.setViewLayoutWidth(node, ((Number) mw).floatValue(), TypedValue.COMPLEX_UNIT_DIP);
            }
            if (n.has("h") && !"f".equals(n.optString("h"))) v.setViewLayoutHeight(node, (float) n.optDouble("h"), TypedValue.COMPLEX_UNIT_DIP);
            // Margins; a negative one pulls the node over its previous sibling
            // (a chart's label over its ring).
            JSONArray m = n.optJSONArray("m");
            if (m != null && m.length() == 4) {
                int[] sides = {RemoteViews.MARGIN_TOP, RemoteViews.MARGIN_RIGHT, RemoteViews.MARGIN_BOTTOM, RemoteViews.MARGIN_LEFT};
                for (int i = 0; i < 4; i++) {
                    if (m.optDouble(i) != 0) v.setViewLayoutMargin(node, sides[i], (float) m.optDouble(i), TypedValue.COMPLEX_UNIT_DIP);
                }
            }
        }
        int[] bg = colors(n.opt("bg"));
        if (bg != null) setColor(v, "setBackgroundColor", bg);
        if (bg != null) {
            double r = n.optDouble("r", 0);
            // RemoteViews outlines round every corner alike: some corners
            // only ("rc") stay square here.
            if (r > 0 && n.optInt("rc", 15) == 15 && Build.VERSION.SDK_INT >= 31) {
                v.setViewOutlinePreferredRadius(node, (float) r, TypedValue.COMPLEX_UNIT_DIP);
                v.setBoolean(node, "setClipToOutline", true);
            }
        }
        if (n.has("o")) v.setFloat(node, "setAlpha", (float) n.optDouble("o", 1));
        if (n.has("al")) v.setContentDescription(node, n.optString("al"));
        String link = n.optString("l", "");
        JSONObject action = n.optJSONObject("wa");
        if (action != null) {
            // A button: runs the app's action without opening it.
            v.setOnClickPendingIntent(node, SurfacePress.intent(c, action));
        } else if (!link.isEmpty()) {
            v.setOnClickPendingIntent(node, open(c, link));
        }
    }

    /** Opens the app on `link` (a whole URL), through its launcher Activity, which hands it to on_app_opened. */
    public static PendingIntent open(Context c, String link) {
        Intent launch = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        Intent i = (launch == null ? new Intent() : launch)
                .setAction(Intent.ACTION_VIEW)
                .setData(link.isEmpty() ? null : Uri.parse(link))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(c, link.hashCode(), i, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    /**
     * An image (`im`): `s` a path in the app's assets (app.assets), decoded at about the node's size (`w`, `h` dp, else
     * what the layout offers), within the budget.
     */
    private void image(RemoteViews v, JSONObject n, float w, float h) {
        int wp = px(fixed(n, "w", w)), hp = px(fixed(n, "h", h > 0 ? Math.min(h, 120) : 40));
        if (wp <= 0 || hp <= 0) return;
        try (java.io.InputStream in = c.getAssets().open(n.optString("s"))) {
            Bitmap full = BitmapFactory.decodeStream(in);
            if (full == null) return;
            float scale = Math.min(1, Math.min((float) wp / full.getWidth(), (float) hp / full.getHeight()));
            int bw = Math.max(1, Math.round(full.getWidth() * scale)), bh = Math.max(1, Math.round(full.getHeight() * scale));
            if ((long) bw * bh * 4 > budget) {
                android.util.Log.w("parallax", "surface: no memory left for image " + n.optString("s"));
                return;
            }
            budget -= (long) bw * bh * 4;
            v.setImageViewBitmap(node, Bitmap.createScaledBitmap(full, bw, bh, true));
        } catch (java.io.IOException e) {
            android.util.Log.w("parallax", "surface: no image " + n.optString("s") + ": " + e);
        }
    }
}
