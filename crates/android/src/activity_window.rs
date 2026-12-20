//! One Activity's GPUI window as Android sees it: its surface state machine, renderer, metrics, input and text
//! input, and GPUI's callbacks for it. Each live `ParallaxActivity` has one; all run on the Android main thread, as
//! desktop GPUI's windows share one thread. The app-wide side (Activities, GPU, launch) is `host.rs`.
//! How it fits together: docs/android-multi-window.md.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, OnceLock},
    time::Instant,
};

use gpui::{
    AnyWindowHandle, App, BackGestureEvent, DevicePixels, DispatchEventResult, DynamicRange, Edges,
    Haptic, NativeViewFocusExit, NativeViewId, Pixels, PlatformAtlas, PlatformInput,
    PlatformInputHandler, Point, RequestFrameOptions, Size, WindowAppearance, WindowInsets,
    WindowVisibility, point, px,
    wheel_scroll_decision::{WheelScrollPhase, WheelScrollStep},
};
use gpui_wgpu::{GpuContext, WgpuRenderer};
use jni::{JavaVM, objects::GlobalRef};
use serde_json::Value;

use crate::{
    Error, a11y,
    backend::{self, Device, SeedPolicy},
    frame_demand::FrameDemand,
    gpui_window::{Gpui, GpuiEffect, GpuiEvent},
    haptics, keys,
    lifecycle::ActivityId,
    metrics::Metrics,
    native_view::NativeViews,
    pointer,
    predictive_back::{BackCallback, Gesture, Outcome, PredictiveBack, Step},
    renderer::{self, NativeWindow},
    surface::{Action, Surface, SurfaceEvent},
    text_input::{self, Edit, EditingState},
};

/// A GPUI callback the window registered, taken out while it runs so it can re-enter the shell.
pub(crate) struct Slot<F: ?Sized>(RefCell<SlotState<F>>);

/// Where a [`Slot`]'s callback is. `Running` while [`Slot::with`] has it out; `Cleared` when the window went while it
/// ran (the app closed it from that very callback), so it is dropped, not put back.
enum SlotState<F: ?Sized> {
    Empty,
    Ready(Box<F>),
    Running,
    Cleared,
}

impl<F: ?Sized> Slot<F> {
    /// A callback set while the old one runs replaces it.
    pub(crate) fn set(&self, callback: Box<F>) {
        *self.0.borrow_mut() = SlotState::Ready(callback);
    }

    /// The window went: drops the callback, now or when it returns.
    fn clear(&self) {
        let mut state = self.0.borrow_mut();
        *state = match *state {
            SlotState::Running | SlotState::Cleared => SlotState::Cleared,
            SlotState::Empty | SlotState::Ready(_) => SlotState::Empty,
        };
    }

    /// Runs `call` on the callback; `None` when GPUI has not registered one (or it is running).
    pub(crate) fn with<R>(&self, call: impl FnOnce(&mut F) -> R) -> Option<R> {
        let mut callback = match self.0.replace(SlotState::Running) {
            SlotState::Ready(callback) => callback,
            other @ (SlotState::Empty | SlotState::Running | SlotState::Cleared) => {
                self.0.replace(other);
                return None;
            }
        };
        let result = call(&mut callback);
        let mut state = self.0.borrow_mut();
        *state = match std::mem::replace(&mut *state, SlotState::Empty) {
            SlotState::Running => SlotState::Ready(callback),
            newer @ SlotState::Ready(_) => newer,
            SlotState::Cleared | SlotState::Empty => SlotState::Empty,
        };
        Some(result)
    }
}

impl<F: ?Sized> Default for Slot<F> {
    fn default() -> Self {
        Self(RefCell::new(SlotState::Empty))
    }
}

/// Posts a parked Choreographer callback again: the Java end of [`FrameDemand`]'s wake, called from
/// GPUI's frame waker, which may run off the main thread. The Java `NativeViews.wakeFrames` posts to
/// the view's handler, so the Choreographer callback itself is only ever posted on the main thread.
#[derive(Debug)]
pub(crate) struct FrameWaker {
    demand: Arc<FrameDemand>,
    /// The JVM's own pointer (`JavaVM::get_java_vm_pointer`): jni's `JavaVM` is not `Clone`, and the
    /// pointer is process-wide and immortal, so copying it is all a second wrapper needs.
    vm: *mut jni::sys::JavaVM,
    /// Java's `NativeViews` for this Activity's view, set when the view is created; `None` until then
    /// (a wake before it has no view to post to, and the surface events that follow wake again).
    host: OnceLock<GlobalRef>,
}

// SAFETY: the only state shared across threads is the demand's mutex, the JVM pointer above (whose
// `get_env` attaches the calling thread), and the host global ref, which jni makes `Send`/`Sync`.
unsafe impl Send for FrameWaker {}
unsafe impl Sync for FrameWaker {}

impl FrameWaker {
    fn new(demand: Arc<FrameDemand>, vm: *mut jni::sys::JavaVM) -> Self {
        Self {
            demand,
            vm,
            host: OnceLock::new(),
        }
    }

