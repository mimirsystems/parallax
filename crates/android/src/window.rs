//! GPUI's `PlatformWindow` on Android: one Activity's window, filling it. State lives in its [`ActivityWindow`] (and
//! the Activity's stage in the app's [`Shell`]); this type answers GPUI from them. Stubs are marked "Not yet on Android" and listed in `docs/android-stubs.md`.

use std::{any::Any, ffi::c_void, ptr::NonNull, rc::Rc, sync::Arc};

use futures::channel::oneshot;
use gpui::{
    A11yCallbacks, Bounds, Capslock, DispatchEventResult, GpuSpecs, Haptic, Modifiers,
    NativeViewFocusAnswer, NativeViewFocusEntry, NativeViewFocusExit, NativeViewId,
    NativeViewInputSupport, Pixels, PlatformAtlas, PlatformDisplay, PlatformInput,
    PlatformInputHandler, PlatformWindow, Point, PromptButton, PromptLevel, RequestFrameOptions,
    Scene, ScrollTowards, Size, TextInputConfiguration, TextInputStateChange, WindowAppearance,
    WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowInsets, WindowVisibility,
    wheel_scroll_decision::WheelScrollStep,
};
use raw_window_handle as rwh;

use crate::{
    activity_window::{ActivityWindow, FirstFrame},
    gpui_window::GpuiEffect,
    host::Shell,
    platform::AndroidDisplay,
};

pub(crate) struct AndroidWindow {
    pub(crate) shell: Rc<Shell>,
    pub(crate) window: Rc<ActivityWindow>,
    /// The renderer's atlas. GPUI keeps the one it got at open; device recovery refills this same atlas.
    pub(crate) atlas: Arc<dyn PlatformAtlas>,
}

/// GPUI drops a window it closed, and dropping a platform window closes the native one, as upstream's macOS and iOS
/// windows do: here the Activity's window, so the Activity finishes rather than stay on screen empty
/// ([`ActivityWindow::closed_by_app`]). This is the one `Drop` in Parallax that does more than free a resource
/// (AGENTS.md, "No hidden behaviour"): it keeps upstream's contract that closing a window closes it on screen, so an
/// app's `window.remove_window()` works here as on desktop. It finishes the Activity at once, even when it is paused
/// or stopped (docs/android-multi-window.md#closing-a-window).
impl Drop for AndroidWindow {
    fn drop(&mut self) {
        match self.window.closed_by_app() {
            GpuiEffect::FinishActivity => self.shell.finish_activity(&self.window),
            GpuiEffect::Nothing | GpuiEffect::RequestWindow | GpuiEffect::Reject { .. } => {}
        }
    }
}

impl rwh::HasWindowHandle for AndroidWindow {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        // Not yet on Android: the native window changes with every surface, so no stable handle is handed out.
        Err(rwh::HandleError::Unavailable)
    }
}

impl rwh::HasDisplayHandle for AndroidWindow {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Ok(rwh::DisplayHandle::android())
    }
}

impl PlatformWindow for AndroidWindow {
    fn bounds(&self) -> Bounds<Pixels> {
        self.window.metrics.get().bounds()
    }

    fn is_maximized(&self) -> bool {
        true // an Activity's window fills its task
    }

    fn window_bounds(&self) -> WindowBounds {
        WindowBounds::Fullscreen(self.bounds())
    }

    fn content_size(&self) -> Size<Pixels> {
        self.bounds().size
    }

    fn resize(&mut self, _size: Size<Pixels>) {
        // Android sizes the window; apps cannot.
    }

    fn scale_factor(&self) -> f32 {
        self.window.metrics.get().density
    }

    fn appearance(&self) -> WindowAppearance {
        self.window.appearance.get()
    }

    fn display(&self) -> Option<Rc<dyn PlatformDisplay>> {
        Some(Rc::new(AndroidDisplay::from(self.window.metrics.get())))
    }

    fn mouse_position(&self) -> Point<Pixels> {
        self.window.pointers.borrow().last_position
    }

    fn modifiers(&self) -> Modifiers {
        self.window.keyboard.borrow().modifiers()
    }

    fn capslock(&self) -> Capslock {
        self.window.keyboard.borrow().capslock()
    }

