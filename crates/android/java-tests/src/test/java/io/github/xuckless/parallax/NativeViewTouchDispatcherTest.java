// Parallax's own test (not ported). See docs/android-tests.md and docs/native-view-android.md.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertEquals;
import static org.mockito.Mockito.mock;

import android.content.Context;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.View;
import androidx.test.core.app.ApplicationProvider;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.annotation.Config;

/**
 * NativeViewTouchDispatcher (React Native's JSTouchDispatcher, ported) with NativeViews: a gesture
 * goes to the native view GPUI's hit test found on its touch down, every event offset into the
 * view's coordinates, until its up or cancel, if the view takes touches; GPUI gets none of them but
 * what it competes for (the Contest). Wheel turns follow the same modes. One row per rule.
 */
@Config(shadows = {ShadowParallaxSurfaceView.class})
@RunWith(AndroidJUnit4.class)
public class NativeViewTouchDispatcherTest {
  private static final int HANDLE = 7;

  /** The view, laid out at (100, 50), 300 × 200, by NativeViews.place. */
  private static final int LEFT = 100;

  private static final int TOP = 50;

  private final Context ctx = ApplicationProvider.getApplicationContext();

  /** A view that records what reaches it: "action x y". */
  private static final class RecordingView extends View {
    final List<String> events = new ArrayList<>();

    RecordingView(Context context) {
      super(context);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
      return dispatchTouchEvent(event);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
      events.add(
          MotionEvent.actionToString(event.getActionMasked())
              + " "
              + (int) event.getX()
              + " "
              + (int) event.getY());
      return true;
    }
  }

  /** {action, x, y} in GPUI view pixels; the hit test finds the view inside its bounds. */
  private static int[] at(int action, int x, int y) {
    return new int[] {action, x, y};
  }

  /** One finger's event, or the second finger's with both at (x, y). */
  private static MotionEvent motion(long time, int action, int x, int y) {
    boolean second =
        action == MotionEvent.ACTION_POINTER_DOWN || action == MotionEvent.ACTION_POINTER_UP;
    if (!second) {
      return MotionEvent.obtain(time, time, action, x, y, 0);
    }
    MotionEvent.PointerProperties[] properties = new MotionEvent.PointerProperties[2];
    MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[2];
    for (int i = 0; i < 2; i++) {
      properties[i] = new MotionEvent.PointerProperties();
      properties[i].id = i;
      coords[i] = new MotionEvent.PointerCoords();
      coords[i].x = x;
      coords[i].y = y;
    }
    int indexed = action | (1 << MotionEvent.ACTION_POINTER_INDEX_SHIFT);
    return MotionEvent.obtain(
        time, time, indexed, 2, properties, coords, 0, 0, 1, 1, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
  }

  /** A dispatcher over a NativeViews holding `view` at (LEFT, TOP) with touch mode `mode`. */
  private NativeViewTouchDispatcher dispatcher(RecordingView view, int mode) {
    ParallaxSurfaceView surfaceView = new ParallaxSurfaceView(ctx, 0, mock(PlatformPlugin.class));
    NativeViews nativeViews = surfaceView.nativeViews;
    nativeViews.attach(HANDLE, view);
    nativeViews.place(0, new int[0], new int[] {HANDLE, 1, LEFT, TOP, 300, 200, -1, 0, 0, 300, 200, mode, 0, 0});
    nativeViews.underlay.measure(
        View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY),
        View.MeasureSpec.makeMeasureSpec(2400, View.MeasureSpec.EXACTLY));
    nativeViews.underlay.layout(0, 0, 1080, 2400);
    return new NativeViewTouchDispatcher(
        (x, y) -> x >= LEFT && x < LEFT + 300 && y >= TOP && y < TOP + 200 ? HANDLE : -1,
        nativeViews,
        (event, nativeView) -> false,
        (x, y, deltaX, deltaY) ->
            mode != NativeViews.TOUCHES_PAGE_ONLY && x >= LEFT && y >= TOP ? HANDLE : -1);
  }

