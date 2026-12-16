package io.github.xuckless.parallax.deviceinfo;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkInfo;
import android.os.Build;
import android.os.LocaleList;

/*
 * isInternetReachable ports expo/expo packages/expo-network/android/src/main/java/expo/modules/network/NetworkUtils.kt
 * @ e9e324c (Kotlin to Java). MIT, see third_party/expo/LICENSE. Copyright (c) 2015-present 650 Industries, Inc. (aka
 * Expo). Device fields are the ones expo-device's DeviceModule.kt reads (Build.MANUFACTURER, MODEL, VERSION.RELEASE).
 */

/** What Rust asks of Android: the device, the languages, and the network (parallax-device-and-network-info). */
public final class DeviceInfo {
    private DeviceInfo() {}

    /** {@code {manufacturer, model, release, languages joined by ","}}. */
    public static String[] info(Context context) {
        LocaleList locales = context.getResources().getConfiguration().getLocales();
        StringBuilder languages = new StringBuilder();
        for (int i = 0; i < locales.size(); i++) {
            if (i > 0) languages.append(',');
            languages.append(locales.get(i).toLanguageTag());
        }
        return new String[] {Build.MANUFACTURER, Build.MODEL, Build.VERSION.RELEASE, languages.toString()};
    }

    /** {@code {"1" or "0" for online, "wifi", "cellular", "ethernet", "other" or "none"}}. Needs ACCESS_NETWORK_STATE. */
    public static String[] network(Context context) {
        ConnectivityManager manager = (ConnectivityManager) context.getSystemService(Context.CONNECTIVITY_SERVICE);
        Network network = manager.getActiveNetwork();
        NetworkCapabilities capabilities = network == null ? null : manager.getNetworkCapabilities(network);
        if (capabilities == null) return new String[] {"0", "none"};
        return new String[] {isInternetReachable(manager, network, capabilities) ? "1" : "0", kind(capabilities)};
    }

    /** Both INTERNET and VALIDATED, a usable state, and for a VPN some downstream bandwidth. */
    static boolean isInternetReachable(ConnectivityManager manager, Network network, NetworkCapabilities capabilities) {
        boolean usable;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            usable = capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_SUSPENDED);
        } else {
            NetworkInfo info = manager.getNetworkInfo(network);
            usable = info != null && info.getDetailedState() == NetworkInfo.DetailedState.CONNECTED;
        }
        boolean reachable = capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                && capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
                && usable;
        if (capabilities.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) {
            reachable = reachable && capabilities.getLinkDownstreamBandwidthKbps() != 0;
        }
        return reachable;
    }

    private static String kind(NetworkCapabilities capabilities) {
        if (capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) return "wifi";
        if (capabilities.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)) return "cellular";
        if (capabilities.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) return "ethernet";
        return "other";
    }
}