    // The handler lives in the shell, where the IME's JNI calls reach it (docs/android-text-input.md).
    fn set_input_handler(&mut self, input_handler: PlatformInputHandler) {
        self.window
            .text_input
            .borrow_mut()
            .installed(input_handler.focus_id());
        *self.window.input_handler.borrow_mut() = Some(input_handler);
    }

    fn take_input_handler(&mut self) -> Option<PlatformInputHandler> {
        self.window.input_handler.borrow_mut().take()
    }

    fn set_text_input_configuration(&mut self, configuration: TextInputConfiguration) {
        self.window.text_input.borrow_mut().configure(configuration);
    }

    fn show_soft_keyboard(&self) {
        self.window
            .text_input
            .borrow_mut()
            .notice(crate::text_input::Notice::Show);
    }

    fn hide_soft_keyboard(&self) {
        self.window
            .text_input
            .borrow_mut()
            .notice(crate::text_input::Notice::Hide);
    }

    fn text_input_state_changed(&self, change: TextInputStateChange) {
        self.window.text_input.borrow_mut().state_changed(change);
        self.window.wake_frames();
    }

    // Queued for Java, which plays it after the next vsync's frame: GPUI may be mid-dispatch here, and a long press
    // fires from a timer, where no JNI call from Java is on the stack to call back through. Dropped while frames stop
    // (`Lifecycle::runs_frames`).
    fn perform_haptic(&self, haptic: Haptic) {
        if self
            .shell
            .lifecycle
            .borrow()
            .runs_frames(self.window.activity)
        {
            self.window.haptics.borrow_mut().push(haptic);
            self.window.wake_frames();
        }
    }

    fn set_framework_handles_back(&self, framework_handles_back: bool) {
        self.shell
            .set_framework_handles_back(&self.window, framework_handles_back);
    }

    // An AlertDialog (docs/android-dialogs.md). Android has no alert levels, so `level` is not shown.
    fn prompt(
        &self,
        _level: PromptLevel,
        msg: &str,
        detail: Option<&str>,
        answers: &[PromptButton],
    ) -> Option<oneshot::Receiver<usize>> {
        crate::services::prompt(&self.shell, &self.window, msg, detail, answers)
    }

    fn activate(&self) {
        // The Activity in front is the active window; nothing to do.
    }

    fn is_active(&self) -> bool {
        self.shell.is_active(&self.window)
    }

    fn visibility(&self) -> WindowVisibility {
        self.shell.visibility(&self.window)
    }

    fn is_hovered(&self) -> bool {
        // Not yet on Android: Flutter's processor sends hover moves (mouse moves in GPUI), not hover enter or exit.
        false
    }

    fn background_appearance(&self) -> WindowBackgroundAppearance {
        WindowBackgroundAppearance::Opaque
    }

    fn set_title(&mut self, _title: &str) {
        // Android windows have no title bar.
    }

    fn set_background_appearance(&self, _background_appearance: WindowBackgroundAppearance) {
        // Not yet on Android: transparent surfaces.
    }

    fn minimize(&self) {
        // Android has no minimize; apps go to the background through Home.
    }

    fn zoom(&self) {
        // Android has no zoom (maximize); the window already fills its task.
    }

    fn toggle_fullscreen(&self) {
        // Not yet on Android: immersive mode (hiding the system bars).
    }

    fn is_fullscreen(&self) -> bool {
        true // drawn edge to edge, under the system bars
    }

    fn on_request_frame(&self, callback: Box<dyn FnMut(RequestFrameOptions)>) {
        self.window.callbacks.request_frame.set(callback);
    }

    // GPUI's demand-driven wakeups (an invalidation, a timer, a follow-up after a frame): a parked
    // Choreographer loop posts its next vsync now (frame_demand).
    fn schedule_frame(&self) {
        self.window.wake_frames();
    }

    fn frame_waker(&self) -> Option<Rc<dyn Fn()>> {
        let waker = self.window.frame_waker.clone();
        Some(Rc::new(move || waker.wake()))
    }

    fn on_input(&self, callback: Box<dyn FnMut(PlatformInput) -> DispatchEventResult>) {
        self.window.callbacks.input.set(callback);
    }

