// Parallax's own view. Surface handling read from Flutter's FlutterSurfaceView as reference. How it
// fits together: docs/android.md.
package io.github.xuckless.parallax;

import android.content.Context;
import android.content.res.Configuration;
import android.os.Bundle;
import android.util.SparseArray;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewStructure;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.autofill.AutofillValue;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.nio.ByteBuffer;

/**
 * GPUI's view in a {@link ParallaxActivity}: the surface it draws into, and the natives every GPUI
 * view reaches Rust through (parallax-android, crates/android/src/host.rs). Everything runs on the
 * main thread. What it does with input, insets and frames is {@link ParallaxViewDelegate}'s.
 */
final class ParallaxSurfaceView extends SurfaceView implements SurfaceHolder.Callback {
  // Bound by JNI_OnLoad (RegisterNatives, the `natives` table in host.rs). Sizes and insets in pixels.
  // Every call that sends the density also sends `touchSlop`, the device's touch slop in pixels, as
  // FlutterView.sendViewportMetricsToFlutter sends devicePixelRatio and physicalTouchSlop together.
  // The `activity` argument is the id nativeActivityCreated gave this view's Activity: Rust routes
  // each event to that Activity's own GPUI window, and drops events from a destroyed Activity
  // (late callbacks).
  // `languageTags`: the app's locales, BCP-47 tags joined by commas, preference order
  // (LocaleList.toLanguageTags()); the fonts take them when the first surface starts the app.
  static native void nativeSurfaceCreated(
      int activity,
      Surface surface,
      float density,
      int touchSlop,
      float refreshRate,
      String languageTags);

  // The app's locales after a configuration change (system or per-app language), as above; the
  // per-language font order follows them. Named after Flutter's LocalizationPlugin.sendLocalesToFlutter.
  static native void nativeLocalesChanged(int activity, String languageTags);

  // Starts the app's Rust side with no window, if it is not running (ParallaxStartWithoutWindow), with
  // the app's locales as nativeSurfaceCreated sends them. The first Activity's surface then opens a window.
  static native void nativeStartWithoutWindow(String languageTags);

  // The app's Application (never an Activity), from ParallaxActivity.onCreate and
  // ParallaxStartWithoutWindow: Rust holds it for the process's life, so plugins reach Java with no
  // Activity shown.
  static native void nativeApplicationContext(Context application);

  // A link that opened the app: an Activity's ACTION_VIEW intent, at its create or a new intent.
  static native void nativeOpenUrl(String url);

  // Configuration.fontScale, when the view is made and after every configuration change: GPUI's
  // text scale factor. As FlutterView.sendUserSettingsToFlutter's setTextScaleFactor.
  static native void nativeTextScaleFactor(float fontScale);

  // Light or dark, from the constructor and each configuration change (SystemColors.isDarkMode).
  static native void nativeColorScheme(int activity, boolean dark);

  // The OS layout direction resolved for this view's configuration (ParallaxViewDelegate.isRtl):
  // true when right-to-left. From the constructor and each configuration change, which the manifest's
  // locale|layoutDirection keeps from recreating the Activity.
  static native void nativeLayoutDirection(int activity, boolean rtl);

  // The contrast level changed (SystemColors.watchContrast): not a configuration change, so GPUI's
  // appearance observers are told here and read the new level.
  static native void nativeContrastChanged(int activity);

  static native void nativeSurfaceChanged(
      int activity, int width, int height, float density, int touchSlop);

  static native void nativeSurfaceDestroyed(int activity);

  // Every vsync: GPUI draws if anything changed. Returns whether the loop posts the next vsync:
  // false parks Choreographer until a wake (input, insets, surface events, GPUI's frame demand).
  static native boolean nativeFrame(int activity);

  // GPUI's pending calls to the platform, or null when there are none: a JSON object of Flutter
  // channel name → that channel's calls, each {"method", "args"} in Flutter's encoding, in order.
  // "flutter/textinput" goes to TextInputChannel.handleFrameworkCalls; "flutter/platform" holds
  // HapticFeedback.vibrate calls (args null for HapticFeedback.vibrate()) and SystemNavigator.pop
  // (the app closed this Activity's GPUI window). One pull for both.
  static native String nativeFrameworkCalls(int activity);

  // Also after a density change: ParallaxActivity.onConfigurationChanged re-applies the insets, and
  // the surface keeps its pixel size, so no surfaceChanged follows.
  static native void nativeInsets(
      int activity,
      float density,
      int touchSlop,
      int safeLeft,
      int safeTop,
      int safeRight,
      int safeBottom,
      int imeLeft,
      int imeTop,
      int imeRight,
      int imeBottom);