    pub(crate) fn set_host(&self, host: GlobalRef) {
        if self.host.set(host).is_err() {
            log::error!("parallax: a second frame-wake host for one Activity ignored");
        }
    }

    /// GPUI wants a frame: unpark this Activity's loop, posting its callback when that starts it.
    pub(crate) fn wake(&self) {
        if self.demand.wake() {
            self.post();
        }
    }

    /// Tells Java to post the next vsync now (its loop is resumed and unparked on this side already).
    pub(crate) fn post(&self) {
        let Some(host) = self.host.get() else {
            return;
        };
        // SAFETY: `vm` is the JVM's own pointer from `get_java_vm_pointer` on the main thread; the
        // reconstructed wrapper lives for this call, on this thread, and its env with it.
        let vm = match unsafe { JavaVM::from_raw(self.vm) } {
            Ok(vm) => vm,
            Err(error) => return log::warn!("parallax: cannot wake the frame loop: {error}"),
        };
        let mut env = match vm.get_env() {
            Ok(env) => env,
            Err(error) => return log::warn!("parallax: cannot wake the frame loop: {error}"),
        };
        let posted = env.with_local_frame(4, |env| {
            env.call_method(host.as_obj(), "wakeFrames", "()V", &[])
                .map(drop)
        });
        if posted.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        if let Err(error) = posted {
            log::warn!("parallax: cannot wake the frame loop: {error}");
        }
    }
}

/// Who has Android focus in the window GPUI's view is in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum FocusOwner {
    /// GPUI's view, one of its native views, or nobody.
    #[default]
    Window,
    /// A View of the app around an island.
    HostApp,
}

/// Says which native view has a wheel's scroll, if one has.
type HavingScroll = dyn FnMut(&WheelScrollStep) -> Option<NativeViewId>;

/// GPUI's callbacks for one window.
#[derive(Default)]
pub(crate) struct Callbacks {
    pub(crate) request_frame: Slot<dyn FnMut(RequestFrameOptions)>,
    /// Pointers arrive here as touch, mouse and scroll input ([`ActivityWindow::pointer`]), keys as key, modifier and
    /// back events ([`ActivityWindow::key`]).
    pub(crate) input: Slot<dyn FnMut(PlatformInput) -> DispatchEventResult>,
    pub(crate) resize: Slot<dyn FnMut(Size<Pixels>, f32)>,
    pub(crate) insets_changed: Slot<dyn FnMut(WindowInsets)>,
    pub(crate) active_status: Slot<dyn FnMut(bool)>,
    pub(crate) visibility: Slot<dyn FnMut(WindowVisibility)>,
    /// GPUI's hit test for a native view at a point: which view a touch down there forwards to.
    pub(crate) hit_test_native_view: Slot<dyn FnMut(Point<Pixels>) -> Option<NativeViewId>>,
    /// Which native view has a wheel's scroll.
    pub(crate) native_view_having_scroll: Slot<HavingScroll>,
    /// Android focus moved into a native view: GPUI focuses its handle.
    pub(crate) native_view_focused: Slot<dyn FnMut(NativeViewId)>,
    /// Tab went past an end of the focused native view.
    pub(crate) native_view_focus_left: Slot<dyn FnMut(NativeViewId, NativeViewFocusExit)>,
    /// The Activity's light/dark setting changed ([`ActivityWindow::follow_appearance`]).
    pub(crate) appearance_changed: Slot<dyn FnMut()>,
    /// Run once, when the Activity is destroyed: GPUI removes the window.
    pub(crate) close: RefCell<Option<Box<dyn FnOnce()>>>,
}

/// Whether the renderer's current surface has shown a frame. Each new surface (attach, device recovery) starts
/// `Pending`; the window's first successful draw on it logs "parallax: first frame drawn on a WxH … surface" and
/// moves it to `Drawn`. scripts/android-smoke.sh greps that line to know a launch, rotation or resume really drew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FirstFrame {
    Pending,
    Drawn,
}

/// Whether the renderer's backend was checked for native views since it was made ([`backend::for_native_views`]):
/// once per window, again after device recovery (which picks the device's backends again).
#[derive(Clone, Copy, Debug, PartialEq)]
enum ViewsBackend {
    Unchecked,
    Checked,
}

/// GPUI's window for an Activity, while it is open ([`Gpui::Open`]).
pub(crate) struct OpenWindow {
    handle: AnyWindowHandle,
    /// Boxed: a renderer is large, and the other states hold nothing.
    renderer: Box<WgpuRenderer>,
}

/// Opens one window, once.
pub(crate) type OpenWith = Box<dyn FnOnce(&mut App)>;

