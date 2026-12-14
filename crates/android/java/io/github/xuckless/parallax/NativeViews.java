// Parallax's own glue, but for focus, ported from flutter/flutter
// engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/mutatorsstack/FlutterMutatorView.java
// (setOnDescendantFocusChangeListener) and .../plugin/platform/PlatformViewsController2.java (the
// listener it sets) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Ledger: third_party/flutter/PORTED.md.
//
// Lifecycle lessons read from Flutter's
// engine/src/flutter/shell/platform/android/io/flutter/plugin/platform/PlatformViewsController2.java
// @ 3.50.1 as reference: views hidden with GONE, removed from their parent eagerly on dispose; SurfaceControls checked with isValid() and
// reparented when the host surface is recreated; transactions applied with the frame. Accessibility
// after Flutter's hybrid composition (AccessibilityBridge.java, PlatformViewsController2.java): a
// View starts hidden from accessibility and becomes important while GPUI's tree has its placeholder
// (docs/android-a11y.md#native-views). How it fits together: docs/native-view-android.md.
package io.github.xuckless.parallax;

import android.annotation.TargetApi;
import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.IBinder;
import android.util.Log;
import android.util.LongSparseArray;
import android.util.SparseArray;
import android.view.Display;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceControl;
import android.view.SurfaceControlViewHost;
import android.view.SurfaceView;
import android.view.TextureView;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.view.accessibility.AccessibilityManager;
import java.util.ArrayList;

/**
 * The app's native views of one Activity, shown below GPUI's view through
 * the holes GPUI cuts (parallax-android, crates/android/src/native_view.rs, decides where; this
 * class only acts). Main thread only.
 *
 * <p>Each view is {@link Hosted} one of three ways, picked by what the app passed: a {@link View}
 * laid out in {@link #underlay}, under GPUI's view, or in its scroll container's {@link
 * NativeViewGroup} ({@link ViewHosted}); a {@link
 * SurfaceControl} with a buffer (API 29+), made a child of GPUI's own surface under its buffer
 * ({@link ControlHosted}); or a View wrapped in {@link InSurface} (API 34+), drawn by a {@link
 * SurfaceControlViewHost} whose surface is placed like a SurfaceControl ({@link PackageHosted}).
 * While any view is attached GPUI's surface is translucent and above the window, so the window's
 * views show through its holes.
 */
final class NativeViews {
  private static final String TAG = "NativeViews";

  /** Ints per view in {@link #place}'s array; Placement::record in native_view_placement.rs. */
  static final int RECORD = 14;

  // Whose the touches that start on a view are: GPUI's NativeViewPointerInput, as native_view_placement.rs
  // `touches` packs it. GPUI's alone; the View's alone; the View's, while GPUI competes for them. The
  // drag axes a shared one keeps are bits beside it, which the touch dispatcher reads as a view asks
  // to keep a drag; GPUI's core knows them itself.
  static final int TOUCHES_PAGE_ONLY = 0;
  static final int TOUCHES_VIEW_ONLY = 1;
  static final int TOUCHES_SHARED_WITH_PAGE = 4;
  static final int KEEPS_HORIZONTAL_DRAGS = 1;
  static final int KEEPS_VERTICAL_DRAGS = 2;

  /** Where one view is: in GPUI surface pixels, or in its group's content. */
  static final class Placement {
    // Placement::record's second int.
    private static final int HIDDEN = 0;
    private static final int IN_GROUP = 2;

    final boolean shown;

    /** Whether `x` and `y` are in the content of group `group`. */
    final boolean grouped;

    final long group;
    final int x;
    final int y;
    final int width;
    final int height;

    /** Paint order among the views beside it, always negative: the higher, the later painted. */
    final int layer;

    /** The part of the view GPUI's content mask lets show, in the view's own pixels. */
    final Rect clip;

    /** TOUCHES_*, as its element painted it. */
    final int touches;

    Placement(int[] record, int i) {
      shown = record[i + 1] != HIDDEN;
      grouped = record[i + 1] == IN_GROUP;
      x = record[i + 2];
      y = record[i + 3];
      width = record[i + 4];
      height = record[i + 5];
      layer = record[i + 6];
      clip = new Rect(record[i + 7], record[i + 8], record[i + 9], record[i + 10]);
      touches = record[i + 11];
      group = groupId(record, i + 12);
    }

