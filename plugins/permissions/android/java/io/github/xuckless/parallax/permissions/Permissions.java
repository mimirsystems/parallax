// Ported from Baseflow/flutter-permission-handler permission_handler_android/android/src/main/java/com/baseflow/permissionhandler
// @ a19f4bf: AppSettingsManager.java (`openAppSettings`) and PermissionUtils.java (`toPermissionStatus`, with its
// SharedPreferences memory of an earlier refusal). Copyright (c) 2020 Baseflow. MIT, see third_party/permission-handler/LICENSE.
// Dropped: the Flutter channel, every permission group and its manifest checks, services, the request-code map and the
// plugin binding. Changed: one headless Fragment per request answers a word, as the service crates' helper (`ask`).

package io.github.xuckless.parallax.permissions;

import android.app.Activity;
import android.app.Fragment;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;

/** What every service crate's permission asks go through. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class Permissions {
    private Permissions() {}

    /** What to do with the word a request ended in: {@code allowed}, {@code refused} or {@code blocked}. */
    public interface Answer {
        void answer(String word);
    }

    private static final String PREFERENCES = "parallax_permissions";
    private static final int REQUEST_CODE = 0x5041;

    /** {@code open_settings}: the app's page in Settings. */
    public static void call(Context context, long reply, String name, String argument) {
        if (!name.equals("open_settings")) {
            nativeAnswer(reply, "failed", "unknown call");
            return;
        }
        try {
            Intent intent = new Intent();
            intent.setAction(Settings.ACTION_APPLICATION_DETAILS_SETTINGS);
            intent.addCategory(Intent.CATEGORY_DEFAULT);
            intent.setData(Uri.parse("package:" + context.getPackageName()));
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_HISTORY
                    | Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS);
            context.startActivity(intent);
            nativeAnswer(reply, null, "done");
        } catch (Exception e) {
            nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
        }
    }

    /** Without asking: {@code allowed}, {@code blocked} (refused before, and Android would not show the dialog), {@code refused} or {@code not_asked}. */
    public static String check(Activity activity, String permission) {
        if (activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return "allowed";
        if (!deniedBefore(activity, permission)) return "not_asked";
        return activity.shouldShowRequestPermissionRationale(permission) ? "refused" : "blocked";
    }

    /** Asks for {@code permission} and answers its word; no dialog when it is held or blocked. */
    public static void ask(Activity activity, String permission, Answer answer) {
        ask(activity, new String[] {permission}, answer);
    }

    /**
     * Asks for the permissions in one dialog (Android wants location's fine and coarse together) and answers the word of the
     * first: {@code allowed} when any is held in the end.
     */
    public static void ask(Activity activity, String[] permissions, Answer answer) {
        String permission = permissions[0];
        String now = check(activity, permission);
        if (now.equals("allowed") || now.equals("blocked")) {
            answer.answer(now);
            return;
        }
        AskFragment fragment = new AskFragment();
        fragment.permission = permission;
        fragment.permissions = permissions;
        fragment.rationaleBefore = activity.shouldShowRequestPermissionRationale(permission);
        fragment.answer = answer;
        activity.getFragmentManager().beginTransaction().add(fragment, null).commitAllowingStateLoss();
    }

    /** PermissionUtils.toPermissionStatus: scenarios 1 to 5 of its table, in words. */
    static String toWord(Activity activity, String permission, boolean granted, boolean rationaleBefore) {
        if (granted) {
            preferences(activity).edit().remove(permission).apply();
            return "allowed";
        }
        if (activity.shouldShowRequestPermissionRationale(permission)) {
            preferences(activity).edit().putBoolean(permission, true).apply();
            return "refused";
        }
        if (rationaleBefore) {
            preferences(activity).edit().putBoolean(permission, true).apply();
            return "blocked";
        }
        if (deniedBefore(activity, permission)) return "blocked";
        // Denied on the first ask with no rationale ever shown: still a denial on record, or
        // the next check() would call it not_asked and ask forever instead of reporting blocked.
        preferences(activity).edit().putBoolean(permission, true).apply();
        return "refused";
    }

    private static SharedPreferences preferences(Context context) {
        return context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE);
    }

    private static boolean deniedBefore(Context context, String permission) {
        return preferences(context).getBoolean(permission, false);
    }

    /** A headless Fragment: ParallaxActivity tells plugins of activity results, not of permission results. */
    @SuppressWarnings("deprecation")
    public static final class AskFragment extends Fragment {
        String permission;
        String[] permissions;
        boolean rationaleBefore;
        /** Null in one Android made again with its Activity: whoever asked is gone. */
        Answer answer;

        @Override
        public void onCreate(Bundle state) {
            super.onCreate(state);
            if (answer == null) remove();
            else requestPermissions(permissions, REQUEST_CODE);
        }

        @Override
        public void onRequestPermissionsResult(int code, String[] asked, int[] results) {
            Answer done = answer;
            if (done == null) return;
            answer = null;
            remove();
            boolean granted = false;
            for (int result : results) granted |= result == PackageManager.PERMISSION_GRANTED;
            done.answer(toWord(getActivity(), permission, granted, rationaleBefore));
        }

        /** The Activity goes before the person has answered: the call that asked may outlive it. */
        @Override
        public void onDestroy() {
            super.onDestroy();
            Answer done = answer;
            if (done == null) return;
            answer = null;
            done.answer("refused");
        }

        private void remove() {
            getFragmentManager().beginTransaction().remove(this).commitAllowingStateLoss();
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);
}