/// One Activity's window. Main thread only.
pub(crate) struct ActivityWindow {
    pub(crate) activity: ActivityId,
    surface: RefCell<Surface<NativeWindow>>,
    pub(crate) metrics: Cell<Metrics>,
    /// Light or dark, from the Activity's `Configuration.uiMode` ([`ActivityWindow::follow_appearance`]).
    pub(crate) appearance: Cell<WindowAppearance>,
    /// The app's shared GPU context: every window's renderer draws with it.
    gpu: GpuContext,
    /// Picks the renderer's backend order ([`crate::backend`]); `ro.hardware` never changes, so it is read once.
    device: Device,
    /// Changed only by [`ActivityWindow::gpui_step`].
    gpui: RefCell<Gpui<OpenWindow>>,
    pub(crate) callbacks: Callbacks,
    /// This Activity's frame demand and its Java wake ([`FrameDemand`], [`FrameWaker`]): the
    /// Choreographer loop parks while GPUI is idle and wakes on demand.
    pub(crate) frame_waker: Arc<FrameWaker>,
    pub(crate) pointers: RefCell<pointer::Pointers>,
    pub(crate) keyboard: RefCell<keys::Keyboard>,
    /// Android 13+'s back callback (docs/android-predictive-back.md).
    predictive_back: Cell<PredictiveBack>,
    /// The focused field's handler: GPUI installs it every frame ([`crate::window`]), the IME queries it.
    pub(crate) input_handler: RefCell<Option<PlatformInputHandler>>,
    pub(crate) text_input: RefCell<text_input::Session>,
    /// Haptics GPUI played since Java last asked ([`ActivityWindow::framework_calls`]), oldest first; none while
    /// frames stop.
    pub(crate) haptics: RefCell<Vec<Haptic>>,
    /// A plain `Cell`: only the main thread draws and attaches surfaces.
    pub(crate) first_frame: Cell<FirstFrame>,
    /// The Activity's Java `PlatformPlugin` (Flutter's, ported): the clipboard goes through it (platform.rs). Freed
    /// with the window, so a destroyed Activity is not kept alive.
    pub(crate) platform_plugin: GlobalRef,
    /// The app's native views under GPUI's surface (docs/native-view-android.md).
    pub(crate) native_views: NativeViews,
    views_backend: Cell<ViewsBackend>,
    /// The range GPUI asked for when it opened the window (`WindowOptions::dynamic_range`), for each new surface.
    dynamic_range: Cell<DynamicRange>,
    /// How an island's window opens instead of by the app's `open_window` ([`crate::embedded::open_window_with`]);
    /// taken as it does.
    pub(crate) open_with: RefCell<Option<OpenWith>>,
    /// Whether the page shows an island's view ([`crate::embedded::set_window_visibility`]); a `ParallaxActivity`'s is
    /// never hidden.
    pub(crate) sight: Cell<WindowVisibility>,
    pub(crate) focus_owner: Cell<FocusOwner>,
    /// Accessibility: GPUI's callbacks and, while a service reads it, AccessKit's adapter (docs/android-a11y.md).
    pub(crate) a11y: RefCell<a11y::A11y<GlobalRef>>,
}

impl ActivityWindow {
    pub(crate) fn new(
        activity: ActivityId,
        gpu: GpuContext,
        device: Device,
        platform_plugin: GlobalRef,
        vm: *mut jni::sys::JavaVM,
    ) -> Self {
        let frame_waker = Arc::new(FrameWaker::new(Arc::new(FrameDemand::default()), vm));
        Self {
            platform_plugin,
            activity,
            surface: RefCell::new(Surface::None),
            metrics: Cell::new(Metrics::BEFORE_FIRST_SURFACE),
            // Java reports the real one from the view's constructor, before GPUI opens the window.
            appearance: Cell::new(WindowAppearance::Light),
            gpu,
            device,
            gpui: RefCell::new(Gpui::Waiting),
            callbacks: Callbacks::default(),
            frame_waker,
            pointers: RefCell::new(pointer::Pointers::default()),
            keyboard: RefCell::new(keys::Keyboard::default()),
            predictive_back: Cell::new(PredictiveBack::Idle),
            input_handler: RefCell::new(None),
            text_input: RefCell::new(text_input::Session::default()),
            haptics: RefCell::new(Vec::new()),
            first_frame: Cell::new(FirstFrame::Pending),
            native_views: NativeViews::default(),
            views_backend: Cell::new(ViewsBackend::Unchecked),
            dynamic_range: Cell::new(DynamicRange::Standard),
            open_with: RefCell::new(None),
            sight: Cell::new(WindowVisibility::Visible),
            focus_owner: Cell::default(),
            a11y: RefCell::new(a11y::A11y::Unbound),
        }
    }

    /// The Activity's light/dark setting, from the view's constructor and each configuration change (Java's
    /// `SystemColors.isDarkMode`). React Native's `AppearanceModule.onConfigurationChanged` rule: GPUI hears only a
    /// change (third_party/react-native/PORTED.md).
    pub(crate) fn follow_appearance(&self, appearance: WindowAppearance) {
        if self.appearance.replace(appearance) != appearance {
            log::info!(
                "parallax: Activity {:?} appearance {appearance:?}",
                self.activity
            );
            self.appearance_changed();
        }
    }

    /// The Activity resumed (its lifecycle runs frames): the Choreographer loop starts again.
    pub(crate) fn resume_frames(&self) {
        if self.frame_waker.demand.resume() {
            self.frame_waker.post();
        }
    }