    fn on_active_status_change(&self, callback: Box<dyn FnMut(bool)>) {
        self.window.callbacks.active_status.set(callback);
    }

    fn on_visibility_change(&self, callback: Box<dyn FnMut(WindowVisibility)>) {
        self.window.callbacks.visibility.set(callback);
    }

    fn on_hover_status_change(&self, _callback: Box<dyn FnMut(bool)>) {
        // Not yet on Android: no hover enter or exit (see is_hovered).
    }

    fn on_resize(&self, callback: Box<dyn FnMut(Size<Pixels>, f32)>) {
        self.window.callbacks.resize.set(callback);
    }

    fn on_moved(&self, _callback: Box<dyn FnMut()>) {
        // An Android window never moves.
    }

    fn on_display_changed(&self, _callback: Box<dyn FnMut()>) {
        // Not yet on Android: moving to another display (DisplayManager).
    }

    fn on_should_close(&self, _callback: Box<dyn FnMut() -> bool>) {
        // Not yet on Android: back and finish() (Full Android, keys and lifecycle).
    }

    fn on_hit_test_window_control(&self, _callback: Box<dyn FnMut() -> Option<WindowControlArea>>) {
        // Android draws no window controls.
    }

    // Called when the Activity is destroyed (`Shell::lifecycle`).
    fn on_close(&self, callback: Box<dyn FnOnce()>) {
        *self.window.callbacks.close.borrow_mut() = Some(callback);
    }

    // Called when the Activity's light/dark setting changes (`ActivityWindow::follow_appearance`).
    fn on_appearance_changed(&self, callback: Box<dyn FnMut()>) {
        self.window.callbacks.appearance_changed.set(callback);
    }

    // SAFETY (for callers): `view` is a live JNI reference to an `android.view.View` without a parent, an
    // `android.view.SurfaceControl` (API 29+) or an `InSurface` (`in_surface`), as `NativeView::new` documents for
    // Android.
    unsafe fn attach_native_view(
        &self,
        id: NativeViewId,
        view: NonNull<c_void>,
    ) -> Option<Box<dyn Any>> {
        // SAFETY: the caller upholds `NativeViews::attach`'s contract (above).
        unsafe { self.window.native_views.attach(id, view) }
    }

    // Every touch reaches GPUI's view first; Java gives a native view the ones its `NativeViewPointerInput` says are its.
    fn native_view_input_support(&self) -> NativeViewInputSupport {
        NativeViewInputSupport::TouchesHandedOverByWindow
    }

    fn set_focused_native_view(
        &self,
        view: Option<(NativeViewId, NativeViewFocusEntry)>,
    ) -> NativeViewFocusAnswer {
        self.window.native_views.focus(view)
    }

    fn on_hit_test_native_view(
        &self,
        callback: Box<dyn FnMut(Point<Pixels>) -> Option<NativeViewId>>,
    ) {
        self.window.callbacks.hit_test_native_view.set(callback);
    }

    fn on_native_view_having_scroll(
        &self,
        callback: Box<dyn FnMut(&WheelScrollStep) -> Option<NativeViewId>>,
    ) {
        self.window
            .callbacks
            .native_view_having_scroll
            .set(callback);
    }

    fn native_view_can_scroll_towards(
        &self,
        id: NativeViewId,
        position: Point<Pixels>,
        towards: ScrollTowards,
    ) -> bool {
        let position = position.map(|length| length * self.window.metrics.get().density);
        self.window
            .native_views
            .can_scroll_towards(id, position, towards)
    }

    fn on_native_view_focused(&self, callback: Box<dyn FnMut(NativeViewId)>) {
        self.window.callbacks.native_view_focused.set(callback);
    }

    fn on_native_view_focus_left(
        &self,
        callback: Box<dyn FnMut(NativeViewId, NativeViewFocusExit)>,
    ) {
        self.window.callbacks.native_view_focus_left.set(callback);
    }

