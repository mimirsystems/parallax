// Parallax's own glue (not ported): what GPUI's view does, whichever kind of view it is, as Flutter's
// FlutterActivityAndFragmentDelegate is for its Activity and Fragment. Ported into it, from
// engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): touchSlop() and guessBottomKeyboardInset() (with its
// use in onApplyWindowInsets before API 30); the rest reads FlutterView as reference. Copyright 2014
// The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. How it fits together:
// docs/android.md.
package io.github.xuckless.parallax;

import static io.github.xuckless.parallax.ParallaxSurfaceView.*;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.text.TextUtils;
import android.util.Log;
import android.util.SparseArray;
import android.view.Choreographer;
import android.view.Display;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewStructure;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityManager;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.autofill.AutofillValue;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * GPUI's view: {@link ParallaxSurfaceView} in a {@link ParallaxActivity}, {@link ParallaxTextureView}
 * in someone else's. Forwards its surface, vsync frames, insets, input and accessibility to Rust over
 * ParallaxSurfaceView's natives. A method named after a View's is called from that View's override,
 * which falls back to the View's own where this does not answer.
 *
 * <p>Touch and mouse: onTouchEvent and onGenericMotionEvent → the ported AndroidTouchProcessor →
 * nativeDispatchPointerDataPacket (see docs/android-touch.md, docs/android-mouse.md). Keys:
 * dispatchKeyEvent → the ported KeyboardManager → nativeDispatchKeyData (see docs/android-keys.md).
 * Text input: the ported TextInputPlugin, synced with GPUI over the natives (see
 * docs/android-text-input.md). Accessibility: getAccessibilityNodeProvider and dispatchHoverEvent →
 * AccessKit's ported adapter in Rust, over the nativeA11y* natives (see docs/android-a11y.md).
 */