    /// The Activity paused: the loop parks for good until the next resume, tick in flight forgotten.
    pub(crate) fn stop_frames(&self) {
        self.frame_waker.demand.stop();
    }

    /// GPUI asked for a frame outside a tick (`schedule_frame`, its frame waker), or something waits for Java to
    /// take it after one ([`Self::framework_calls`]): a parked loop posts its next vsync now.
    pub(crate) fn wake_frames(&self) {
        self.frame_waker.wake();
    }

    /// GPUI presented during this tick: the loop keeps posting past it.
    pub(crate) fn presented(&self) {
        self.frame_waker.demand.presented();
    }

    /// Tells GPUI's appearance observers to read again without a light/dark change: the contrast level changed.
    pub(crate) fn appearance_changed(&self) {
        self.callbacks
            .appearance_changed
            .with(|callback| callback());
    }

    /// GPUI's handle for this Activity's window, once open.
    pub(crate) fn gpui_handle(&self) -> Option<AnyWindowHandle> {
        match &*self.gpui.borrow() {
            Gpui::Open(open) => Some(open.handle),
            Gpui::Waiting | Gpui::Requested | Gpui::Finishing => None,
        }
    }

    /// Runs `call` on the renderer; `None` before GPUI opens the window.
    pub(crate) fn with_renderer<R>(&self, call: impl FnOnce(&mut WgpuRenderer) -> R) -> Option<R> {
        match &mut *self.gpui.borrow_mut() {
            Gpui::Open(open) => Some(call(&mut open.renderer)),
            Gpui::Waiting | Gpui::Requested | Gpui::Finishing => None,
        }
    }

    pub(crate) fn set_display(&self, size: Size<DevicePixels>, refresh_rate: f32) {
        self.metrics.set(Metrics {
            size,
            refresh_rate,
            ..self.metrics.get()
        });
    }

    pub(crate) fn set_insets(&self, safe_area: Edges<DevicePixels>, ime: Edges<DevicePixels>) {
        let metrics = Metrics {
            safe_area,
            ime,
            ..self.metrics.get()
        };
        self.metrics.set(metrics);
        log::info!(
            "parallax: Activity {}: insets in pixels: safe area {safe_area:?}, ime {ime:?}",
            self.activity.0
        );
        self.callbacks
            .insets_changed
            .with(|callback| callback(metrics.insets()));
    }

    /// The current native window: ready, or waiting for the renderer to be rebuilt on it.
    fn current_window(&self) -> Option<NativeWindow> {
        match &*self.surface.borrow() {
            Surface::Ready { window, .. } | Surface::Recovering { window, .. } => {
                Some(window.clone())
            }
            Surface::None | Surface::Lost { .. } => None,
        }
    }

    /// Whether this Activity waits for the window the app was asked for: GPUI has not opened it yet.
    pub(crate) fn is_requested(&self) -> bool {
        match &*self.gpui.borrow() {
            Gpui::Requested => true,
            Gpui::Waiting | Gpui::Open(_) | Gpui::Finishing => false,
        }
    }

    /// Runs one event through the window's state ([`Gpui::next`]) and returns the effect for the caller to carry out.
    pub(crate) fn gpui_step(&self, event: GpuiEvent<OpenWindow>) -> GpuiEffect {
        let state = self.gpui.replace(Gpui::Waiting);
        let (next, effect) = state.next(event);
        *self.gpui.borrow_mut() = next;
        if let GpuiEffect::Reject { why } = effect {
            log::debug!(
                "parallax: Activity {} window event ignored: {why}",
                self.activity.0
            );
        }
        effect
    }

    /// Opens this Activity's GPUI window of `dynamic_range`: creates the renderer on the ready surface and returns
    /// its atlas.
    pub(crate) fn open(
        &self,
        handle: AnyWindowHandle,
        dynamic_range: DynamicRange,
    ) -> Result<Rc<dyn PlatformAtlas>, Error> {
        let window = self.current_window().ok_or(Error::NoSurface)?;
        self.dynamic_range.set(dynamic_range);
        let renderer = renderer::create(
            &self.gpu,
            self.device,
            &window,
            self.metrics.get().size,
            dynamic_range,
        )?;
        let atlas: Rc<dyn PlatformAtlas> = renderer.sprite_atlas().clone();
        let opened = GpuiEvent::Opened(OpenWindow {
            handle,
            renderer: Box::new(renderer),
        });
        match self.gpui_step(opened) {
            GpuiEffect::Nothing => Ok(atlas),
            GpuiEffect::Reject { .. } | GpuiEffect::RequestWindow | GpuiEffect::FinishActivity => {
                Err(Error::NoActivityForWindow)
            }
        }
    }

