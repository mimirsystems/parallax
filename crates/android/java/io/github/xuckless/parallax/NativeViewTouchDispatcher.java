// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/JSTouchDispatcher.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea), Kotlin to Java. Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// Kept: handleTouchEvent's gesture tracking (the target is found as a pointer goes down and keeps its
// events until it is up or cancelled). The target is a native view's handle, found by GPUI's hit
// test, and each event goes to the view itself, offset into its coordinates
// (NativeViews.dispatchTouchEvent, Flutter's translateMotionEvent), not to JS.
// Changed: one gesture per target instead of one for the window, as a ViewGroup's touch targets
// (MotionEventSplitter).
// Parallax's own (not in RN): the view's touch mode (NativeViews.touches) decides at the down
// whether the gesture goes to it and whether GPUI gets it too; handleHoverEvent sends a mouse's hovers,
// handleGenericMotionEvent wheel turns. Who wins a touch the view shares with GPUI, or has a wheel's scroll, is decided by GPUI's core
// (patches 0186 and 0197), not here: docs/native-view-android.md.
package io.github.xuckless.parallax;

import android.os.SystemClock;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.MotionEvent.PointerCoords;
import android.view.MotionEvent.PointerProperties;
import java.util.ArrayList;
import java.util.List;

/**
 * Forwards touch gestures that start on a native view which takes them (GPUI's hit test says the
 * view is topmost there, no GPUI element over it) to that Android View; GPUI gets the same events
 * too, none of them, or competes for them, as the view's touch mode says. ParallaxSurfaceView calls
 * {@link #handleTouchEvent} for every touch, before GPUI's own processor.
 */
final class NativeViewTouchDispatcher {
  /** The target of a gesture on no view that takes touches. */
  private static final int PAGE = -1;

  /** GPUI's answer for a touch down: the handle of the native view topmost there, or -1. */
  interface HitTest {
    int nativeViewAt(float x, float y);
  }

  /**
   * Gives GPUI an event of the pointers that went down on view `nativeView`, or on none (-1). Returns
   * whether GPUI has won a touch of it.
   */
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
   * Whose a gesture is. Mirrors gpui core's `Contest` (patches 0186 and 0210): SHARED is Open, VIEW is
   * View, GPUI is Window; HELD is a SHARED gesture the view asked to keep before GPUI hears. One gesture has one
   * owner, however many pointers join it: core decides that, not this class. Change a state here only with
   * `Contest` in the fork.
   */
  private enum Owner {
    /** GPUI's: the page's gesture, or one GPUI won. */
    GPUI,
    /** The view's, while GPUI competes for it (TOUCHES_SHARED_WITH_PAGE). */
    SHARED,
    /** The view's: it asked to keep a SHARED one, and GPUI has yet to hear so. */
    HELD,
    /** The view's alone, to its end. */
    VIEW,
  }

  /** The pointers that went down on one target, from the first to the last of them. */
  private static final class Gesture {
    /** The native view (RN's targetTag), or PAGE. */
    final int target;

    Owner owner;

    final List<PointerProperties> pointers = new ArrayList<>();

    /** Its first pointer, where that one started and how far it has come. */
    final int first;

    final float startX;

    final float startY;

    float movedX;

    float movedY;

    Gesture(int target, Owner owner, int first, float startX, float startY) {
      this.target = target;
      this.owner = owner;
      this.first = first;
      this.startX = startX;
      this.startY = startY;
    }

    List<Integer> ids() {
      List<Integer> ids = new ArrayList<>();
      for (PointerProperties pointer : pointers) {
        ids.add(pointer.id);
      }
      return ids;
    }
  }

  /** Those under way: at most one per target. */
  private final List<Gesture> gestures = new ArrayList<>();

