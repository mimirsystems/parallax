// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismSecurity.java @ d8dad48 (`kind`,
// `deviceSecure`, `canAuthenticate`, `error`, `prompt`). MIT, see third_party/prism/LICENSE. Dropped: the keystore keys and
// the biometric-bound secrets (`CryptoObject`, `Unlocked`), `PrismHost` and `PrismDevice` (the activity is a parameter; answers
// go to Rust's pointer). Changed: the prompt asks the person only, and answers `ok`.

package io.github.xuckless.parallax.biometric;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.Context;
import android.content.pm.PackageManager;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;

/** One check of the person. {@code reply} is Rust's pointer (src/android.rs), given back once. Main thread only. */
public final class Biometric {
    private Biometric() {}

    /** {@code status}: the sensor and what is set up, as {@code kind,enrolled,passcode}; {@code authenticate}: the prompt. */
    public static void call(Activity activity, long reply, String name, String argument) {
        if (name.equals("status")) {
            boolean enrolled = canAuthenticate(activity) == BiometricManager.BIOMETRIC_SUCCESS;
            nativeAnswer(reply, null, kind(activity) + "," + enrolled + "," + deviceSecure(activity));
        } else if (name.equals("authenticate")) {
            // The argument: "1" or "0" (the device passcode may do), a newline, the reason.
            int line = argument.indexOf('\n');
            prompt(activity, reply, argument.substring(line + 1), argument.startsWith("1"));
        } else {
            nativeAnswer(reply, "failed", "unknown call");
        }
    }

    private static void fail(long reply, String what) {
        boolean named = what.equals("cancelled") || what.equals("unavailable");
        nativeAnswer(reply, named ? what : "failed", named ? null : what);
    }

    /** The sensor: PackageManager features (BiometricManager does not say which). */
    static String kind(Activity activity) {
        PackageManager pm = activity.getPackageManager();
        if (pm.hasSystemFeature(PackageManager.FEATURE_FINGERPRINT)) return "fingerprint";
        if (pm.hasSystemFeature(PackageManager.FEATURE_FACE)) return "face";
        if (pm.hasSystemFeature(PackageManager.FEATURE_IRIS)) return "iris";
        return "none";
    }

    static boolean deviceSecure(Activity activity) {
        KeyguardManager k = (KeyguardManager) activity.getSystemService(Context.KEYGUARD_SERVICE);
        return k != null && k.isDeviceSecure();
    }

    @SuppressWarnings("deprecation")
    static int canAuthenticate(Activity activity) {
        BiometricManager m = (BiometricManager) activity.getSystemService(Context.BIOMETRIC_SERVICE);
        if (m == null) return BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE;
        return Build.VERSION.SDK_INT >= 30
                ? m.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK)
                : m.canAuthenticate();
    }

    static String error(int code, CharSequence message) {
        switch (code) {
            case BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED:
            case BiometricPrompt.BIOMETRIC_ERROR_CANCELED:
                return "cancelled";
            case BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS:
            case BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT:
            case BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE:
            case BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL:
                return "unavailable";
            default:
                return String.valueOf(message);
        }
    }

    /** BiometricPrompt: any biometric, then the PIN when {@code passcode}. */
    @SuppressWarnings("deprecation")
    private static void prompt(Activity activity, long reply, String title, boolean passcode) {
        activity.runOnUiThread(() -> {
            BiometricPrompt.Builder b = new BiometricPrompt.Builder(activity).setTitle(title);
            boolean credential = passcode && deviceSecure(activity);
            if (Build.VERSION.SDK_INT >= 30) {
                int weak = BiometricManager.Authenticators.BIOMETRIC_WEAK;
                b.setAllowedAuthenticators(credential ? weak | BiometricManager.Authenticators.DEVICE_CREDENTIAL : weak);
            } else {
                b.setDeviceCredentialAllowed(credential);
            }
            if (!credential) {
                b.setNegativeButton(activity.getString(android.R.string.cancel), activity.getMainExecutor(),
                        (dialog, which) -> fail(reply, "cancelled"));
            }
            BiometricPrompt.AuthenticationCallback cb = new BiometricPrompt.AuthenticationCallback() {
                @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r) {
                    nativeAnswer(reply, null, "ok");
                }
                @Override public void onAuthenticationError(int code, CharSequence message) {
                    fail(reply, error(code, message));
                }
                // A finger or face that does not match: the prompt stays and says so.
                @Override public void onAuthenticationFailed() {}
            };
            try {
                b.build().authenticate(new CancellationSignal(), activity.getMainExecutor(), cb);
            } catch (Exception e) {
                fail(reply, "unavailable");
            }
        });
    }

    private static native void nativeAnswer(long reply, String errorName, String text);
}