    /** `from`, which is in `group`, placed on GPUI's surface. */
    Placement(Placement from, NativeViewGroup group) {
      shown = from.shown;
      grouped = false;
      this.group = 0;
      x = from.x + group.x;
      y = from.y + group.y;
      width = from.width;
      height = from.height;
      layer = group.layer;
      clip = new Rect(group.viewport);
      clip.offset(-x, -y);
      if (!clip.intersect(from.clip)) {
        clip.setEmpty();
      }
      touches = from.touches;
    }

    /** Whether the clip leaves the whole view showing. */
    boolean unclipped() {
      return clip.left <= 0 && clip.top <= 0 && clip.right >= width && clip.bottom >= height;
    }
  }

  /** A group's id, which Rust sends as its low and high halves. */
  private static long groupId(int[] record, int i) {
    return (record[i] & 0xffffffffL) | ((long) record[i + 1] << 32);
  }

  /**
   * What one frame's placements collect: SurfaceControl changes that go with GPUI's next buffer,
   * and sizes that go to producers now (only apply() hands a size over, and the producer's next
   * buffer has it). Both made on first use: API 28 has no SurfaceControl.
   */
  final class Frame {
    private SurfaceControl.Transaction withFrame;
    private SurfaceControl.Transaction now;

    SurfaceControl.Transaction withFrame() {
      if (withFrame == null) {
        withFrame = new SurfaceControl.Transaction();
      }
      return withFrame;
    }

    SurfaceControl.Transaction now() {
      if (now == null) {
        now = new SurfaceControl.Transaction();
      }
      return now;
    }

    /** Sizes now; positions with GPUI's next buffer (API 34+) or at once (API 29-33). */
    void apply() {
      if (now != null) {
        now.apply();
      }
      if (withFrame != null) {
        applyWithFrame(withFrame);
      }
    }
  }

  /**
   * Applies `transaction` with GPUI's next buffer (API 34+) or at once (API 29-33). All that shows,
   * hides or moves to GPUI's surface a child of it goes this way: SurfaceFlinger keeps the order
   * only within a queue, and apply()'s is another than the buffers', so a child hidden by apply()
   * could be hidden after the frame that shows it, and stay so.
   */
  private void applyWithFrame(SurfaceControl.Transaction transaction) {
    SurfaceControl parent = surface == null ? null : surface.getSurfaceControl();
    // Without a surface there is no frame to wait for, and nothing in `transaction` that shows.
    if (Build.VERSION.SDK_INT >= 34 && parent != null && parent.isValid()) {
      surface.applyTransactionToFrame(transaction);
    } else {
      transaction.apply();
    }
  }

  /** How one attached view is shown. To host another kind, add an implementation and its row in {@link #attach}. */
  interface Hosted {
    /** The View touches, wheel turns and focus go to; null when it takes none from here. */
    View view();

    /** Whether it can be in its group's container; otherwise each frame that scrolls places it on GPUI's surface. */
    boolean ridesInGroup();

    void place(Placement placement, Frame frame);

    /** GPUI's surface is new (or first exists): a child surface moves to it, hidden. */
    void reparent(SurfaceControl.Transaction transaction);

    /** The Activity's configuration changed: for a view in a window of its own, which Android doesn't tell. */
    default void configurationChanged(Configuration configuration) {}

    void detach();
  }

  /** An ordinary View, in the underlay (in this vsync's traversal, a frame behind GPUI's) or in its group. */
  private final class ViewHosted implements Hosted {
    private final View view;

    ViewHosted(View view) {
      this.view = view;
      view.setVisibility(View.GONE);
      // As PlatformViewsController2.createFlutterPlatformView: not read until GPUI's tree places it
      // (setImportantForAccessibility below).
      view.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
      underlay.add(view);
    }

    @Override
    public View view() {
      return view;
    }

    @Override
    public boolean ridesInGroup() {
      Object says = view instanceof StaysInWindow ? view : view.getTag();
      return !(says instanceof StaysInWindow && ((StaysInWindow) says).staysInWindow());
    }

    @Override
    public void place(Placement placement, Frame frame) {
      if (placement.shown) {
        (placement.grouped ? container(placement.group, frame).slots : underlay)
            .place(view, placement);
      } else {
        // Where it is: its next place is likely in the same group.
        view.setVisibility(View.GONE);
      }
    }

