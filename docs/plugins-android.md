# Android plugins: activity results

How plugin Java hears about Activity results and the Activity's end. Contract and metadata: [plugins.md](plugins.md).

Plugin Java that starts an Activity for a result (a picker, a share target) or must let go when the Activity goes
registers on the Activity's `ParallaxActivityHost` (Java Tier A, Flutter's `ActivityPluginBinding` shape):
`addActivityResultListener` / `removeActivityResultListener`
(`ParallaxActivity.ActivityResultListener.onActivityResult(requestCode, resultCode, data)`, return `true` when it was
yours; every listener sees every result) and `addOnDestroyListener` / `removeOnDestroyListener` (runs before the
Activity's GPUI window closes). Get the Activity with `parallax::android::with_activity` and its host with
`ParallaxActivityHost.of(activity)`: `ParallaxActivity` is its own, and an Activity of another app that shows [native
islands](native-islands-android.md) carries one, so never cast to `ParallaxActivity`. `host.startActivityForResult`
and `host.startIntentSenderForResult` (for a Play services resolution, instead of its `startResolutionForResult`) bring
the result back to the listeners in both; the Activity's own methods don't in another app's. Pick request codes of your
own (parallax-android uses 4137 and 4138). Main thread only. Example: [FilePicker.java](../crates/android/java/io/github/xuckless/parallax/FilePicker.java).

A plugin's dialog shows through `ParallaxActivityHost.dialogModule()` (React Native's `DialogModule`, its `KEY_` and
`ACTION_` constants public), so the Activity has one dialog up at a time: parallax-system's action sheet does
([system-android.md](system-android.md)).


---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