    fn draw(&self, scene: &Scene) {
        // Placed before the frame that cuts their holes is drawn, so both reach the screen with this vsync.
        self.window.native_views.place(scene);
        if !scene.native_views.is_empty() {
            self.window.native_views_shown();
        }
        // `false` means no surface or a lost device; the shell handles both on the next surface event or frame.
        let drawn = self
            .window
            .with_renderer(|renderer| renderer.draw(scene))
            .unwrap_or(false);
        if drawn {
            // This tick presented: the Choreographer loop keeps posting (frame_demand).
            self.window.presented();
        }
        if drawn && self.window.first_frame.replace(FirstFrame::Drawn) == FirstFrame::Pending {
            let size = self.window.metrics.get().size;
            let orientation = if size.width > size.height {
                "landscape"
            } else {
                "portrait"
            };
            // scripts/android-smoke.sh waits for this line, orientation included: keep its wording.
            log::info!(
                "parallax: first frame drawn on a {}x{} {orientation} surface (Activity {})",
                size.width.0,
                size.height.0,
                self.window.activity.0
            );
        }
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.atlas.clone()
    }

    fn is_subpixel_rendering_supported(&self) -> bool {
        false // grayscale text: Android panels have no fixed subpixel order (rotation)
    }

    fn gpu_specs(&self) -> Option<GpuSpecs> {
        self.window
            .with_renderer(|renderer| renderer.gpu_specs())
            .flatten()
    }

    /// The renderer's tier, so backdrop materials draw (GL: blur only; Vulkan: everything).
    fn gpu_tier(&self) -> gpui::GpuTier {
        self.window
            .with_renderer(|renderer| renderer.gpu_tier())
            .unwrap_or(gpui::GpuTier::None)
    }

    /// The renderer's GPU time per frame, for the frame-time governor (none on GL, which has no timestamps).
    fn gpu_frame_time(&self) -> Option<std::time::Duration> {
        self.window
            .with_renderer(|renderer| renderer.gpu_frame_time())
            .flatten()
    }

    /// `Display.getHdrSdrRatio` while the window draws to a float surface (API 34+), read on every call so it
    /// follows the display; 1 otherwise or when the call fails (docs/hdr.md).
    fn hdr_headroom(&self) -> f32 {
        let float_surface = self
            .window
            .with_renderer(|renderer| renderer.is_high_dynamic_range())
            .unwrap_or(false);
        crate::hdr::headroom(float_surface, crate::renderer::api_level(), || {
            let mut env = self.shell.vm.get_env().ok()?;
            let ratio = env.with_local_frame(4, |env| {
                crate::hdr::hdr_sdr_ratio(env, self.window.platform_plugin.as_obj())
            });
            if ratio.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            ratio
                .inspect_err(|error| log::warn!("parallax: reading the HDR/SDR ratio: {error}"))
                .ok()
                .flatten()
        })
    }

    fn update_ime_position(&self, _bounds: Bounds<Pixels>) {
        // Android pulls the caret instead: CursorAnchorInfo asks `bounds_for_range` (docs/android-text-input.md).
    }

    fn insets(&self) -> WindowInsets {
        self.window.metrics.get().insets()
    }

    fn on_insets_changed(&self, callback: Box<dyn FnMut(WindowInsets)>) {
        self.window.callbacks.insets_changed.set(callback);
    }

    // The view answers assistive services through AccessKit's adapter (docs/android-a11y.md).
    fn a11y_init(&self, callbacks: A11yCallbacks) {
        self.window.a11y.borrow_mut().bind(callbacks);
    }

    // Raised after the adapter's borrow ends: raising may ask the view's provider again.
    fn a11y_tree_update(&self, tree_update: gpui::accesskit::TreeUpdate) {
        let raised = self.window.a11y.borrow_mut().update(tree_update);
        if let Some((events, host)) = raised {
            crate::a11y::natives::raise_from(&self.shell.vm, events, &host);
        }
    }

    // Before each tree update: the native views' placeholders, which their Views stand in for.
    fn a11y_native_views(&self, nodes: &[gpui::NativeViewA11yNode]) {
        self.window.native_views.set_a11y_nodes(nodes);
    }

    fn a11y_update_window_bounds(&self) {
        // Nothing to track: each node info adds the view's screen position when a service asks for it.
    }

    // The provider asks holding no borrow the frame takes again, so activation answers with the whole tree, which
    // uiautomator without TalkBack reads and leaves on (patch 0094, docs/a11y-activation.md).
    fn a11y_draws_on_activation(&self) -> bool {
        true
    }
}