    @Override
    public void reparent(SurfaceControl.Transaction transaction) {
      // In the window's own hierarchy, or in a group that moves with its surface.
    }

    @Override
    public void detach() {
      NativeViewSlots.remove(view);
    }
  }

  /** A SurfaceControl under GPUI's buffer, moved with GPUI's frame (API 34+). API 29+. */
  private final class ControlHosted implements Hosted {
    private final SurfaceControl control;

    /** Whether its buffer size follows the slot: the app's own buffer, not a view host's. */
    private final boolean sizesBuffer;

    ControlHosted(SurfaceControl control, boolean sizesBuffer) {
      this.control = control;
      this.sizesBuffer = sizesBuffer;
      applyWithFrame(reparented(new SurfaceControl.Transaction()));
    }

    @Override
    public View view() {
      return null;
    }

    @Override
    public boolean ridesInGroup() {
      // A surface of its own moves with GPUI's frame as it is.
      return false;
    }

    @Override
    public void place(Placement placement, Frame frame) {
      if (!control.isValid()) {
        return;
      }
      SurfaceControl.Transaction transaction = frame.withFrame();
      if (placement.shown) {
        if (sizesBuffer) {
          frame.now().setBufferSize(control, placement.width, placement.height);
        }
        transaction.setPosition(control, placement.x, placement.y);
        transaction.setLayer(control, placement.layer);
        // No crop before API 33 (setGeometry would scale a stale buffer): a clipped view shows
        // whole there.
        if (Build.VERSION.SDK_INT >= 33) {
          transaction.setCrop(control, placement.unclipped() ? null : placement.clip);
        }
      }
      transaction.setVisibility(control, placement.shown);
    }

    @Override
    public void reparent(SurfaceControl.Transaction transaction) {
      reparented(transaction);
    }

    /** Under GPUI's buffer (a negative layer among its surface's children), hidden. */
    private SurfaceControl.Transaction reparented(SurfaceControl.Transaction transaction) {
      SurfaceControl parent = surface.getSurfaceControl();
      if (parent == null || !parent.isValid() || !control.isValid()) {
        return transaction;
      }
      return transaction
          .reparent(control, parent)
          .setLayer(control, -1)
          .setVisibility(control, false);
    }

    @Override
    public void detach() {
      if (control.isValid()) {
        new SurfaceControl.Transaction().reparent(control, null).apply();
      }
    }
  }

  /**
   * A SurfaceControlViewHost of a class of the app's. R8 replaces a `new` of a class the minimum OS has not got by a
   * call, and leaves an allocation behind that is never constructed: this class's finalize throws on it, into the log.
   */
  @TargetApi(30)
  static final class ViewSurface extends SurfaceControlViewHost {
    ViewSurface(Context context, Display display, IBinder hostToken) {
      super(context, display, hostToken);
    }
  }

  /**
   * A View drawn by a SurfaceControlViewHost (API 34+: SurfacePackage.getSurfaceControl), its
   * surface placed like a SurfaceControl, so it moves in step with GPUI's frame. It is its own
   * window: its touches and focus are its own, not forwarded from here.
   */
  private final class PackageHosted implements Hosted {
    private final ViewSurface host;
    private final SurfaceControlViewHost.SurfacePackage embedded;
    private final ControlHosted control;
    private int width;
    private int height;

    PackageHosted(View view) {
      host =
          new ViewSurface(
              context(), surface.getDisplay(), surface.getHostToken());
      // A size before the first placement: setView lays the view out at once.
      host.setView(view, 1, 1);
      embedded = host.getSurfacePackage();
      control = new ControlHosted(embedded.getSurfaceControl(), /* sizesBuffer= */ false);
    }

    @Override
    public View view() {
      return null;
    }

    @Override
    public boolean ridesInGroup() {
      // A surface of its own moves with GPUI's frame as it is.
      return false;
    }

    @Override
    public void place(Placement placement, Frame frame) {
      if (placement.shown && (placement.width != width || placement.height != height)) {
        width = placement.width;
        height = placement.height;
        // Laid out in the host's next traversal: its buffer at the new size may come a frame
        // after the move (the underlay's background shows meanwhile).
        host.relayout(width, height);
      }
      control.place(placement, frame);
    }

    @Override
    public void reparent(SurfaceControl.Transaction transaction) {
      control.reparent(transaction);
    }

    @Override
    public void configurationChanged(Configuration configuration) {
      embedded.notifyConfigurationChanged(configuration);
    }