    /// The app closed this Activity's GPUI window (GPUI dropped it, [`crate::window`]): `Open → Finishing`, dropping
    /// the renderer; [`GpuiEffect::FinishActivity`] tells the caller to finish the Activity. A window the Activity's
    /// own destruction closed is no longer the shell's, so nobody asks. GPUI's callbacks go with the window.
    pub(crate) fn closed_by_app(&self) -> GpuiEffect {
        let effect = self.gpui_step(GpuiEvent::ClosedByApp);
        // The callbacks were the dropped window's: input, insets or lifecycle until onDestroy would reach nothing.
        let Callbacks {
            request_frame,
            input,
            resize,
            insets_changed,
            active_status,
            visibility,
            hit_test_native_view,
            native_view_having_scroll,
            native_view_focused,
            native_view_focus_left,
            appearance_changed,
            close,
        } = &self.callbacks;
        request_frame.clear();
        input.clear();
        resize.clear();
        insets_changed.clear();
        active_status.clear();
        visibility.clear();
        hit_test_native_view.clear();
        native_view_having_scroll.clear();
        native_view_focused.clear();
        native_view_focus_left.clear();
        appearance_changed.clear();
        close.borrow_mut().take();
        effect
    }

    /// The Activity was destroyed: GPUI closes its window (on its next turn) and drops the renderer with it.
    pub(crate) fn close(&self) {
        let close = self.callbacks.close.borrow_mut().take();
        if let Some(close) = close {
            close();
        }
    }

    /// Feeds one event through the surface state machine and carries out its action on the renderer.
    pub(crate) fn handle(&self, event: SurfaceEvent<NativeWindow>) {
        let state = self.surface.replace(Surface::None);
        let (next, action) = state.next(event);
        // Not every vsync: Draw and Wait are the quiet steady states.
        if !matches!(action, Action::Draw | Action::Wait) {
            log::info!(
                "parallax: Activity {}: surface {next:?}, {action:?}",
                self.activity.0
            );
        }
        *self.surface.borrow_mut() = next;
        let size = self.metrics.get().size;
        match action {
            Action::Attach { previous } => {
                let window = self.current_window();
                let attached = self
                    .with_renderer(|renderer| {
                        let Some(window) = window else {
                            return Ok(());
                        };
                        // The old surface lets go of its window first: Vulkan and EGL connect to an ANativeWindow
                        // once, and the window may be the same one (a resize).
                        renderer.unconfigure_surface();
                        let instance = self
                            .gpu
                            .borrow()
                            .as_ref()
                            .map(|context| context.instance.clone());
                        instance.ok_or(Error::NoBackend).and_then(|instance| {
                            renderer
                                .replace_surface(
                                    &window,
                                    renderer::surface_config(size, self.dynamic_range.get()),
                                    &instance,
                                )
                                .map_err(|error| Error::Renderer(format!("{error:#}")))
                        })
                    })
                    // Before GPUI opens the window there is no renderer: it is created on this window then.
                    .unwrap_or(Ok(()));
                // Released only now: the renderer has dropped its surface on the previous window.
                drop(previous);
                match attached {
                    Ok(()) => {
                        self.first_frame.set(FirstFrame::Pending);
                        self.native_views.surface_replaced();
                        self.resized();
                    }
                    Err(error) => {
                        // The state machine rebuilds the renderer after the backoff. scripts/android-smoke.sh fails
                        // on this line: keep its wording.
                        log::error!("parallax: cannot attach the new surface: {error}");
                        self.handle(SurfaceEvent::AttachFailed { at: Instant::now() });
                    }
                }
            }
            Action::Detach { window } => {
                self.with_renderer(WgpuRenderer::unconfigure_surface);
                // Android requires the window released before surfaceDestroyed returns.
                drop(window);
            }
            Action::RecoverDevice => {
                let window = self.current_window();
                let recovered = self
                    .with_renderer(|renderer| match window {
                        Some(window) => renderer::recover(
                            &self.gpu,
                            self.device.backends(),
                            SeedPolicy::AdoptLive,
                            renderer,
                            &window,
                            size,
                        ),
                        None => Err(Error::NoSurface),
                    })
                    .unwrap_or(Err(Error::NoSurface));
                match recovered {
                    Ok(()) => {
                        self.views_backend.set(ViewsBackend::Unchecked);
                        self.handle(SurfaceEvent::Recovered)
                    }
                    Err(error) => {
                        // The state machine waits longer before the next try. scripts/android-smoke.sh fails on
                        // this line: keep its wording.
                        log::error!("parallax: GPU device recovery failed: {error}");
                        self.handle(SurfaceEvent::RecoveryFailed { at: Instant::now() });
                    }
                }
            }
            Action::Redraw => {
                self.first_frame.set(FirstFrame::Pending);
                self.resized();
            }
            Action::Draw => {
                self.callbacks
                    .request_frame
                    .with(|callback| callback(RequestFrameOptions::default()));
            }
            Action::Wait => {}
            Action::Reject { why } => log::warn!("parallax: surface event ignored: {why}"),
        }
    }

    /// Tells GPUI the window size or scale may have changed, then redraws the new surface.
    pub(crate) fn resized(&self) {
        let metrics = self.metrics.get();
        self.callbacks
            .resize
            .with(|callback| callback(metrics.bounds().size, metrics.density));
        self.redraw();
    }

    /// A full frame: after a new surface, size or device the old content is gone.
    fn redraw(&self) {
        self.callbacks.request_frame.with(|callback| {
            callback(RequestFrameOptions {
                require_presentation: true,
                force_render: true,
                ..Default::default()
            })
        });
    }