  // Flutter's pointer data packet (AndroidTouchProcessor): `position` bytes of a direct buffer,
  // read before the call returns. Named after FlutterJNI.nativeDispatchPointerDataPacket.
  // `nativeView`: the handle of the native view that has these touches too and competes with GPUI
  // for them, or -1. Returns whether GPUI has won one of them.
  static native boolean nativeDispatchPointerDataPacket(
      int activity, ByteBuffer buffer, int position, int nativeView);

  // ParallaxActivity.onCreate: a new Activity, with its own GPUI window; returns its id for every
  // later event. `platformPlugin`: the Activity's, which Rust keeps for the clipboard.
  // Declared here so one class holds every native JNI_OnLoad binds.
  static native int nativeActivityCreated(PlatformPlugin platformPlugin);

  // ParallaxActivity's lifecycle, focus and memory callbacks: its id, one of its EVENT_* codes and a
  // value (focus flag or trim level).
  static native void nativeActivityEvent(int activity, int event, int value);

  // ParallaxActivity's OnBackInvokedCallback: a step (ParallaxActivity.BACK_*) and the BackEvent's
  // touch, progress and swipe edge (NaN touches and zeros when the step has no event).
  static native void nativeBackGesture(
      int activity, int step, float touchX, float touchY, float progress, int swipeEdge);

  // Flutter's key data packet (KeyData.toBytes, the whole direct buffer), read before the call
  // returns, the event's isCanceled() (key data has no field for it: a cancelled back release
  // must not go back) and its getMetaState() (Gboard's select mode holds Shift only there). Returns whether GPUI handled it: the reply Flutter's framework sends
  // asynchronously.
  static native boolean nativeDispatchKeyData(
      int activity, ByteBuffer packet, boolean canceled, int metaState);

  // Text input (TextInputChannel): the editing state after an IME edit, in UTF-16 offsets, -1 for
  // none (Flutter's TextInputClient.updateEditingState); GPUI applies it synchronously.
  static native void nativeUpdateEditingState(
      int activity,
      String text,
      int selectionStart,
      int selectionEnd,
      int composingStart,
      int composingEnd);

  // The IME's editor action, by Flutter's name ("TextInputAction.done", ...).
  static native void nativePerformAction(int activity, String action);

  // GPUI's bounds of the UTF-16 range [start, end) in view pixels into `ltrb`; false if none.
  static native boolean nativeBoundsForRange(int activity, int start, int end, float[] ltrb);

  // AccessibilityInfoModule: Settings.Global's TRANSITION_ANIMATION_SCALE and ANIMATOR_DURATION_SCALE
  // as stored (null when never written); Rust decides whether motion is reduced.
  static native void nativeAccessibilitySettings(
      String transitionAnimationScale, String animatorDurationScale);

  // ParallaxActivity.onCreate, once this view exists: the NativeViews Rust places the Activity's
  // native views with (docs/native-view-android.md).
  static native void nativeViewCreated(int activity, NativeViews nativeViews);

  // A touch down at (x, y) in view pixels: the handle of the native view GPUI shows
  // topmost there (no GPUI element over it), else -1 (NativeViewTouchDispatcher).
  static native int nativeHitTestNativeView(int activity, float x, float y);

  // A wheel turn at (x, y) in view pixels, its deltas with GPUI's signs: the handle of the native view
  // that has the scroll it is part of, else -1 (NativeViewTouchDispatcher).
  static native int nativeViewHavingScroll(
      int activity, float x, float y, float deltaX, float deltaY);

  // A native view took Android focus by itself (a tap on a page's text field): GPUI focuses its
  // handle, by which NativeViews.focus may be called back. Flutter's PlatformViewsChannel2.invokeViewFocused.
  static native void nativeFocusNativeView(int activity, int nativeView);

  // Tab went past the last part of the focused native view, or Shift+Tab before its first.
  static native void nativeLeaveNativeView(int activity, int nativeView, boolean pastLastPart);

  // Whether a View that is neither GPUI's nor a native view has Android focus: a field of the app
  // around an island. GPUI's window is inactive then.
  static native void nativeHostViewFocused(int activity, boolean focused);

  // Accessibility (docs/android-a11y.md): the AccessibilityNodeProvider's calls, answered by
  // AccessKit's ported Android adapter (crates/android/src/a11y/). `host` is this view; the first
  // call after the window opened (or after accessibility went off) activates GPUI's tree.
  static native AccessibilityNodeInfo nativeA11yCreateNodeInfo(
      int activity, View host, int virtualViewId);