    @Override
    public void detach() {
      control.detach();
      host.release();
      embedded.release();
    }
  }

  /** The views' parent, the Activity's content view's first child: under GPUI's surface view. */
  final NativeViewSlots underlay;

  private final int activity;

  /** GPUI's view. */
  private final View view;

  /** {@link #view} with a surface of its own; null when GPUI draws into a texture of the window. */
  private final SurfaceView surface;

  private final TextInputPlugin textInputPlugin;

  /** Attached views by the handle Rust gave them. */
  private final SparseArray<Hosted> views = new SparseArray<>();

  /** Where each was last placed, by handle; absent before its first frame. */
  private final SparseArray<Placement> placements = new SparseArray<>();

  /** The scroll containers of the last frame, and those earlier ones whose views haven't all gone, by GPUI's id. */
  private final LongSparseArray<NativeViewGroup> groups = new LongSparseArray<>();

  /** Whether GPUI's surface is translucent and above the window from the start ({@link #READY}). */
  private final boolean ready;

  /** Whether GPUI's surface is translucent and above the window: while any view is attached. */
  private boolean translucent;

  /** The part of each view that had Android focus when it last left the view, by handle. */
  private final SparseArray<View> focusedBefore = new SparseArray<>();

  /** Gives the view GPUI focused its focus once a frame shows it, or null: a hidden View takes none. */
  private Runnable focusWhenShown;

  /** A view keeps the drag it is in; the touch dispatcher's. */
  private Runnable viewTakesDrag = () -> {};

  /** Wakes the delegate's parked Choreographer loop (Rust's frame waker calls {@link #wakeFrames});
   *  set by the delegate that built this. */
  Runnable frameWake;

  /** Rust's frame waker: GPUI wants a frame, so a parked loop posts its next vsync. Any thread. */
  public void wakeFrames() {
    Runnable wake = frameWake;
    if (wake != null) {
      wake.run();
    }
  }

  /**
   * The {@code <application>} {@code <meta-data>} that says native views will come: a first one
   * attached after the first frame recreates GPUI's surface, which blinks.
   */
  static final String READY = "io.github.xuckless.parallax.NATIVE_VIEWS";