    /// One pointer data packet → GPUI touch, mouse and scroll events, dispatched in packet order. Upstream turns a
    /// tap into a click; a mouse clicks itself. The keyboard is read before GPUI runs (it reads modifiers too).
    ///
    /// `native_view`: Java's handle of the native view that has the packet's touches too, or -1. Returns whether GPUI
    /// has won one of them: Java then cancels the view's.
    pub(crate) fn pointer(&self, packet: &[u8], native_view: i32) -> bool {
        let modifiers = self.keyboard.borrow().modifiers();
        let mut uptime = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `uptime` is a valid, writable timespec and CLOCK_MONOTONIC always exists on Android; on the
        // impossible failure it stays zero, which only makes touches read as dispatched now.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut uptime) };
        #[allow(
            clippy::useless_conversion,
            reason = "`time_t` and `c_long` are 32 bits on armv7 and x86: widen before multiplying"
        )]
        let clock = pointer::Clock {
            now: Instant::now(),
            uptime_micros: i64::from(uptime.tv_sec) * 1_000_000 + i64::from(uptime.tv_nsec) / 1_000,
        };
        let events = match pointer::decode(packet) {
            Ok(data) => self.pointers.borrow_mut().events(
                &data,
                self.metrics.get().density,
                modifiers,
                clock,
            ),
            Err(error) => {
                log::error!("parallax: pointer packet dropped: {error}");
                return false;
            }
        };
        let native_view = self.native_views.id(native_view);
        let mut won = false;
        for event in events {
            let event = match event {
                PlatformInput::Touch(touch) => {
                    PlatformInput::Touch(touch.with_also_given_to_native_view(native_view))
                }
                event => event,
            };
            log::debug!("parallax: {event:?}");
            won |= self
                .callbacks
                .input
                .with(|callback| callback(event))
                .is_some_and(|result| result.default_prevented);
        }
        won
    }

    /// A frame is about to show native views: on a backend whose surface has no alpha, the renderer is rebuilt on one
    /// that has ([`backend::for_native_views`]), keeping its atlas, before the frame draws. Checked once per renderer.
    pub(crate) fn native_views_shown(&self) {
        if self.views_backend.replace(ViewsBackend::Checked) == ViewsBackend::Checked {
            return;
        }
        let Some(backends) = renderer::backend(&self.gpu)
            .and_then(|current| backend::for_native_views(current, renderer::api_level()))
        else {
            return;
        };
        let (Some(window), size) = (self.current_window(), self.metrics.get().size) else {
            return;
        };
        log::info!("parallax: native views need a surface with alpha: rebuilding on {backends:?}");
        let rebuilt = self
            .with_renderer(|renderer| {
                renderer::recover(
                    &self.gpu,
                    backends,
                    SeedPolicy::PreferFirst,
                    renderer,
                    &window,
                    size,
                )
            })
            .unwrap_or(Err(Error::NoSurface));
        if let Err(error) = rebuilt {
            // The renderer let go of its surface: device recovery builds it again, on the device's backends.
            log::error!("parallax: cannot rebuild the renderer for native views: {error}");
            self.handle(SurfaceEvent::AttachFailed { at: Instant::now() });
        }
    }

    /// Java's handle of the native view GPUI shows topmost at `(x, y)` view pixels, no GPUI element over it, or -1.
    pub(crate) fn native_view_at(&self, x: f32, y: f32) -> i32 {
        let density = self.metrics.get().density;
        let hit = self
            .callbacks
            .hit_test_native_view
            .with(|hit_test| hit_test(point(px(x / density), px(y / density))))
            .flatten();
        self.native_views.handle(hit)
    }

    /// Java's handle of the native view that has the scroll a wheel turn at `(x, y)` view pixels is part of, or -1.
    pub(crate) fn native_view_having_scroll(&self, x: f32, y: f32, delta: Point<Pixels>) -> i32 {
        let density = self.metrics.get().density;
        let step = WheelScrollStep {
            timestamp: Instant::now(),
            position: point(px(x / density), px(y / density)),
            delta,
            modifiers: self.keyboard.borrow().modifiers(),
            phase: WheelScrollPhase::NotReported,
        };
        let having = self
            .callbacks
            .native_view_having_scroll
            .with(|having_scroll| having_scroll(&step))
            .flatten();
        self.native_views.handle(having)
    }

    /// Android focus moved into the native view Java knows by `handle`: GPUI's focus follows.
    pub(crate) fn focus_native_view(&self, handle: i32) {
        if let Some(id) = self.native_views.id(handle) {
            self.callbacks
                .native_view_focused
                .with(|callback| callback(id));
        }
    }

    /// Tab went past an end of the native view Java knows by `handle`.
    pub(crate) fn leave_native_view(&self, handle: i32, exit: NativeViewFocusExit) {
        if let Some(id) = self.native_views.id(handle) {
            self.callbacks
                .native_view_focus_left
                .with(|callback| callback(id, exit));
        }
    }

    /// One key data packet → GPUI; returns whether GPUI handled it. The keyboard is not borrowed while GPUI runs,
    /// so the window can read modifiers during dispatch.
    pub(crate) fn key(&self, packet: &[u8], extras: keys::KeyEventExtras) -> bool {
        let data = match keys::decode(packet) {
            Ok(data) => data,
            Err(error) => {
                log::error!("parallax: key dropped: {error}");
                return false;
            }
        };
        // GPUI hit-tests back gestures; Android's back key has no position (patch 0100's helper picks one).
        let back_at = BackGestureEvent::key_press_position(self.metrics.get().bounds().size);
        let step = self.keyboard.borrow_mut().input(&data, extras, back_at);
        log::debug!("parallax: {data:?} → {step:?}");
        match step {
            keys::Step::Answer { input, handled } => {
                if let Some(input) = input {
                    self.callbacks.input.with(|callback| callback(input));
                }
                handled
            }
            keys::Step::Ask(input) => {
                // No window yet: nothing handled it, so Android gets the key.
                let result = self
                    .callbacks
                    .input
                    .with(|callback| callback(input))
                    .unwrap_or(DispatchEventResult {
                        propagate: true,
                        default_prevented: false,
                    });
                self.keyboard.borrow_mut().reply(result)
            }
        }
    }

    /// One step of the Activity's back callback → GPUI back gestures ([`PredictiveBack::next`]). Returns `true` when
    /// nobody handles back: the caller pops the system navigator (the Activity finishes).
    pub(crate) fn back_gesture(&self, callback: BackCallback) -> bool {
        // A button press has no touch: it is delivered where the back key's is ([`ActivityWindow::key`]).
        let back_at = BackGestureEvent::key_press_position(self.metrics.get().bounds().size);
        let dispatch = |gesture: Gesture| {
            self.callbacks
                .input
                .with(|callback| callback(PlatformInput::BackGesture(gesture.event())))
        };
        let mut step = Step::Callback(callback);
        loop {
            let (next, outcome) = self.predictive_back.get().next(step, back_at);
            self.predictive_back.set(next);
            log::debug!("parallax: back {step:?} → {outcome:?}");
            match outcome {
                Outcome::Nothing => return false,
                Outcome::Send(gesture) => {
                    dispatch(gesture);
                    return false;
                }
                Outcome::Ask(gesture) => {
                    // No window yet: nothing claimed it.
                    let claimed = dispatch(gesture).is_some_and(|result| result.default_prevented);
                    step = Step::Answer { claimed };
                }
                Outcome::PopSystemNavigator => return true,
            }
        }
    }

    /// Runs `call` on the focused field's handler, taken out so GPUI can re-enter the window; `None` without one.
    /// Re-entrancy: if GPUI installs a new handler during `call` (`set_input_handler`), the newer one is kept and
    /// this one dropped.
    fn with_input_handler<R>(
        &self,
        call: impl FnOnce(&mut PlatformInputHandler) -> R,
    ) -> Option<R> {
        let mut handler = self.input_handler.borrow_mut().take()?;
        let result = call(&mut handler);
        self.input_handler.borrow_mut().get_or_insert(handler);
        Some(result)
    }

    /// The pending text-input calls for Java, as Flutter's JSON; empties them. Never logs the text (password
    /// fields included): the calls carry it.
    fn text_input_calls(&self) -> Option<Value> {
        let pending = self.text_input.borrow_mut().take()?;
        let state = if pending.sends_state() {
            self.with_input_handler(|handler| {
                let state = read_state(handler)?;
                match pending.commit(&state) {
                    Some(edit) => {
                        log::debug!("parallax: composition committed for a new client");
                        apply(handler, edit);
                        read_state(handler)
                    }
                    None => Some(state),
                }
            })
            .flatten()
        } else {
            None
        };
        if pending.sets_client() && state.is_none() {
            // Once per focus: each focus sets a new client.
            log::error!(
                "parallax: the focused field's text is unreadable (no text_length_utf16 or text_for_range): \
                 the IME sees it empty"
            );
        }
        // The field's text bounds, for autofill's rect: the caret when the field is empty.
        let reads_bounds = self.text_input.borrow().reads_bounds(&pending);
        let bounds = if reads_bounds {
            self.with_input_handler(|handler| {
                let length = match &state {
                    Some(state) => state.text.encode_utf16().count(),
                    None => handler.text_length_utf16().unwrap_or(0),
                };
                handler.bounds_for_range(0..length)
            })
            .flatten()
        } else {
            None
        };
        let described = state.as_ref().map_or("none".to_string(), describe);
        let calls = self.text_input.borrow_mut().send(pending, state, bounds)?;
        log::debug!("parallax: text input {pending:?}, state: {described}");
        Some(calls)
    }

    /// GPUI's pending calls for Java, emptied: a JSON object of Flutter channel → its calls, with only the channels
    /// that have some (`flutter/textinput`: [`Self::text_input_calls`]; `flutter/platform`: the haptics,
    /// [`haptics::platform_calls`]); `None` when none has.
    pub(crate) fn framework_calls(&self) -> Option<Value> {
        let platform = haptics::platform_calls(&self.haptics.take());
        let channels = [
            ("flutter/textinput", self.text_input_calls()),
            (
                "flutter/platform",
                (!platform.is_empty()).then_some(Value::Array(platform)),
            ),
        ];
        let calls: serde_json::Map<String, Value> = channels
            .into_iter()
            .filter_map(|(channel, calls)| Some((channel.to_string(), calls?)))
            .collect();
        (!calls.is_empty()).then_some(Value::Object(calls))
    }

    /// Java's editing state after an IME edit → GPUI, synchronously: merged onto GPUI's state when GPUI changed
    /// since Java's mirror was last current ([`text_input::Session::java_edit`]).
    pub(crate) fn update_editing_state(&self, java: EditingState) {
        self.with_input_handler(|handler| {
            let Some(gpui) = read_state(handler) else {
                log::debug!("parallax: IME edit on an unreadable field dropped");
                return;
            };
            let Some(target) = self.text_input.borrow_mut().java_edit(&java, &gpui) else {
                log::debug!("parallax: IME edit for a client GPUI is replacing dropped");
                return;
            };
            let edits = text_input::edits(&gpui, &target);
            log::debug!(
                "parallax: IME {} over {} → {} calls",
                describe(&java),
                describe(&gpui),
                edits.len()
            );
            for edit in edits {
                apply(handler, edit);
            }
            // The app may refuse or change the edit (a filter, a length limit): the session decides whether Java
            // must take GPUI's state.
            let after = read_state(handler).unwrap_or(target);
            self.text_input.borrow_mut().java_edited(java, &after);
        });
        // A refused edit redraws nothing, and Java takes GPUI's state only after a frame.
        self.wake_frames();
    }

    /// The IME's editor action: GPUI gets Enter, as a hardware key (see [`keys::Keyboard::press`]).
    pub(crate) fn perform_action(&self) {
        let inputs = self.keyboard.borrow().press("enter");
        for input in inputs {
            self.callbacks.input.with(|callback| callback(input));
        }
    }

    /// GPUI's bounds of a UTF-16 range as `[left, top, right, bottom]` in view pixels.
    pub(crate) fn bounds_for_range(&self, range: std::ops::Range<usize>) -> Option<[f32; 4]> {
        let bounds = self
            .with_input_handler(|handler| handler.bounds_for_range(range))
            .flatten()?;
        let density = self.metrics.get().density;
        Some([
            f32::from(bounds.left()) * density,
            f32::from(bounds.top()) * density,
            f32::from(bounds.right()) * density,
            f32::from(bounds.bottom()) * density,
        ])
    }

    /// Every vsync (Choreographer): GPUI draws if anything changed, or device recovery moves on.
    /// Returns whether Java should post the next vsync: it parks when this tick neither presented
    /// nor was woken, unless the surface is recovering (its backoff retries on vsyncs, and nothing
    /// would wake a parked loop in time).
    pub(crate) fn frame(&self) -> bool {
        self.frame_waker.demand.begin_frame();
        let device_lost = self
            .with_renderer(|renderer| renderer.device_lost())
            .unwrap_or(false);
        self.handle(SurfaceEvent::Frame {
            at: Instant::now(),
            device_lost,
        });
        let recovering = matches!(&*self.surface.borrow(), Surface::Recovering { .. });
        self.frame_waker.demand.finish_frame(recovering)
    }
}