  /** The gesture whose view has an event now, or null. */
  private Gesture dispatching;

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
          // Android does not say which view asks. Between events it may be any that is touched.
          for (Gesture gesture : gestures) {
            if ((dispatching == null || dispatching == gesture)
                && gesture.owner == Owner.SHARED
                && !isScrollerAtItsEnd(gesture)) {
              gesture.owner = Owner.HELD;
            }
          }
        });
  }

  /**
   * Whether the drag is one the view's scrollers can't follow, though they can scroll the other way. A
   * scroller asks to keep every drag along its axis, at its end too, where the page around it goes on.
   */
  private boolean isScrollerAtItsEnd(Gesture gesture) {
    if (gesture.movedX == 0 && gesture.movedY == 0) {
      return false;
    }
    int towards = NativeViewScrollers.towards(gesture.movedX, gesture.movedY);
    int axis =
        towards == NativeViewScrollers.TOP || towards == NativeViewScrollers.BOTTOM
            ? NativeViews.KEEPS_VERTICAL_DRAGS
            : NativeViews.KEEPS_HORIZONTAL_DRAGS;
    int view = gesture.target;
    return (nativeViews.touches(view) & axis) == 0
        && !nativeViews.canScrollTowards(view, gesture.startX, gesture.startY, towards)
        && nativeViews.canScrollTowards(view, gesture.startX, gesture.startY, towards ^ 1);
  }

  /**
   * Gives each gesture its own pointers of `ev`: its view, and GPUI. Returns false when no view has any,
   * and GPUI still has to get it.
   */
  boolean handleTouchEvent(MotionEvent ev) {
    int action = ev.getActionMasked();
    if (action == MotionEvent.ACTION_DOWN) {
      cancelLeftOver();
    }
    if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
      addPointer(ev, ev.getActionIndex());
    }
    boolean onView = gestures.stream().anyMatch(gesture -> gesture.target != PAGE);
    if (onView) {
      // A copy: what hears the event may end the gestures, as a window that closes does.
      for (Gesture gesture : new ArrayList<>(gestures)) {
        MotionEvent part = MotionEventSplitter.split(ev, gesture.ids());
        if (part != null) {
          dispatch(gesture, part);
          part.recycle();
        }
      }
    }
    if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
      gestures.clear();
    } else if (action == MotionEvent.ACTION_POINTER_UP) {
      forget(ev.getPointerId(ev.getActionIndex()));
    }
    return onView;
  }

  private void forget(int pointerId) {
    for (Gesture gesture : gestures) {
      gesture.pointers.removeIf(pointer -> pointer.id == pointerId);
    }
    gestures.removeIf(gesture -> gesture.pointers.isEmpty());
  }

  /** A pointer went down: it joins the gesture on what it landed on, or starts one. */
  private void addPointer(MotionEvent ev, int index) {
    forget(ev.getPointerId(index));
    float x = ev.getX(index);
    float y = ev.getY(index);
    int over = hitTest.nativeViewAt(x, y);
    int mode = nativeViews.touches(over);
    int target = mode == NativeViews.TOUCHES_PAGE_ONLY ? PAGE : over;
    Gesture joined = null;
    for (Gesture gesture : gestures) {
      if (gesture.target == target) {
        joined = gesture;
      }
    }
    if (joined == null) {
      joined = new Gesture(target, started(mode, ev.getToolType(index)), ev.getPointerId(index), x, y);
      gestures.add(joined);
    }
    PointerProperties pointer = new PointerProperties();
    ev.getPointerProperties(index, pointer);
    joined.pointers.add(pointer);
  }

  /** The window's first pointer is down, so no other is: one still here lost its end. */
  private void cancelLeftOver() {
    for (Gesture gesture : gestures) {
      long now = SystemClock.uptimeMillis();
      int count = gesture.pointers.size();
      PointerCoords[] coords = new PointerCoords[count];
      for (int i = 0; i < count; i++) {
        coords[i] = new PointerCoords();
      }
      MotionEvent cancel =
          MotionEvent.obtain(
              now,
              now,
              MotionEvent.ACTION_CANCEL,
              count,
              gesture.pointers.toArray(new PointerProperties[0]),
              coords,
              /* metaState= */ 0,
              /* buttonState= */ 0,
              /* xPrecision= */ 1,
              /* yPrecision= */ 1,
              /* deviceId= */ 0,
              /* edgeFlags= */ 0,
              InputDevice.SOURCE_TOUCHSCREEN,
              /* flags= */ 0);
      dispatch(gesture, cancel);
      cancel.recycle();
    }
    gestures.clear();
  }

  private static Owner started(int mode, int toolType) {
    switch (mode) {
      case NativeViews.TOUCHES_PAGE_ONLY:
        return Owner.GPUI;
      case NativeViews.TOUCHES_VIEW_ONLY:
        return Owner.VIEW;
      default:
        // TOUCHES_SHARED_WITH_PAGE and what it keeps. GPUI competes for touches; a mouse would click behind the view.
        return toolType == MotionEvent.TOOL_TYPE_MOUSE ? Owner.VIEW : Owner.SHARED;
    }
  }

  /**
   * Gives an event of `gesture`'s pointers to who has it. GPUI's turn at a shared one is after the
   * view's: the innermost is asked first. The loser's touches are cancelled, all of them: to a View
   * they are one gesture.
   */
  private void dispatch(Gesture gesture, MotionEvent ev) {
    int first = ev.findPointerIndex(gesture.first);
    if (first != -1) {
      gesture.movedX = ev.getX(first) - gesture.startX;
      gesture.movedY = ev.getY(first) - gesture.startY;
    }
    if (gesture.owner != Owner.GPUI) {
      dispatching = gesture;
      nativeViews.dispatchTouchEvent(gesture.target, ev);
      dispatching = null;
    }
    switch (gesture.owner) {
      case GPUI:
        contest.dispatch(ev, gesture.target);
        break;
      case SHARED:
        if (contest.dispatch(ev, gesture.target)) {
          gesture.owner = Owner.GPUI;
          MotionEvent cancel = cancelled(ev);
          nativeViews.dispatchTouchEvent(gesture.target, cancel);
          cancel.recycle();
        }
        break;
      case HELD:
        gesture.owner = Owner.VIEW;
        MotionEvent cancel = cancelled(ev);
        contest.dispatch(cancel, gesture.target);
        cancel.recycle();
        break;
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
