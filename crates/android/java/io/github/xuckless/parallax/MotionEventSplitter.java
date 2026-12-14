// Ported from platform/frameworks/base core/java/android/view/MotionEvent.java (`split`) @ android-14.0.0_r1
// (299fe6f5d6fc6f1af7c3411dcf4e5efdf7217368). Copyright (C) 2007 The Android Open Source Project. Apache-2.0, see
// third_party/android-frameworks-base/LICENSE.
//
// `split` is hidden, so this is it over the public API: times in milliseconds, and no display id, classification or
// cursor position, which `obtain` does not take. The pointers are a list of ids instead of bits.
package io.github.xuckless.parallax;

import android.view.MotionEvent;
import android.view.MotionEvent.PointerCoords;
import android.view.MotionEvent.PointerProperties;
import java.util.List;

/** Gives each of several views touched at once the pointers that are its own, as a ViewGroup does. */
final class MotionEventSplitter {
  private MotionEventSplitter() {}

  /**
   * Splits a motion event such that it includes only a subset of pointer ids.
   *
   * @return null when it has none of them. The caller recycles it.
   */
  static MotionEvent split(MotionEvent event, List<Integer> pointerIds) {
    final int oldPointerCount = event.getPointerCount();
    final PointerProperties[] pp = new PointerProperties[oldPointerCount];
    final int[] map = new int[oldPointerCount];
    final int oldActionMasked = event.getActionMasked();
    final int oldActionPointerIndex = event.getActionIndex();
    int newActionPointerIndex = -1;
    int newPointerCount = 0;
    for (int i = 0; i < oldPointerCount; i++) {
      if (pointerIds.contains(event.getPointerId(i))) {
        pp[newPointerCount] = new PointerProperties();
        event.getPointerProperties(i, pp[newPointerCount]);
        if (i == oldActionPointerIndex) {
          newActionPointerIndex = newPointerCount;
        }
        map[newPointerCount] = i;
        newPointerCount += 1;
      }
    }
    if (newPointerCount == 0) {
      return null;
    }
    if (newPointerCount == oldPointerCount) {
      return MotionEvent.obtain(event);
    }

    final int newAction;
    if (oldActionMasked == MotionEvent.ACTION_POINTER_DOWN
        || oldActionMasked == MotionEvent.ACTION_POINTER_UP) {
      if (newActionPointerIndex < 0) {
        // An unrelated pointer changed.
        newAction = MotionEvent.ACTION_MOVE;
      } else if (newPointerCount == 1) {
        // The first/last pointer went down/up.
        newAction =
            oldActionMasked == MotionEvent.ACTION_POINTER_DOWN
                ? MotionEvent.ACTION_DOWN
                : (event.getFlags() & MotionEvent.FLAG_CANCELED) == 0
                    ? MotionEvent.ACTION_UP
                    : MotionEvent.ACTION_CANCEL;
      } else {
        // A secondary pointer went down/up.
        newAction =
            oldActionMasked | (newActionPointerIndex << MotionEvent.ACTION_POINTER_INDEX_SHIFT);
      }
    } else {
      // Simple up/down/cancel/move or other motion action.
      newAction = event.getAction();
    }

    MotionEvent part = null;
    final int historySize = event.getHistorySize();
    for (int h = 0; h <= historySize; h++) {
      final PointerCoords[] pc = new PointerCoords[newPointerCount];
      for (int i = 0; i < newPointerCount; i++) {
        pc[i] = new PointerCoords();
        if (h == historySize) {
          event.getPointerCoords(map[i], pc[i]);
        } else {
          event.getHistoricalPointerCoords(map[i], h, pc[i]);
        }
      }
      final long eventTime =
          h == historySize ? event.getEventTime() : event.getHistoricalEventTime(h);
      if (h == 0) {
        part =
            MotionEvent.obtain(
                event.getDownTime(),
                eventTime,
                newAction,
                newPointerCount,
                pp,
                pc,
                event.getMetaState(),
                event.getButtonState(),
                event.getXPrecision(),
                event.getYPrecision(),
                event.getDeviceId(),
                event.getEdgeFlags(),
                event.getSource(),
                event.getFlags());
      } else {
        part.addBatch(eventTime, pc, event.getMetaState());
      }
    }
    return part;
  }
}