/// One [`Edit`] as GPUI's `InputHandler` call.
fn apply(handler: &mut PlatformInputHandler, edit: Edit) {
    match edit {
        Edit::Replace { range, text } => handler.replace_text_in_range(Some(range), &text),
        Edit::Mark {
            range,
            text,
            selected,
        } => handler.replace_and_mark_text_in_range(Some(range), &text, selected),
        Edit::Unmark => handler.unmark_text(),
        Edit::Select(range) => handler.set_selected_text_range(range),
    }
}

/// The focused field's whole editing state, in UTF-16, clamped to its text ([`EditingState::clamped`]). The
/// editable range is not honoured yet: Java mirrors the whole document. A handler without `text_length_utf16`
/// (GPUI's default is `None`) is asked for everything; the range it adjusts to must start at 0.
fn read_state(handler: &mut PlatformInputHandler) -> Option<EditingState> {
    let mut adjusted = None;
    let text = match handler.text_length_utf16() {
        Some(length) => handler.text_for_range(0..length, &mut adjusted),
        None => handler.text_for_range(0..usize::MAX, &mut adjusted),
    }
    .filter(|_| adjusted.as_ref().is_none_or(|range| range.start == 0))?;
    let selection = handler
        .selected_text_range(false)
        .map(|selection| match selection.reversed {
            true => (selection.range.end, selection.range.start),
            false => (selection.range.start, selection.range.end),
        });
    let composing = handler.marked_text_range();
    Some(EditingState::clamped(text, selection, composing))
}

/// An editing state for the log: its length and ranges, never its text (it may be a password).
fn describe(state: &EditingState) -> String {
    format!(
        "{} UTF-16 units, selection {:?}, composing {:?}",
        state.text.encode_utf16().count(),
        state.selection,
        state.composing
    )
}
