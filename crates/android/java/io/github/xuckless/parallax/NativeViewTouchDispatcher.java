// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/JSTouchDispatcher.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea), Kotlin to Java. Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// Kept: handleTouchEvent's gesture tracking (the target is found on ACTION_DOWN and keeps every
// event until ACTION_UP or ACTION_CANCEL) and its log messages. The target is a native view's
// handle, found by GPUI's hit test, and each event goes to the view itself, offset into its
// coordinates (NativeViews.dispatchTouchEvent, Flutter's translateMotionEvent), not to JS.
// Parallax's own (not in RN): the view's touch mode (NativeViews.touches) decides at the down
// whether the gesture goes to it and whether GPUI gets it too; handleHoverEvent sends a mouse's hovers,
// handleGenericMotionEvent wheel turns. Who wins a touch the view shares with GPUI, or has a wheel's scroll, is decided by GPUI's core
// (patches 0186 and 0197), not here: docs/native-view-android.md.
package io.github.xuckless.parallax;

import android.util.Log;
import android.view.MotionEvent;

/**
 * Forwards touch gestures that start on a native view which takes them (GPUI's hit test says the
 * view is topmost there, no GPUI element over it) to that Android View; GPUI gets the same events
 * too, none of them, or competes for them, as the view's touch mode says. ParallaxSurfaceView calls
 * {@link #handleTouchEvent} for every touch, before GPUI's own processor.
 */
final class NativeViewTouchDispatcher {
  private static final String TAG = "NativeViewTouch";

  /** GPUI's answer for a touch down: the handle of the native view topmost there, or -1. */
  interface HitTest {
    int nativeViewAt(float x, float y);
  }

  /** Gives GPUI an event that view `nativeView` has too. Returns whether GPUI has won a touch of it. */
  interface Contest {
    boolean dispatch(MotionEvent event, int nativeView);
  }

  /**
   * GPUI's answer for a wheel turn at (x, y) with GPUI's signs (positive: towards the top and the
   * left): the handle of the native view that has the scroll it is part of, or -1.
   */
  interface ScrollOwner {
    int nativeViewHavingScroll(float x, float y, float deltaX, float deltaY);
  }

  private final HitTest hitTest;

  private final ScrollOwner scrollOwner;

  private final NativeViews nativeViews;

  private final Contest contest;

  /**
   * Whose the current gesture is. Mirrors gpui core's `Contest` (patches 0186 and 0210): SHARED is Open, VIEW is
   * View, GPUI is Window; HELD is a SHARED gesture the view asked to keep before GPUI hears. One gesture has one
   * owner, however many pointers join it: core decides that, not this class. Change a state here only with
   * `Contest` in the fork.
   */
  private enum Gesture {
    /** GPUI's: none is under way, it started on no view that takes touches, or GPUI won it. */
    GPUI,
    /** The view's, while GPUI competes for it (TOUCHES_SHARED_WITH_PAGE). */
    SHARED,
    /** The view's: it asked to keep a SHARED one, and GPUI has yet to hear so. */
    HELD,
    /** The view's alone, to its end. */
    VIEW,
  }

  private Gesture gesture = Gesture.GPUI;

  /** The native view a gesture that isn't GPUI's goes to (RN's targetTag). */
  private int targetTag = -1;

  /** Where the current gesture started, and how far it has come. */
  private float startX;

  private float startY;

  private float movedX;

  private float movedY;

  /** The native view the mouse is over, or -1. */
  private int hoveredTag = -1;

  NativeViewTouchDispatcher(
      HitTest hitTest, NativeViews nativeViews, Contest contest, ScrollOwner scrollOwner) {
    this.hitTest = hitTest;
    this.scrollOwner = scrollOwner;
    this.nativeViews = nativeViews;
    this.contest = contest;
    // A scroller inside the view (a month pager, a WebView's carousel) has taken the drag. It may say
    // so between events too, so GPUI hears it with the next one (compete).
    nativeViews.onViewTakesDrag(
        () -> {
          if (gesture == Gesture.SHARED && !isScrollerAtItsEnd()) {
            gesture = Gesture.HELD;
          }
        });
  }

  /**
   * Whether the drag is one the view's scrollers can't follow, though they can scroll the other way. A
   * scroller asks to keep every drag along its axis, at its end too, where the page around it goes on.
   */
  private boolean isScrollerAtItsEnd() {
    if (movedX == 0 && movedY == 0) {
      return false;
    }
    int towards = NativeViewScrollers.towards(movedX, movedY);
    int axis =
        towards == NativeViewScrollers.TOP || towards == NativeViewScrollers.BOTTOM
            ? NativeViews.KEEPS_VERTICAL_DRAGS
            : NativeViews.KEEPS_HORIZONTAL_DRAGS;
    return (nativeViews.touches(targetTag) & axis) == 0
        && !nativeViews.canScrollTowards(targetTag, startX, startY, towards)
        && nativeViews.canScrollTowards(targetTag, startX, startY, towards ^ 1);
  }

