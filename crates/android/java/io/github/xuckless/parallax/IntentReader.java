package io.github.xuckless.parallax;

import android.content.Context;
import android.content.Intent;

/**
 * Reads an intent that opened the app and says what for, as a link {@link AppOpenedLink} builds. A plugin names its
 * readers in its {@code application.xml}: {@code <meta-data android:name="parallax.intent_reader.<anything>"
 * android:value="the.Class" />}; the Activity makes each with its no-argument constructor and asks it of every intent
 * ({@code ParallaxActivity.sendLink}, docs/app-opened.md). The first answer that is not null is delivered.
 */
public interface IntentReader {
  /** The link for {@code intent}, or null when it is not one this reader knows. */
  String read(Context context, Intent intent);
}