final class ParallaxViewDelegate
    implements Choreographer.FrameCallback,
        KeyboardManager.ViewDelegate,
        AccessibilityManager.AccessibilityStateChangeListener,
        AccessibilityManager.TouchExplorationStateChangeListener {
  private static final String TAG = "ParallaxView";

  // Both tag what they send with `activity`, so they are built once it is set.
  private final View view;

  private final AndroidTouchProcessor touchProcessor;

  private final KeyboardManager keyboardManager;

  private final TextInputChannel textInputChannel;

  private final TextInputPlugin textInputPlugin;

  // Plays GPUI's haptics on the Activity's decor view, as Flutter's embedding does.
  private final PlatformPlugin platformPlugin;

  /** The app's native views, under this view (docs/native-view-android.md). */
  final NativeViews nativeViews;

  private final NativeViewTouchDispatcher nativeViewTouches;

  private final AccessibilityManager accessibilityManager;

  // As AccessibilityBridge: one provider for the view's life, returned only while accessibility is
  // on (FlutterView.getAccessibilityNodeProvider).
  private final AccessibilityNodeProvider accessibilityNodeProvider =
      new AccessibilityNodeProvider() {
        @Override
        public AccessibilityNodeInfo createAccessibilityNodeInfo(int virtualViewId) {
          return nativeA11yCreateNodeInfo(activity, view, virtualViewId);
        }

        @Override
        public AccessibilityNodeInfo findFocus(int focusType) {
          return nativeA11yFindFocus(activity, view, focusType);
        }

        @Override
        public boolean performAction(int virtualViewId, int action, Bundle arguments) {
          return nativeA11yPerformAction(
              activity, view, virtualViewId, action, arguments);
        }
      };

  // SystemColors.watchContrast's handle while attached; null before Android 14.
  private Object contrastWatch;

  /** Whether the Activity is resumed (onResume to onPause): the loop may post, and parks when Rust
   *  says GPUI is idle (nativeFrame's reply), until a wake posts again. */
  private boolean framesRunning;

  /** Whether a Choreographer callback is currently posted. */
  private boolean framePosted;

  /** The id nativeActivityCreated gave the Activity showing this view; tags every event it sends. */
  private final int activity;

  // `platformPlugin`: the Activity's, as Flutter's Activity delegate builds the PlatformPlugin (on
  // the Activity, whose decor view plays the haptics); a test without an Activity passes a mock.
  // `surface`: `view` when it is a SurfaceView, else null (NativeViews).
  ParallaxViewDelegate(
      View view, SurfaceView surface, int activity, PlatformPlugin platformPlugin) {
    this.view = view;
    this.activity = activity;
    this.platformPlugin = platformPlugin;
    // As FlutterView: no platform views, so motion events are not tracked.
    touchProcessor = new AndroidTouchProcessor(activity, /* trackMotionEvents= */ false);
    // A key GPUI handles may edit the field: the IME's mirror takes GPUI's state before the IME's
    // next call (Gboard sends DEL as a key event, then may commit text before the next vsync). Both
    // hardware keys and the IME's sendKeyEvent come through here.
    keyboardManager =
        new KeyboardManager(this) {
          @Override
          public boolean handleEvent(KeyEvent keyEvent) {
            boolean handled = super.handleEvent(keyEvent);
            runFrameworkCalls();
            return handled;
          }
        };
    textInputChannel = new TextInputChannel(activity);
    textInputPlugin = new TextInputPlugin(view, textInputChannel);
    Context context = view.getContext();
    accessibilityManager = context.getSystemService(AccessibilityManager.class);
    nativeTextScaleFactor(view.getResources().getConfiguration().fontScale);
    nativeColorScheme(activity, SystemColors.isDarkMode(context));
    nativeLayoutDirection(activity, isRtl(view.getResources().getConfiguration()));
    nativeViews = new NativeViews(activity, view, surface, textInputPlugin);
    // Rust's frame waker reaches the parked loop through NativeViews.wakeFrames.
    nativeViews.frameWake = this::wakeFrames;
    nativeViewTouches =
        new NativeViewTouchDispatcher(
            (x, y) -> nativeHitTestNativeView(activity, x, y),
            nativeViews,
            (event, nativeView) ->
                touchProcessor.onTouchEvent(
                    event, AndroidTouchProcessor.IDENTITY_TRANSFORM, nativeView),
            (x, y, deltaX, deltaY) -> nativeViewHavingScroll(activity, x, y, deltaX, deltaY));
    // No default focus highlight (API 26+): out of touch mode Android draws a translucent grey over
    // the focused view, which here is GPUI's whole frame (white read 224 of 255). GPUI draws its own
    // focus.
    view.setDefaultFocusHighlightEnabled(false);
    // As FlutterView: focusable, so key events (and later the IME) reach this view.
    view.setFocusable(true);
    view.setFocusableInTouchMode(true);
    // As FlutterView: the autofill service asks this view for its fields (TextInputPlugin's virtual
    // structure).
    view.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_YES);
  }

  void startFrames() {
    if (!framesRunning) {
      framesRunning = true;
      postFrame();
    }
  }

  void stopFrames() {
    framesRunning = false;
    framePosted = false;
    Choreographer.getInstance().removeFrameCallback(this);
  }

  // Posts the next vsync when resumed and none is posted: the one place the callback is posted.
  private void postFrame() {
    if (framesRunning && !framePosted) {
      framePosted = true;
      Choreographer.getInstance().postFrameCallback(this);
    }
  }

  // A wake (Rust's frame waker, through NativeViews; or an event below): the next vsync runs on the
  // main thread, whenever this is called from. Coalesced by postFrame's framePosted.
  void wakeFrames() {
    view.post(this::postFrame);
  }

  @Override
  public void doFrame(long frameTimeNanos) {
    framePosted = false;
    boolean keepPosting = nativeFrame(activity);
    runFrameworkCalls();
    if (keepPosting) {
      postFrame();
    }
  }

  void surfaceCreated(Surface surface) {
    wakeFrames();
    nativeViews.surfaceCreated();
    Display display = view.getDisplay();
    float refreshRate = display == null ? 0f : display.getRefreshRate();
    // Per-app locales (API 33+) are in the Activity's configuration, not the system property.
    nativeSurfaceCreated(
        activity,
        surface,
        density(),
        touchSlop(),
        refreshRate,
        view.getResources().getConfiguration().getLocales().toLanguageTags());
  }

  // As FlutterView.onConfigurationChanged: send the locales on every configuration change (the
  // manifest's configChanges includes locale|layoutDirection, so the Activity is not recreated);
  // Rust ignores an unchanged list.
  void onConfigurationChanged(Configuration newConfig) {
    wakeFrames();
    nativeLocalesChanged(activity, newConfig.getLocales().toLanguageTags());
    nativeTextScaleFactor(newConfig.fontScale);
    nativeColorScheme(activity, SystemColors.isDarkMode(view.getContext()));
    nativeLayoutDirection(activity, isRtl(newConfig));
    nativeViews.configurationChanged(newConfig);
  }

  void surfaceChanged(int width, int height) {
    wakeFrames();
    nativeSurfaceChanged(activity, width, height, density(), touchSlop());
    nativeViews.surfaceChanged();
  }

  void surfaceDestroyed() {
    // Rust releases its ANativeWindow before this returns, as Android requires.
    nativeSurfaceDestroyed(activity);
  }

  boolean onTouchEvent(MotionEvent event) {
    wakeFrames();
    // As FlutterView.onTouchEvent: deliver moves as they arrive, not batched to vsync.
    view.requestUnbufferedDispatch(event);
    // GPUI gets every touch here but those that are a native view's: it competes for some of them in
    // the dispatcher.
    if (nativeViewTouches.handleTouchEvent(event)) {
      return true;
    }
    return touchProcessor.onTouchEvent(event);
  }

  // As FlutterView.onGenericMotionEvent: mouse hover moves and wheel turns (the processor takes
  // pointer-class hover moves and scrolls, and leaves the rest to Android). Hover events reach here
  // because this view's onHoverEvent does not take them (it is not clickable), as in FlutterView
  // without accessibility, and dispatchHoverEvent passes on those the accessibility adapter did not
  // take.
  boolean onGenericMotionEvent(MotionEvent event) {
    wakeFrames();
    nativeViewTouches.handleHoverEvent(event);
    if (nativeViewTouches.handleGenericMotionEvent(event)) {
      return true;
    }
    boolean handled = touchProcessor.onGenericMotionEvent(event, view.getContext());
    return nativeViewTouches.handleGenericMotionEvent(event) || handled;
  }

  void onAttachedToWindow() {
    accessibilityManager.addAccessibilityStateChangeListener(this);
    accessibilityManager.addTouchExplorationStateChangeListener(this);
    contrastWatch = SystemColors.watchContrast(view.getContext(), () -> nativeContrastChanged(activity));
  }

  // As AccessibilityBridge.release.
  void onDetachedFromWindow() {
    accessibilityManager.removeAccessibilityStateChangeListener(this);
    accessibilityManager.removeTouchExplorationStateChangeListener(this);
    SystemColors.unwatchContrast(view.getContext(), contrastWatch);
    contrastWatch = null;
  }

  // As AccessibilityBridge's accessibilityStateChangeListener: accessibility going off drops Rust's
  // tree (onAndroidAccessibilityDisabled); going on needs nothing, the provider's first call
  // activates it.
  @Override
  public void onAccessibilityStateChanged(boolean enabled) {
    if (!enabled) {
      nativeA11yDisabled(activity);
    }
  }

  // As AccessibilityBridge's touchExplorationStateChangeListener: touch exploration going off ends
  // the hover (onTouchExplorationExit), so the last hovered node gets its hover exit. Only on an
  // adapter a service already reads: this never activates one.
  @Override
  public void onTouchExplorationStateChanged(boolean enabled) {
    if (!enabled) {
      nativeA11yTouchExplorationEnded(activity, view);
    }
  }

  // As FlutterView.getAccessibilityNodeProvider: the provider only while accessibility is on, so
  // nothing asks Rust for a tree (and GPUI builds none) otherwise.
  AccessibilityNodeProvider getAccessibilityNodeProvider() {
    return accessibilityManager.isEnabled() ? accessibilityNodeProvider : null;
  }

  // As FlutterView.onHoverEvent → AccessibilityBridge.onAccessibilityHoverEvent: with touch
  // exploration on (TalkBack), hovers are a finger exploring and go to the adapter first. One over a
  // stitched native View is declined outright, never offered to GPUI's pointer path, so the parent
  // offers it to that View (Flutter's PlatformOverlayView, ignorePlatformViews). One the adapter
  // does not take, and every hover without touch exploration (a mouse), goes on to Android's
  // dispatch, which hands it to onGenericMotionEvent and GPUI's pointer path. Null: that dispatch.
  Boolean dispatchHoverEvent(MotionEvent event) {
    if (!accessibilityManager.isTouchExplorationEnabled()) {
      return null;
    }
    switch (nativeA11yHover(activity, view, event.getAction(), event.getX(), event.getY())) {
      case HOVER_TAKEN:
        return true;
      case HOVER_NATIVE_VIEW:
        return false;
      default:
        return null;
    }
  }

  // As FlutterView.dispatchKeyEvent: KeyboardManager answers every event it has not redispatched
  // itself; a redispatched one goes on to Android (back → the Activity, volume → the system).
  boolean dispatchKeyEvent(KeyEvent event) {
    wakeFrames();
    KeyEvent.DispatcherState state = view.getKeyDispatcherState();
    if (state != null) {
      if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
        // Tell Android to start tracking this event.
        state.startTracking(event, view);
      } else if (event.getAction() == KeyEvent.ACTION_UP) {
        // Stop tracking the event.
        state.handleUpEvent(event);
      }
    }
    return keyboardManager.handleEvent(event);
  }

  // As FlutterView: keys GPUI did not handle go to the IME (TextInputPlugin) before Android.
  @Override
  public boolean onTextInputKeyEvent(KeyEvent keyEvent) {
    return textInputPlugin.handleKeyEvent(keyEvent);
  }

  // As FlutterView.onCreateInputConnection.
  InputConnection onCreateInputConnection(EditorInfo outAttrs) {
    return textInputPlugin.createInputConnection(view, keyboardManager, outAttrs);
  }

  // As FlutterView: the focused field, if it has an autofill hint, as a virtual child.
  void onProvideAutofillVirtualStructure(ViewStructure structure, int flags) {
    textInputPlugin.onProvideAutofillVirtualStructure(structure, flags);
  }

  // As FlutterView: values the user picked from the autofill service. The focused field's value
  // goes to GPUI as an IME edit would (TextInputPlugin.autofill → nativeUpdateEditingState).
  void autofill(SparseArray<AutofillValue> values) {
    textInputPlugin.autofill(values);
  }

  // GPUI's pending framework calls, run outside GPUI's draw and key dispatch, so the IME's
  // synchronous callbacks (restartInput → onCreateInputConnection) reach Rust with GPUI free. Every
  // vsync: a long press GPUI recognizes on a timer plays its haptic within a frame.
  private void runFrameworkCalls() {
    String calls = nativeFrameworkCalls(activity);
    if (calls == null) {
      return;
    }
    try {
      JSONObject channels = new JSONObject(calls);
      JSONArray textInput = channels.optJSONArray("flutter/textinput");
      if (textInput != null) {
        textInputChannel.handleFrameworkCalls(textInput);
      }
      JSONArray platform = channels.optJSONArray("flutter/platform");
      if (platform != null) {
        runPlatformCalls(platform);
      }
    } catch (JSONException exception) {
      Log.e(TAG, "unreadable framework calls: " + exception.getMessage());
    }
  }

  // The `flutter/platform` calls GPUI makes, played as PlatformChannel's handler plays
  // `HapticFeedback.vibrate` (an unknown call or haptic type is logged, as its result.error). The
  // app closing this Activity's window calls PlatformPlugin.popSystemNavigator from Rust directly.
  private void runPlatformCalls(JSONArray calls) throws JSONException {
    for (int i = 0; i < calls.length(); i++) {
      JSONObject call = calls.getJSONObject(i);
      String method = call.getString("method");
      switch (method) {
        case "HapticFeedback.vibrate":
          String feedbackType = call.isNull("args") ? null : call.getString("args");
          try {
            platformPlugin.vibrateHapticFeedback(
                PlatformChannel.HapticFeedbackType.fromValue(feedbackType));
          } catch (NoSuchFieldException exception) {
            Log.e(TAG, exception.getMessage());
          }
          break;
        default:
          Log.e(TAG, "unknown flutter/platform call " + method);
          break;
      }
    }
  }

  @Override
  public int getActivityId() {
    return activity;
  }

  @Override
  public void redispatch(KeyEvent keyEvent) {
    view.getRootView().dispatchKeyEvent(keyEvent);
  }

  void onApplyWindowInsets(WindowInsets insets) {
    wakeFrames();
    if (Build.VERSION.SDK_INT >= 30) {
      Insets safe =
          insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
      Insets ime = insets.getInsets(WindowInsets.Type.ime());
      nativeInsets(
          activity,
          density(),
          touchSlop(),
          safe.left, safe.top, safe.right, safe.bottom, ime.left, ime.top, ime.right, ime.bottom);
    } else {
      // API 28-29: system window insets cover the bars and the keyboard, which is not split out
      // before API 30 (it arrives only with the manifest's adjustResize). As FlutterView, a bottom
      // inset guessBottomKeyboardInset calls a keyboard is the ime inset, not the bars' padding;
      // the cutout is reported separately.
      DisplayCutout cutout = insets.getDisplayCutout();
      int keyboard = guessBottomKeyboardInset(insets);
      nativeInsets(
          activity,
          density(),
          touchSlop(),
          Math.max(insets.getSystemWindowInsetLeft(), cutout == null ? 0 : cutout.getSafeInsetLeft()),
          Math.max(insets.getSystemWindowInsetTop(), cutout == null ? 0 : cutout.getSafeInsetTop()),
          Math.max(
              insets.getSystemWindowInsetRight(), cutout == null ? 0 : cutout.getSafeInsetRight()),
          Math.max(
              keyboard == 0 ? insets.getSystemWindowInsetBottom() : 0,
              cutout == null ? 0 : cutout.getSafeInsetBottom()),
          0,
          0,
          0,
          keyboard);
    }
  }

  // Uses inset heights and screen heights as a heuristic to determine if the insets should
  // be padded. When the on-screen keyboard is detected, we want to include the full inset
  // but when the inset is just the hidden nav bar, we want to provide a zero inset so the space
  // can be used.
  //
  // This method is replaced by Android API 30 (R/11) getInsets() method which can take the
  // android.view.WindowInsets.Type.ime() flag to find the keyboard inset.
  private int guessBottomKeyboardInset(WindowInsets insets) {
    int screenHeight = view.getRootView().getHeight();
    // Parallax change: the first insets arrive before the first layout, when the root view is 0
    // high, and Flutter's guess calls the navigation bar a keyboard; the display's height stands in.
    if (screenHeight == 0) {
      screenHeight = view.getResources().getDisplayMetrics().heightPixels;
    }
    // Magic number due to this being a heuristic. This should be replaced, but we have not
    // found a clean way to do it yet (Sept. 2018)
    final double keyboardHeightRatioHeuristic = 0.18;
    if (insets.getSystemWindowInsetBottom() < screenHeight * keyboardHeightRatioHeuristic) {
      // Is not a keyboard, so return zero as inset.
      return 0;
    } else {
      // Is a keyboard, so return the full inset.
      return insets.getSystemWindowInsetBottom();
    }
  }

  // The configuration's resolved layout direction: RTL or LTR when it settles one, else (INHERIT or
  // FIRSTSTRONG) the first locale's own direction, as TextUtils resolves it.
  private static boolean isRtl(Configuration config) {
    int direction = config.getLayoutDirection();
    if (direction == View.LAYOUT_DIRECTION_RTL) {
      return true;
    }
    if (direction == View.LAYOUT_DIRECTION_LTR) {
      return false;
    }
    return TextUtils.getLayoutDirectionFromLocale(config.getLocales().get(0))
        == View.LAYOUT_DIRECTION_RTL;
  }

  private float density() {
    return view.getResources().getDisplayMetrics().density;
  }

  // As FlutterView.sendViewportMetricsToFlutter's physicalTouchSlop. ViewConfiguration.get caches one
  // configuration per density, so this follows a density change.
  private int touchSlop() {
    return ViewConfiguration.get(view.getContext()).getScaledTouchSlop();
  }
}