  @Test
  public void gesturesGoToTheViewTheirDownLandedOn() {
    final int down = MotionEvent.ACTION_DOWN;
    final int move = MotionEvent.ACTION_MOVE;
    final int up = MotionEvent.ACTION_UP;
    final int cancel = MotionEvent.ACTION_CANCEL;
    final int pointerDown = MotionEvent.ACTION_POINTER_DOWN;
    final int pointerUp = MotionEvent.ACTION_POINTER_UP;
    final int shared = NativeViews.TOUCHES_SHARED_WITH_PAGE;
    final int page = NativeViews.TOUCHES_PAGE_ONLY;
    final int exclusive = NativeViews.TOUCHES_VIEW_ONLY;
    // {name, touch mode, events, what the view gets, how many of the events GPUI gets}
    Object[][] rows = {
      {
        "a gesture on the view reaches it, offset into its coordinates",
        shared,
        new int[][] {at(down, 150, 80), at(move, 160, 90), at(up, 160, 90)},
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE 60 40", "ACTION_UP 60 40"},
        0,
      },
      {
        "a gesture that starts off the view stays GPUI's, even over the view",
        shared,
        new int[][] {at(down, 10, 10), at(move, 150, 80), at(up, 150, 80)},
        new String[] {},
        3,
      },
      {
        "a gesture keeps its view after leaving it",
        shared,
        new int[][] {at(down, 150, 80), at(move, 10, 10), at(up, 10, 10)},
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE -90 -40", "ACTION_UP -90 -40"},
        0,
      },
      {
        "a cancel ends the gesture",
        shared,
        new int[][] {at(down, 150, 80), at(cancel, 150, 80), at(move, 160, 90)},
        new String[] {"ACTION_DOWN 50 30", "ACTION_CANCEL 50 30"},
        1,
      },
      {
        "a second finger goes with the gesture",
        shared,
        new int[][] {
          at(down, 150, 80), at(pointerDown, 150, 80), at(pointerUp, 150, 80), at(up, 150, 80)
        },
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_POINTER_DOWN(0) 50 30", "ACTION_POINTER_UP(0) 50 30",
          "ACTION_UP 50 30"
        },
        0,
      },
      {
        "a view whose touches are GPUI's gets none",
        page,
        new int[][] {at(down, 150, 80), at(move, 160, 90), at(up, 160, 90)},
        new String[] {},
        3,
      },
      {
        "an exclusive view's gesture is its alone (no double scroll in a GPUI scroller)",
        exclusive,
        new int[][] {at(down, 150, 80), at(move, 160, 90), at(up, 160, 90)},
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE 60 40", "ACTION_UP 60 40"},
        0,
      },
      {
        "a gesture off an exclusive view stays GPUI's",
        exclusive,
        new int[][] {at(down, 10, 10), at(move, 150, 80), at(up, 150, 80)},
        new String[] {},
        3,
      },
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      RecordingView view = new RecordingView(ctx);
      NativeViewTouchDispatcher dispatcher = dispatcher(view, (int) row[1]);
      long time = SystemClock.uptimeMillis();
      int gpui = 0;
      for (int[] event : (int[][]) row[2]) {
        MotionEvent motion = motion(time, event[0], event[1], event[2]);
        gpui += dispatcher.handleTouchEvent(motion) ? 0 : 1;
        motion.recycle();
      }
      assertEquals(name, Arrays.asList((String[]) row[3]), view.events);
      assertEquals(name + ": events GPUI gets", (int) row[4], gpui);
    }
  }

  @Test
  public void wheelTurnsFollowTheTouchMode() {
    // {name, touch mode, x, y, what the view gets, whether GPUI gets it}
    Object[][] rows = {
      {"page: GPUI's", NativeViews.TOUCHES_PAGE_ONLY, 150, 80, new String[] {}, true},
      {
        "shared, along an axis the view keeps: the view's",
        NativeViews.TOUCHES_SHARED_WITH_PAGE | NativeViews.KEEPS_HORIZONTAL_DRAGS,
        150,
        80,
        new String[] {"ACTION_SCROLL 50 30"},
        false
      },
      {
        "exclusive: the view's alone",
        NativeViews.TOUCHES_VIEW_ONLY,
        150,
        80,
        new String[] {"ACTION_SCROLL 50 30"},
        false
      },
      {"off the view: GPUI's", NativeViews.TOUCHES_VIEW_ONLY, 10, 10, new String[] {}, true},
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      RecordingView view = new RecordingView(ctx);
      NativeViewTouchDispatcher dispatcher = dispatcher(view, (int) row[1]);
      long time = SystemClock.uptimeMillis();
      MotionEvent wheel =
          MotionEvent.obtain(time, time, MotionEvent.ACTION_SCROLL, (int) row[2], (int) row[3], 0);
      boolean gpui = !dispatcher.handleGenericMotionEvent(wheel);
      wheel.recycle();
      assertEquals(name, Arrays.asList((String[]) row[4]), view.events);
      assertEquals(name + ": GPUI gets it", row[5], gpui);
    }
  }

  private static final int HANDLE_2 = 8;

  /** The second view, laid out at (500, 50), 300 × 200. */
  private static final int LEFT_2 = 500;

  /**
   * An event of several fingers, each {id, x, y} in the order they came: `action` happens to the finger at
   * `index`, with `flags` (FLAG_CANCELED for a palm Android rejected).
   */
  private static MotionEvent fingers(long time, int action, int index, int flags, int[]... fingers) {
    MotionEvent.PointerProperties[] properties = new MotionEvent.PointerProperties[fingers.length];
    MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[fingers.length];
    for (int i = 0; i < fingers.length; i++) {
      properties[i] = new MotionEvent.PointerProperties();
      properties[i].id = fingers[i][0];
      coords[i] = new MotionEvent.PointerCoords();
      coords[i].x = fingers[i][1];
      coords[i].y = fingers[i][2];
    }
    boolean pointer =
        action == MotionEvent.ACTION_POINTER_DOWN || action == MotionEvent.ACTION_POINTER_UP;
    int indexed = pointer ? action | (index << MotionEvent.ACTION_POINTER_INDEX_SHIFT) : action;
    return MotionEvent.obtain(
        time, time, indexed, fingers.length, properties, coords, 0, 0, 1, 1, 0, 0,
        InputDevice.SOURCE_TOUCHSCREEN, flags);
  }

  /** {action, index, flags, fingers}. */
  private static Object[] step(int action, int index, int flags, int[]... fingers) {
    return new Object[] {action, index, flags, fingers};
  }

  /** A dispatcher over two views side by side, both sharing touches with GPUI. GPUI never wins. */
  private NativeViewTouchDispatcher twoViews(
      RecordingView first, RecordingView second, Set<String> gpui) {
    ParallaxSurfaceView surfaceView = new ParallaxSurfaceView(ctx, 0, mock(PlatformPlugin.class));
    NativeViews nativeViews = surfaceView.nativeViews;
    nativeViews.attach(HANDLE, first);
    nativeViews.attach(HANDLE_2, second);
    int shared = NativeViews.TOUCHES_SHARED_WITH_PAGE;
    nativeViews.place(
        0,
        new int[0],
        new int[] {
          HANDLE, 1, LEFT, TOP, 300, 200, -1, 0, 0, 300, 200, shared, 0, 0,
          HANDLE_2, 1, LEFT_2, TOP, 300, 200, -1, 0, 0, 300, 200, shared, 0, 0
        });
    nativeViews.underlay.measure(
        View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY),
        View.MeasureSpec.makeMeasureSpec(2400, View.MeasureSpec.EXACTLY));
    nativeViews.underlay.layout(0, 0, 1080, 2400);
    return new NativeViewTouchDispatcher(
        (x, y) ->
            y < TOP || y >= TOP + 200
                ? -1
                : x >= LEFT && x < LEFT + 300 ? HANDLE : x >= LEFT_2 && x < LEFT_2 + 300 ? HANDLE_2 : -1,
        nativeViews,
        (event, nativeView) -> {
          List<Integer> ids = new ArrayList<>();
          for (int i = 0; i < event.getPointerCount(); i++) {
            ids.add(event.getPointerId(i));
          }
          gpui.add(nativeView + ":" + ids);
          return false;
        },
        (x, y, deltaX, deltaY) -> -1);
  }

  /**
   * Several fingers at once on two views and the page (patch 0213's rule: a gesture per view, a view gets
   * only its own fingers, whatever order they lift in): what each view gets, and which fingers GPUI gets
   * per target. One row per case.
   */
  @Test
  public void severalFingersGoToTheirOwnViews() {
    final int down = MotionEvent.ACTION_DOWN;
    final int move = MotionEvent.ACTION_MOVE;
    final int up = MotionEvent.ACTION_UP;
    final int cancel = MotionEvent.ACTION_CANCEL;
    final int pointerDown = MotionEvent.ACTION_POINTER_DOWN;
    final int pointerUp = MotionEvent.ACTION_POINTER_UP;
    final int palm = MotionEvent.FLAG_CANCELED;
    // The fingers: 0 on the first view (local 50, 30), 1 on the second (local 50, 30), 2 on the page.
    int[] f0 = {0, 150, 80};
    int[] f1 = {1, 550, 80};
    int[] f2 = {2, 900, 500};
    int[] f0m = {0, 160, 90};
    int[] f1m = {1, 560, 90};
    int[] f2m = {2, 910, 510};
    int[] f0again = {0, 560, 100};
    int[] page = {0, 900, 500};
    // {name, steps, what the first view gets, what the second gets, what GPUI gets as target:fingers}
    Object[][] rows = {
      {
        "three fingers, lifted first to last",
        new Object[][] {
          step(down, 0, 0, f0),
          step(pointerDown, 1, 0, f0, f1),
          step(pointerDown, 2, 0, f0, f1, f2),
          step(move, 0, 0, f0m, f1m, f2m),
          step(pointerUp, 0, 0, f0m, f1m, f2m),
          step(pointerUp, 0, 0, f1m, f2m),
          step(up, 0, 0, f2m),
        },
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 60 40",
          "ACTION_UP 60 40"
        },
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 60 40", "ACTION_MOVE 60 40",
          "ACTION_UP 60 40"
        },
        new String[] {"7:[0]", "8:[1]", "-1:[2]"},
      },
      {
        "three fingers, lifted last to first",
        new Object[][] {
          step(down, 0, 0, f0),
          step(pointerDown, 1, 0, f0, f1),
          step(pointerDown, 2, 0, f0, f1, f2),
          step(move, 0, 0, f0m, f1m, f2m),
          step(pointerUp, 2, 0, f0m, f1m, f2m),
          step(pointerUp, 1, 0, f0m, f1m),
          step(up, 0, 0, f0m),
        },
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 60 40",
          "ACTION_MOVE 60 40", "ACTION_MOVE 60 40", "ACTION_UP 60 40"
        },
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 60 40", "ACTION_MOVE 60 40",
          "ACTION_UP 60 40"
        },
        new String[] {"7:[0]", "8:[1]", "-1:[2]"},
      },
      {
        "a finger's id lands again on the other view while that one is down",
        new Object[][] {
          step(down, 0, 0, f0),
          step(pointerDown, 1, 0, f0, f1),
          step(pointerUp, 0, 0, f0, f1),
          step(pointerDown, 1, 0, f1, f0again),
          step(move, 0, 0, f1m, f0again),
          step(up, 0, 0, f1m),
        },
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_UP 50 30"},
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_POINTER_DOWN(0) 50 30",
          "ACTION_MOVE 60 40", "ACTION_UP 60 40"
        },
        new String[] {"7:[0]", "8:[1]", "8:[1, 0]"},
      },
      {
        "a rejected palm cancels its view and not the other",
        new Object[][] {
          step(down, 0, 0, f0),
          step(pointerDown, 1, 0, f0, f1),
          step(pointerUp, 1, palm, f0, f1),
          step(move, 0, 0, f0m),
          step(up, 0, 0, f0m),
        },
        new String[] {
          "ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 60 40",
          "ACTION_UP 60 40"
        },
        new String[] {"ACTION_DOWN 50 30", "ACTION_CANCEL 50 30"},
        new String[] {"7:[0]", "8:[1]"},
      },
      {
        "a full cancel ends every view's gesture, and nothing after it reaches them",
        new Object[][] {
          step(down, 0, 0, f0),
          step(pointerDown, 1, 0, f0, f1),
          step(pointerDown, 2, 0, f0, f1, f2),
          step(cancel, 0, 0, f0m, f1m, f2m),
          step(move, 0, 0, f0, f1, f2),
        },
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_MOVE 50 30", "ACTION_CANCEL 60 40"},
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_CANCEL 60 40"},
        new String[] {"7:[0]", "8:[1]", "-1:[2]"},
      },
      {
        "a lost end: the next first finger cancels what was left, whole",
        new Object[][] {
          step(down, 0, 0, f0),
          step(pointerDown, 1, 0, f0, f1),
          step(down, 0, 0, page),
          step(move, 0, 0, page),
        },
        // The synthesized cancel has no position, so a view sees it at its own origin.
        new String[] {"ACTION_DOWN 50 30", "ACTION_MOVE 50 30", "ACTION_CANCEL -100 -50"},
        new String[] {"ACTION_DOWN 50 30", "ACTION_CANCEL -500 -50"},
        new String[] {"7:[0]", "8:[1]"},
      },
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      RecordingView first = new RecordingView(ctx);
      RecordingView second = new RecordingView(ctx);
      Set<String> gpui = new LinkedHashSet<>();
      NativeViewTouchDispatcher dispatcher = twoViews(first, second, gpui);
      long time = SystemClock.uptimeMillis();
      for (Object[] step : (Object[][]) row[1]) {
        MotionEvent event = fingers(time, (int) step[0], (int) step[1], (int) step[2], (int[][]) step[3]);
        dispatcher.handleTouchEvent(event);
        event.recycle();
      }
      assertEquals(name + ": the first view", Arrays.asList((String[]) row[2]), first.events);
      assertEquals(name + ": the second view", Arrays.asList((String[]) row[3]), second.events);
      assertEquals(name + ": GPUI", new LinkedHashSet<>(Arrays.asList((String[]) row[4])), gpui);
    }
  }
}
