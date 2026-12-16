package io.github.xuckless.parallax.websignin;

import android.app.Activity;
import android.net.Uri;

import androidx.browser.customtabs.CustomTabsIntent;

/*
 * Follows expo/expo packages/expo-web-browser/android/.../CustomTabsActivitiesHelper.kt @ e9e324c (Kotlin to Java):
 * a Custom Tab opened from the Activity. MIT, see third_party/expo/LICENSE. Copyright (c) 2015-present 650 Industries,
 * Inc. (aka Expo). Dropped: the service connection and warm-up (CustomTabsConnectionHelper), the proxy activity,
 * toolbar colours and headers. The redirect comes back as a link the app declares in its manifest
 * (parallax_web_sign_in::finish_with_link).
 */

/** Opens the provider's page in a Custom Tab (the default browser's own, with the person's cookies). */
public final class SignInBrowser {
    private SignInBrowser() {}

    public static void open(Activity activity, String url) {
        CustomTabsIntent tab = new CustomTabsIntent.Builder().setShowTitle(true).build();
        // A new task, so that the redirect's link brings the app back over the tab and not under it.
        tab.intent.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
        tab.launchUrl(activity, Uri.parse(url));
    }
}