  static native AccessibilityNodeInfo nativeA11yFindFocus(int activity, View host, int focusType);

  // Whether the adapter took the action (performAction's return value).
  static native boolean nativeA11yPerformAction(
      int activity, View host, int virtualViewId, int action, Bundle arguments);

  // A hover event while touch exploration is on (MotionEvent's action, x and y in view pixels):
  // whether the adapter took it. AccessKit's Adapter.on_hover_event.
  // nativeA11yHover's answers: the adapter took the hover; it is over a stitched native View, which
  // this view leaves it to (its parent then offers it to the View below, in NativeViews' underlay);
  // the adapter did not take it.
  static final int HOVER_TAKEN = 0;
  static final int HOVER_NATIVE_VIEW = 1;
  static final int HOVER_NOT_TAKEN = 2;

  static native int nativeA11yHover(int activity, View host, int action, float x, float y);

  static native void nativeA11yTouchExplorationEnded(int activity, View host);

  // Android's accessibility went off: Rust drops its copy of the tree and GPUI stops building it.
  static native void nativeA11yDisabled(int activity);

  // GPUI's prompt answered (DialogModule): React Native's callback arguments, (action, which).
  // `token` is the one Rust gave showAlertForNative.
  static native void nativeDialogResult(int token, String action, int which);

  // A file prompt answered (FilePicker): its paths, or both null for a cancel, or an error message.
  static native void nativePathsResult(int token, String[] paths, String error);

  private final ParallaxViewDelegate delegate;

  /** The app's native views, under this view (docs/native-view-android.md). */
  final NativeViews nativeViews;

  // `platformPlugin`: the Activity's; a test without an Activity passes a mock.
  ParallaxSurfaceView(Context context, int activity, PlatformPlugin platformPlugin) {
    super(context);
    delegate = new ParallaxViewDelegate(this, this, activity, platformPlugin);
    nativeViews = delegate.nativeViews;
    getHolder().addCallback(this);
  }

  void startFrames() {
    delegate.startFrames();
  }

  void stopFrames() {
    delegate.stopFrames();
  }

  @Override
  public void surfaceCreated(SurfaceHolder holder) {
    delegate.surfaceCreated(holder.getSurface());
  }

  @Override
  public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
    delegate.surfaceChanged(width, height);
  }

  @Override
  public void surfaceDestroyed(SurfaceHolder holder) {
    delegate.surfaceDestroyed();
  }

  @Override
  protected void onConfigurationChanged(Configuration newConfig) {
    super.onConfigurationChanged(newConfig);
    delegate.onConfigurationChanged(newConfig);
  }

  @Override
  public boolean onTouchEvent(MotionEvent event) {
    return delegate.onTouchEvent(event);
  }

  @Override
  public boolean onGenericMotionEvent(MotionEvent event) {
    return delegate.onGenericMotionEvent(event) || super.onGenericMotionEvent(event);
  }

  // The app's only view takes focus as soon as it is in the window: without it, key events stop at
  // the DecorView. (FlutterView relies on Android's initial focus, which this view did not get on
  // the API 35 emulator.)
  @Override
  protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    requestFocus();
    delegate.onAttachedToWindow();
  }

  @Override
  protected void onDetachedFromWindow() {
    delegate.onDetachedFromWindow();
    super.onDetachedFromWindow();
  }

  @Override
  public AccessibilityNodeProvider getAccessibilityNodeProvider() {
    return delegate.getAccessibilityNodeProvider();
  }

  @Override
  public boolean dispatchHoverEvent(MotionEvent event) {
    Boolean taken = delegate.dispatchHoverEvent(event);
    return taken == null ? super.dispatchHoverEvent(event) : taken;
  }

  @Override
  public boolean dispatchKeyEvent(KeyEvent event) {
    return delegate.dispatchKeyEvent(event) || super.dispatchKeyEvent(event);
  }

  @Override
  public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
    return delegate.onCreateInputConnection(outAttrs);
  }

  @Override
  public void onProvideAutofillVirtualStructure(ViewStructure structure, int flags) {
    super.onProvideAutofillVirtualStructure(structure, flags);
    delegate.onProvideAutofillVirtualStructure(structure, flags);
  }

  @Override
  public void autofill(SparseArray<AutofillValue> values) {
    delegate.autofill(values);
  }

  @Override
  public WindowInsets onApplyWindowInsets(WindowInsets insets) {
    delegate.onApplyWindowInsets(insets);
    return super.onApplyWindowInsets(insets);
  }
}