  /** Forwards `ev` to the gesture's view, if it has one. Returns false when GPUI still has to get it. */
  boolean handleTouchEvent(MotionEvent ev) {
    int action = ev.getActionMasked();
    if (action == MotionEvent.ACTION_DOWN) {
      if (gesture != Gesture.GPUI) {
        Log.e(TAG, "Got DOWN touch before receiving UP or CANCEL from last gesture");
      }

      // First event for this gesture. We use the hit test to find the native view that will handle
      // this gesture, if any.
      startX = ev.getX();
      startY = ev.getY();
      targetTag = hitTest.nativeViewAt(startX, startY);
      gesture = started(nativeViews.touches(targetTag), ev);
    }
    if (gesture == Gesture.GPUI) {
      return false;
    }
    movedX = ev.getX() - startX;
    movedY = ev.getY() - startY;
    switch (action) {
      case MotionEvent.ACTION_DOWN:
      case MotionEvent.ACTION_MOVE:
      case MotionEvent.ACTION_POINTER_DOWN:
      case MotionEvent.ACTION_POINTER_UP:
        nativeViews.dispatchTouchEvent(targetTag, ev);
        compete(ev);
        break;
      case MotionEvent.ACTION_UP:
      case MotionEvent.ACTION_CANCEL:
        // End of the gesture: we expect no further event associated with it.
        nativeViews.dispatchTouchEvent(targetTag, ev);
        compete(ev);
        gesture = Gesture.GPUI;
        break;
      default:
        Log.w(TAG, "Warning : touch event was ignored. Action=" + action + " Target=" + targetTag);
    }
    return true;
  }

  private static Gesture started(int mode, MotionEvent ev) {
    switch (mode) {
      case NativeViews.TOUCHES_PAGE_ONLY:
        return Gesture.GPUI;
      case NativeViews.TOUCHES_VIEW_ONLY:
        return Gesture.VIEW;
      default:
        // TOUCHES_SHARED_WITH_PAGE and what it keeps. GPUI competes for touches; a mouse would click behind the view.
        return ev.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE ? Gesture.VIEW : Gesture.SHARED;
    }
  }

  /**
   * GPUI's turn at an event of a shared gesture, after the view's: the innermost is asked first. The
   * loser's touches are cancelled, all of them: to a View they are one gesture.
   */
  private void compete(MotionEvent ev) {
    switch (gesture) {
      case SHARED:
        if (contest.dispatch(ev, targetTag)) {
          gesture = Gesture.GPUI;
          MotionEvent cancel = cancelled(ev);
          nativeViews.dispatchTouchEvent(targetTag, cancel);
          cancel.recycle();
        }
        break;
      case HELD:
        gesture = Gesture.VIEW;
        MotionEvent cancel = cancelled(ev);
        contest.dispatch(cancel, targetTag);
        cancel.recycle();
        break;
      case GPUI:
      case VIEW:
        break;
    }
  }

  private static MotionEvent cancelled(MotionEvent ev) {
    MotionEvent cancel = MotionEvent.obtain(ev);
    cancel.setAction(MotionEvent.ACTION_CANCEL);
    return cancel;
  }

  /**
   * Gives a mouse's hover to the native view it is over too. A view shows it, and a web page learns from
   * it what a wheel would scroll.
   */
  void handleHoverEvent(MotionEvent ev) {
    int action = ev.getActionMasked();
    if (action != MotionEvent.ACTION_HOVER_ENTER
        && action != MotionEvent.ACTION_HOVER_MOVE
        && action != MotionEvent.ACTION_HOVER_EXIT) {
      return;
    }
    int over =
        action == MotionEvent.ACTION_HOVER_EXIT ? -1 : hitTest.nativeViewAt(ev.getX(), ev.getY());
    if (nativeViews.touches(over) == NativeViews.TOUCHES_PAGE_ONLY) {
      over = -1;
    }
    if (over == hoveredTag) {
      nativeViews.dispatchGenericMotionEvent(over, ev);
      return;
    }
    sendHover(hoveredTag, ev, MotionEvent.ACTION_HOVER_EXIT);
    hoveredTag = over;
    sendHover(over, ev, MotionEvent.ACTION_HOVER_ENTER);
  }

  private void sendHover(int tag, MotionEvent ev, int action) {
    MotionEvent hover = MotionEvent.obtain(ev);
    hover.setAction(action);
    nativeViews.dispatchGenericMotionEvent(tag, hover);
    hover.recycle();
  }

  /**
   * Gives a wheel turn to the native view that has the scroll it is part of, if one has. Asked again
   * after GPUI had it: one that moved nothing there is the view's after all.
   */
  boolean handleGenericMotionEvent(MotionEvent ev) {
    if (ev.getActionMasked() != MotionEvent.ACTION_SCROLL) {
      return false;
    }
    int owner =
        scrollOwner.nativeViewHavingScroll(
            ev.getX(),
            ev.getY(),
            // Android's scrollers go right by a positive one.
            -ev.getAxisValue(MotionEvent.AXIS_HSCROLL),
            ev.getAxisValue(MotionEvent.AXIS_VSCROLL));
    if (owner == -1) {
      return false;
    }
    nativeViews.dispatchGenericMotionEvent(owner, ev);
    return true;
  }
}