  NativeViews(int activity, View view, SurfaceView surface, TextInputPlugin textInputPlugin) {
    this.activity = activity;
    this.view = view;
    this.surface = surface;
    this.textInputPlugin = textInputPlugin;
    Context context = view.getContext();
    ready = declaresReady(context);
    underlay =
        new NativeViewSlots(context, this::viewTookDrag, this::focusLeftView) {
          // Back is GPUI's back gesture, not a key for the focused view: it goes to GPUI's view
          // first even while a native view has focus. Unclaimed, KeyboardManager redispatches it on to the Activity.
          @Override
          public boolean dispatchKeyEvent(KeyEvent event) {
            if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
              return view.dispatchKeyEvent(event);
            }
            return super.dispatchKeyEvent(event);
          }
        };
    // Accessibility reads a View only in the Activity's own window, so a group leaves its surface
    // when a service starts; new groups follow what runs then. Listened to while the window is up:
    // the manager outlives it.
    AccessibilityManager accessibility = context.getSystemService(AccessibilityManager.class);
    AccessibilityManager.AccessibilityStateChangeListener rehost =
        enabled -> {
          if (enabled) {
            rehostGroups();
          }
        };
    Runnable tellGpui = this::tellGpuiFocus;
    ViewTreeObserver.OnGlobalFocusChangeListener refocus =
        (oldFocus, newFocus) -> {
          int left = containing(oldFocus);
          if (left != -1 && left != containing(newFocus)) {
            focusedBefore.put(left, oldFocus);
          }
          followFocus();
          // Later, as Flutter's channel: GPUI moves focus too, in the middle of its own update.
          view.removeCallbacks(tellGpui);
          view.post(tellGpui);
        };
    underlay.addOnAttachStateChangeListener(
        new View.OnAttachStateChangeListener() {
          @Override
          public void onViewAttachedToWindow(View underlay) {
            accessibility.addAccessibilityStateChangeListener(rehost);
            underlay.getViewTreeObserver().addOnGlobalFocusChangeListener(refocus);
            // A field of the page around an island may have focus already.
            view.post(tellGpui);
          }

          @Override
          public void onViewDetachedFromWindow(View underlay) {
            accessibility.removeAccessibilityStateChangeListener(rehost);
            // An island's page outlives it.
            underlay.getViewTreeObserver().removeOnGlobalFocusChangeListener(refocus);
          }
        });
    followViews();
  }

  private static boolean declaresReady(Context context) {
    try {
      Bundle declared =
          context
              .getPackageManager()
              .getApplicationInfo(context.getPackageName(), PackageManager.GET_META_DATA)
              .metaData;
      return declared != null && declared.getBoolean(READY);
    } catch (PackageManager.NameNotFoundException impossible) {
      // Its own package.
      return false;
    }
  }

  /** Whether a surface can be placed under GPUI's own (SurfacePackage.getSurfaceControl, API 34). */
  private boolean hostsSurfaces() {
    return Build.VERSION.SDK_INT >= 34
        && surface != null
        && surface.getDisplay() != null
        && surface.getHostToken() != null;
  }

  /**
   * What shows this Activity's dialogs, links and file prompts; Rust reads its modules
   * (crates/android/src/services.rs).
   */
  ParallaxActivityHost host() {
    return ParallaxActivityHost.of((Activity) context());
  }

  /**
   * Where GPUI's view is in the Activity's content view, in pixels from where a margin there counts
   * from. Beside its corner only for an island ({@link ParallaxNativeIslandView}).
   */
  int[] positionInContent() {
    View content = ((Activity) context()).findViewById(android.R.id.content);
    int[] at = new int[2];
    int[] from = new int[2];
    underlay.getLocationInWindow(at);
    content.getLocationInWindow(from);
    return new int[] {
      at[0] - from[0] - content.getPaddingLeft(), at[1] - from[1] - content.getPaddingTop()
    };
  }

  /** The Activity: the app builds its views with it (parallax_android::with_activity). */
  Context context() {
    return view.getContext();
  }

  /**
   * Adds the app's view, hidden until {@link #place} shows it. Returns false for an object no
   * {@link Hosted} takes. Rows in order: the first whose type and API level match hosts it.
   */
  boolean attach(int handle, Object source) {
    Hosted hosted;
    if (source instanceof InSurface
        && ((InSurface) source).view != null
        && ((InSurface) source).view.getParent() == null
        && hostsSurfaces()) {
      hosted = new PackageHosted(((InSurface) source).view);
    } else if (source instanceof InSurface
        && ((InSurface) source).view != null
        && ((InSurface) source).view.getParent() == null) {
      Log.w(TAG, "InSurface needs API 34 and GPUI's own surface: hosted as an ordinary View");
      hosted = new ViewHosted(((InSurface) source).view);
    } else if (source instanceof View && ((View) source).getParent() == null) {
      hosted = new ViewHosted((View) source);
    } else if (Build.VERSION.SDK_INT >= 29 && source instanceof SurfaceControl && surface != null) {
      hosted = new ControlHosted((SurfaceControl) source, /* sizesBuffer= */ true);
    } else {
      Log.e(TAG, "not a native view here: " + source);
      return false;
    }
    views.put(handle, hosted);
    // Not now: a surface format change recreates GPUI's surface, whose callbacks reach GPUI, which
    // is mid-update here (NativeView::new).
    view.post(this::followViews);
    return true;
  }

  /** Removes the view: the app's NativeView handle went. */
  void detach(int handle) {
    Hosted hosted = views.get(handle);
    views.remove(handle);
    placements.delete(handle);
    focusedBefore.delete(handle);
    if (hosted != null) {
      hosted.detach();
    }
    textInputPlugin.clearPlatformViewClient(handle);
    dropEmptyGroups();
    view.post(this::followViews);
  }

  /**
   * The Activity goes. Rust leaves the views to it, but one drawn in a surface of its own has a
   * window there, which Android keeps, and the Activity with it, until it is released.
   */
  void release() {
    while (views.size() > 0) {
      detach(views.keyAt(0));
    }
  }

  /**
   * One frame's placements. `groups` is every scroll container with views in the frame, {@link
   * NativeViewGroup#RECORD} ints each. `changed` is each view GPUI moved, {@link #RECORD} ints:
   * {handle, shown (0 no, 1 on the surface, 2 in a group), x, y, width, height, layer, clip left,
   * top, right, bottom, touches, group id (low, high)}; views it did not move are not listed.
   * `background` (ARGB, 0 for none) shows wherever a view has not caught up with its hole
   * (NativeView::set_background).
   */
  void place(int background, int[] groups, int[] changed) {
    underlay.setBackgroundColor(background);
    for (int i = 0; i < this.groups.size(); i++) {
      this.groups.valueAt(i).shown = false;
    }
    for (int i = 0; i + NativeViewGroup.RECORD <= groups.length; i += NativeViewGroup.RECORD) {
      long id = groupId(groups, i);
      NativeViewGroup group = this.groups.get(id);
      if (group == null) {
        group = new NativeViewGroup();
        this.groups.put(id, group);
      }
      group.place(groups, i);
    }
    SparseArray<Placement> moved = new SparseArray<>();
    // What is in a group but not in its container moves whenever the group does.
    for (int i = 0; i < placements.size(); i++) {
      Placement placement = placements.valueAt(i);
      if (placement.shown && placement.grouped && !views.valueAt(views.indexOfKey(placements.keyAt(i))).ridesInGroup()) {
        moved.put(placements.keyAt(i), placement);
      }
    }
    for (int i = 0; i + RECORD <= changed.length; i += RECORD) {
      if (views.get(changed[i]) != null) {
        moved.put(changed[i], new Placement(changed, i));
      }
    }
    place(moved);
    if (focusWhenShown != null) {
      // Later: GPUI is drawing.
      view.post(focusWhenShown);
    }
  }

  /** Places `moved` (by handle) and every group's container, in one frame. */
  private void place(SparseArray<Placement> moved) {
    Frame frame = new Frame();
    for (int i = 0; i < moved.size(); i++) {
      int handle = moved.keyAt(i);
      Placement placement = moved.valueAt(i);
      Hosted hosted = views.get(handle);
      placements.put(handle, placement);
      hosted.place(hosted.ridesInGroup() ? placement : onSurface(placement), frame);
    }
    dropEmptyGroups();
    for (int i = 0; i < groups.size(); i++) {
      NativeViewGroup group = groups.valueAt(i);
      if (group.container != null) {
        group.container.place(group, frame);
      }
    }
    frame.apply();
  }

  /** `placement` in GPUI surface pixels. */
  private Placement onSurface(Placement placement) {
    NativeViewGroup group = placement.grouped ? groups.get(placement.group) : null;
    return group == null ? placement : new Placement(placement, group);
  }

  /** The container of group `id`, which `frame` lists, made for its first View. */
  private NativeViewGroup.Container container(long id, Frame frame) {
    NativeViewGroup group = groups.get(id);
    if (group.container == null) {
      NativeViewSlots slots = new NativeViewSlots(context(), this::viewTookDrag, this::focusLeftView);
      boolean inSurface =
          hostsSurfaces() && !context().getSystemService(AccessibilityManager.class).isEnabled();
      group.container =
          inSurface
              ? new NativeViewGroup.InSurface(surface, slots, frame.withFrame())
              : new NativeViewGroup.InWindow(underlay, slots);
    }
    return group.container;
  }

  /** A group goes with its last view; one whose views are only hidden waits for them (a pool's next row). */
  private void dropEmptyGroups() {
    for (int i = groups.size() - 1; i >= 0; i--) {
      NativeViewGroup group = groups.valueAt(i);
      if (group.container != null && group.container.slots.getChildCount() == 0) {
        group.container.release();
        group.container = null;
      }
      if (group.container == null && !group.shown) {
        groups.removeAt(i);
      }
    }
  }

  /** Moves every grouped View into a container in the Activity's window: accessibility has come on. */
  private void rehostGroups() {
    ArrayList<NativeViewGroup.Container> left = new ArrayList<>();
    for (int i = 0; i < groups.size(); i++) {
      NativeViewGroup group = groups.valueAt(i);
      if (group.container != null) {
        left.add(group.container);
        group.container = null;
      }
    }
    SparseArray<Placement> moved = new SparseArray<>();
    for (int i = 0; i < views.size(); i++) {
      View view = views.valueAt(i).view();
      for (NativeViewGroup.Container container : left) {
        if (view != null && view.getParent() == container.slots) {
          // Out first: a hidden one is not placed below.
          underlay.add(view);
          moved.put(views.keyAt(i), placements.get(views.keyAt(i)));
        }
      }
    }
    place(moved);
    for (NativeViewGroup.Container container : left) {
      container.release();
    }
  }

  /**
   * GPUI's surface was recreated (a format change, back from the background): its SurfaceControl
   * is a new one, so child surfaces move to it, hidden until the next frame places them (Rust
   * forgets their placement with the old surface).
   */
  void surfaceCreated() {
    if (Build.VERSION.SDK_INT < 29) {
      return;
    }
    SurfaceControl.Transaction transaction = new SurfaceControl.Transaction();
    for (int i = 0; i < views.size(); i++) {
      views.valueAt(i).reparent(transaction);
    }
    for (int i = 0; i < groups.size(); i++) {
      if (groups.valueAt(i).container != null) {
        groups.valueAt(i).container.reparent(transaction);
      }
    }
    applyWithFrame(transaction);
  }

  /**
   * GPUI has drawn at its surface's new size. A SurfaceView says that size from inside the window's
   * layout, which has been at the underlay already, so what GPUI attached and placed is laid out
   * here: left to Android it costs the whole window a second pass, and a warning per view.
   */
  void surfaceChanged() {
    if (underlay.isInLayout()) {
      underlay.measure(
          View.MeasureSpec.makeMeasureSpec(underlay.getWidth(), View.MeasureSpec.EXACTLY),
          View.MeasureSpec.makeMeasureSpec(underlay.getHeight(), View.MeasureSpec.EXACTLY));
      underlay.layout(
          underlay.getLeft(), underlay.getTop(), underlay.getRight(), underlay.getBottom());
    }
  }

  /** The Activity's configuration changed (dark mode, font scale, density, locale): views in windows of their own follow. */
  void configurationChanged(Configuration configuration) {
    for (int i = 0; i < views.size(); i++) {
      views.valueAt(i).configurationChanged(configuration);
    }
    for (int i = 0; i < groups.size(); i++) {
      if (groups.valueAt(i).container != null) {
        groups.valueAt(i).container.configurationChanged(configuration);
      }
    }
  }

  /**
   * The View accessibility reads in view `handle`'s placeholder's place: null for a SurfaceControl
   * or an InSurface View, which only a graft makes readable.
   */
  View a11yView(int handle) {
    return target(handle);
  }

  /**
   * View `handle`'s View.IMPORTANT_FOR_ACCESSIBILITY_*: AUTO while GPUI's tree has its placeholder,
   * NO_HIDE_DESCENDANTS otherwise (AccessibilityBridge.updateSemantics, removeSemanticsNode).
   */
  void setImportantForAccessibility(int handle, int mode) {
    View target = target(handle);
    if (target != null) {
      target.setImportantForAccessibility(mode);
    }
  }

  /** Whose touches starting on view `handle` (-1: none) are: TOUCHES_*. */
  int touches(int handle) {
    Placement placement = placements.get(handle);
    return placement == null ? TOUCHES_PAGE_ONLY : placement.touches;
  }

  /**
   * Whether what view `handle` shows at (x, y) on GPUI's surface can still scroll towards an edge
   * (NativeViewScrollers).
   */
  boolean canScrollTowards(int handle, float x, float y, int towards) {
    View target = target(handle);
    Placement placement = placements.get(handle);
    if (target == null || placement == null) {
      return false;
    }
    Placement onSurface = onSurface(placement);
    return NativeViewScrollers.canScroll(
        target, towards, Math.round(x) - onSurface.x, Math.round(y) - onSurface.y);
  }

  /** Runs `viewTakesDrag` when a view asks to keep the drag it is in. */
  void onViewTakesDrag(Runnable viewTakesDrag) {
    this.viewTakesDrag = viewTakesDrag;
  }

  private void viewTookDrag() {
    viewTakesDrag.run();
  }

  /**
   * GPUI focused view `handle`'s focus handle, or nothing of a view (-1): Android focus (keys,
   * Back, the IME) follows. `direction` is View.FOCUS_FORWARD at the view's first part,
   * FOCUS_BACKWARD at its last, or 0 at the one that had it before. Returns false if nothing in the
   * view takes focus, as in one without a View of its own: it is GPUI's view's then.
   */
  boolean focus(int handle, int direction) {
    focusWhenShown = null;
    View target = target(handle);
    if (target != null && target.getVisibility() != View.VISIBLE) {
      focusWhenShown =
          () -> {
            if (target.getVisibility() == View.VISIBLE) {
              focus(handle, direction);
            }
          };
      return true;
    }
    if (target != null) {
      View before = focusedBefore.get(handle);
      boolean took =
          direction != 0
              ? target.requestFocus(direction)
              // One that has it keeps it where it is: asking again moves it to the first field.
              : target.hasFocus()
                  || (containing(before) == handle && before.requestFocus())
                  || target.requestFocus();
      if (took) {
        return true;
      }
    }
    view.requestFocus();
    return target == null && handle == -1;
  }

  /** The view that has Android focus, or a descendant of it has, or -1. */
  private int focused() {
    return containing(underlay.getRootView().findFocus());
  }

  /** The native view that `part` is, or is in, or -1. */
  private int containing(View part) {
    for (View at = part; at != null; ) {
      for (int i = 0; i < views.size(); i++) {
        if (views.valueAt(i).view() == at) {
          return views.keyAt(i);
        }
      }
      at = at.getParent() instanceof View ? (View) at.getParent() : null;
    }
    return -1;
  }

  /** Later, as Flutter's channel: Android is moving focus, and GPUI answers by moving it too. */
  private void focusLeftView(View left, boolean pastLastPart) {
    int handle = containing(left);
    view.post(() -> ParallaxSurfaceView.nativeLeaveNativeView(activity, handle, pastLastPart));
  }

  /**
   * Android focus moved: the IME is the focused view's, or no longer a view's. At once, before the
   * view that has it now shows the keyboard.
   */
  private void followFocus() {
    int focused = focused();
    for (int i = 0; i < views.size(); i++) {
      if (views.keyAt(i) != focused) {
        textInputPlugin.clearPlatformViewClient(views.keyAt(i));
      }
    }
    if (focused != -1) {
      textInputPlugin.setPlatformViewTextInputClient(focused);
    }
  }

  private void tellGpuiFocus() {
    int focused = focused();
    View holder = view.getRootView().findFocus();
    ParallaxSurfaceView.nativeHostViewFocused(
        activity, holder != null && holder != view && focused == -1);
    if (focused != -1) {
      ParallaxSurfaceView.nativeFocusNativeView(activity, focused);
    } else if (surface != null && holder == null) {
      // The focused view was hidden or went. Without focus, keys and Back stop at the DecorView. An
      // island takes no focus its page did not give it.
      view.requestFocus();
    }
  }

  /** Sends a touch to view `handle`, offset to its own coordinates. */
  void dispatchTouchEvent(int handle, MotionEvent event) {
    View target = target(handle);
    if (target == null) {
      return;
    }
    MotionEvent local = offset(event, handle);
    target.dispatchTouchEvent(local);
    local.recycle();
  }

  /** Sends a wheel turn (or other generic motion) to view `handle`, offset to its coordinates. */
  void dispatchGenericMotionEvent(int handle, MotionEvent event) {
    View target = target(handle);
    if (target == null) {
      return;
    }
    MotionEvent local = offset(event, handle);
    target.dispatchGenericMotionEvent(local);
    local.recycle();
  }

  private View target(int handle) {
    Hosted hosted = views.get(handle);
    return hosted == null ? null : hosted.view();
  }

  private MotionEvent offset(MotionEvent event, int handle) {
    MotionEvent local = MotionEvent.obtain(event);
    Placement placement = placements.get(handle);
    if (placement != null) {
      Placement onSurface = onSurface(placement);
      local.offsetLocation(-onSurface.x, -onSurface.y);
    }
    return local;
  }

  /**
   * GPUI's surface is translucent and above the window while any view is attached (always, in an
   * app that says they come), opaque and below it (SurfaceView's defaults) otherwise. Either change recreates the surface on API 28-29
   * and a format change does on every version: the renderer attaches to the new one as after Home.
   */
  private void followViews() {
    boolean wanted = ready || views.size() > 0;
    if (wanted == translucent) {
      return;
    }
    translucent = wanted;
    if (surface == null) {
      // In the window's own drawing order already, over the underlay.
      ((TextureView) view).setOpaque(!wanted);
      return;
    }
    // The layer first, so the surface the format change recreates is made at it (API 28-29 read it
    // only then).
    surface.setZOrderOnTop(wanted);
    surface.getHolder().setFormat(wanted ? PixelFormat.TRANSLUCENT : PixelFormat.RGB_565);
    Log.i(TAG, "GPUI's surface is " + (wanted ? "translucent, above the window" : "opaque"));
  }
}
