//! The Rust end of `ParallaxActivity` and `ParallaxSurfaceView`: JNI entry points, the main-thread host and the
//! app's shell, which owns the Activities' lifecycle, the shared GPU context and each Activity's window
//! ([`ActivityWindow`]). How the windows fit together: docs/android-multi-window.md.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeMap, VecDeque},
    ffi::c_void,
    rc::Rc,
    sync::Arc,
    time::Instant,
};

use gpui::{
    AccessibilityDisplaySettings, AnyWindowHandle, App, AppLifecyclePhase, Application,
    ApplicationHandle, AsyncApp, DevicePixels, Edges, NativeViewFocusExit, Pixels, PlatformAtlas,
    WindowAppearance, WindowVisibility, point, px, size,
};
use gpui_wgpu::GpuContext;
use jni::{
    JNIEnv, JavaVM, NativeMethod,
    objects::{
        GlobalRef, JByteBuffer, JClass, JFloatArray, JObject, JObjectArray, JString, JValue,
    },
    sys::{JNI_ERR, JNI_FALSE, JNI_TRUE, JNI_VERSION_1_6, jboolean, jfloat, jint, jstring},
};

use crate::{
    Error,
    activity_window::{ActivityWindow, FocusOwner, Slot},
    backend::Device,
    gpui_window::{GpuiEffect, GpuiEvent},
    keys,
    lifecycle::{ActivityEvent, ActivityId, Callback, Effect, Lifecycle},
    predictive_back,
    renderer::{self, NativeWindow},
    services::{self, Requests},
    surface::SurfaceEvent,
    text_input::EditingState,
    text_system::AndroidTextSystem,
};

/// The Java class whose static `native` methods [`natives`] binds.
const VIEW_CLASS: &str = "io/github/xuckless/parallax/ParallaxSurfaceView";

/// Java's native methods → Rust functions. To add one: declare it `static native` in `ParallaxSurfaceView.java`
/// and add a row here with its JNI signature.
fn natives() -> [NativeMethod; 37] {
    let row = |name: &str, sig: &str, fn_ptr: *mut c_void| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    };
    [
        row(
            "nativeSurfaceCreated",
            "(ILandroid/view/Surface;FIFLjava/lang/String;)V",
            surface_created as *mut c_void,
        ),
        row(
            "nativeSurfaceChanged",
            "(IIIFI)V",
            surface_changed as *mut c_void,
        ),
        row(
            "nativeSurfaceDestroyed",
            "(I)V",
            surface_destroyed as *mut c_void,
        ),
        row("nativeFrame", "(I)Z", frame as *mut c_void),
        row("nativeColorScheme", "(IZ)V", color_scheme as *mut c_void),
        row(
            "nativeLayoutDirection",
            "(IZ)V",
            layout_direction as *mut c_void,
        ),
        row(
            "nativeContrastChanged",
            "(I)V",
            contrast_changed as *mut c_void,
        ),
        row(
            "nativeLocalesChanged",
            "(ILjava/lang/String;)V",
            locales_changed as *mut c_void,
        ),
        row(
            "nativeStartWithoutWindow",
            "(Ljava/lang/String;)V",
            start_without_window as *mut c_void,
        ),
        row(
            "nativeApplicationContext",
            "(Landroid/content/Context;)V",
            application_context as *mut c_void,
        ),
        row(
            "nativeOpenUrl",
            "(Ljava/lang/String;)V",
            open_url as *mut c_void,
        ),
        row(
            "nativeFrameworkCalls",
            "(I)Ljava/lang/String;",
            framework_calls as *mut c_void,
        ),
        row("nativeInsets", "(IFIIIIIIIII)V", insets as *mut c_void),
        row(
            "nativeDispatchPointerDataPacket",
            "(ILjava/nio/ByteBuffer;II)Z",
            dispatch_pointer_data_packet as *mut c_void,
        ),
        row(
            "nativeActivityCreated",
            "(Lio/github/xuckless/parallax/PlatformPlugin;)I",
            activity_created as *mut c_void,
        ),
        row(
            "nativeActivityEvent",
            "(III)V",
            activity_event as *mut c_void,
        ),
        row(
            "nativeBackGesture",
            "(IIFFFI)V",
            back_gesture as *mut c_void,
        ),
        row(
            "nativeDispatchKeyData",
            "(ILjava/nio/ByteBuffer;ZI)Z",
            dispatch_key_data as *mut c_void,
        ),
        row(
            "nativeUpdateEditingState",
            "(ILjava/lang/String;IIII)V",
            update_editing_state as *mut c_void,
        ),
        row(
            "nativePerformAction",
            "(ILjava/lang/String;)V",
            perform_action as *mut c_void,
        ),
        row(
            "nativeBoundsForRange",
            "(III[F)Z",
            bounds_for_range as *mut c_void,
        ),
        row(
            "nativeViewCreated",
            "(ILio/github/xuckless/parallax/NativeViews;)V",
            view_created as *mut c_void,
        ),
        row(
            "nativeHitTestNativeView",
            "(IFF)I",
            hit_test_native_view as *mut c_void,
        ),
        row(
            "nativeViewHavingScroll",
            "(IFFFF)I",
            native_view_having_scroll as *mut c_void,
        ),
        row(
            "nativeFocusNativeView",
            "(II)V",
            focus_native_view as *mut c_void,
        ),
        row(
            "nativeLeaveNativeView",
            "(IIZ)V",
            leave_native_view as *mut c_void,
        ),
        row(
            "nativeHostViewFocused",
            "(IZ)V",
            host_view_focused as *mut c_void,
        ),
        row(
            "nativeAccessibilitySettings",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            accessibility_settings as *mut c_void,
        ),
        row(
            "nativeTextScaleFactor",
            "(F)V",
            text_scale_factor as *mut c_void,
        ),
        row(
            "nativeA11yCreateNodeInfo",
            "(ILandroid/view/View;I)Landroid/view/accessibility/AccessibilityNodeInfo;",
            crate::a11y::natives::create_node_info as *mut c_void,
        ),
        row(
            "nativeA11yFindFocus",
            "(ILandroid/view/View;I)Landroid/view/accessibility/AccessibilityNodeInfo;",
            crate::a11y::natives::find_focus as *mut c_void,
        ),
        row(
            "nativeA11yPerformAction",
            "(ILandroid/view/View;IILandroid/os/Bundle;)Z",
            crate::a11y::natives::perform_action as *mut c_void,
        ),
        row(
            "nativeA11yHover",
            "(ILandroid/view/View;IFF)I",
            crate::a11y::natives::hover as *mut c_void,
        ),
        row(
            "nativeA11yTouchExplorationEnded",
            "(ILandroid/view/View;)V",
            crate::a11y::natives::touch_exploration_ended as *mut c_void,
        ),
        row(
            "nativeA11yDisabled",
            "(I)V",
            crate::a11y::natives::disabled as *mut c_void,
        ),
        row(
            "nativeDialogResult",
            "(ILjava/lang/String;I)V",
            dialog_result as *mut c_void,
        ),
        row(
            "nativePathsResult",
            "(I[Ljava/lang/String;Ljava/lang/String;)V",
            paths_result as *mut c_void,
        ),
    ]
}

/// The app's state on the Android main thread.
///
/// Why a thread-local: Java reaches Rust only through static JNI methods that carry no user pointer, and
/// [`crate::current_platform`] (the platform table's entry) takes no arguments; both must find the one host.
/// It lives on the main thread only: `JNI_OnLoad`, the `SurfaceHolder` callbacks and `Choreographer` all run there.
struct MainThreadHost {
    shell: Rc<Shell>,
    app: RefCell<AppState>,
    /// The app's setup ([`crate::android_main!`]'s first argument): run once, on the first Activity's first surface,
    /// where it starts GPUI, as desktop GPUI runs its launch.
    launch: fn(&mut App),
    /// How the app opens one Activity's window ([`crate::android_main!`]'s second argument): run on every
    /// Activity's first surface, the first one's right after `launch`.
    open_window: fn(&mut App),
    /// How the app hears what only the platform knows ([`crate::android_main!`]'s third argument).
    hooks: Hooks,
}

/// The app's hooks: what only the platform knows, each heard on the main thread in a looper turn of its own. The
/// facade passes its own; [`Hooks::NONE`] hears nothing. To add one: a field, its type below, a row in `NONE`.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// A changed device touch slop.
    pub touch_slop_changed: TouchSlopChanged,
    /// A changed OS layout direction.
    pub layout_direction_changed: LayoutDirectionChanged,
    /// Links that opened the app.
    pub urls_opened: UrlsOpened,
    /// The app's locales, after launch and when they move.
    pub locales_changed: LocalesChanged,
}

impl Hooks {
    /// Hears nothing.
    pub const NONE: Hooks = Hooks {
        touch_slop_changed: |_, _, _| {},
        layout_direction_changed: |_, _| {},
        urls_opened: |_, _| {},
        locales_changed: |_, _| {},
    };
}

/// Called on the main thread, in its own looper turn, when the device's touch slop moves to a new value (logical
/// pixels) in one Activity's view: the facade re-applies the behaviour table's row with it, to the app's tuning and
/// to that Activity's window (`None` before GPUI opens it).
pub type TouchSlopChanged = fn(&mut App, Option<AnyWindowHandle>, Pixels);

/// Called on the main thread, in its own looper turn, when the OS layout direction resolved for an
/// Activity's view moves to right-to-left or back (`nativeLayoutDirection`): the facade sets the
/// widgets' [`LayoutDirection`](https://docs.rs/parallax-widgets) global from it. The initial value is
/// [`crate::layout_direction`]'s `Some` once a view has reported one.
pub type LayoutDirectionChanged = fn(&mut App, bool);

/// Called on the main thread, in its own looper turn, with links that opened the app: an Activity's `ACTION_VIEW`
/// intent, at its create or a new intent ([`Shell::open_urls`]). Links that came before GPUI started arrive right
/// after the app's `launch`. The facade makes each an `AppOpened`.
pub type UrlsOpened = fn(&mut App, Vec<String>);

/// Called on the main thread with the app's locales (BCP 47 tags, preference order, per-app ones included): right after
/// `launch`, then whenever they move (a configuration change). The facade sets the widgets' `Language` from them.
pub type LocalesChanged = fn(&mut App, Vec<String>);

enum AppState {
    /// `JNI_OnLoad` ran; GPUI starts on the first Activity's first surface (it needs one to open a window), or
    /// earlier without a window ([`MainThreadHost::start_without_window`]).
    NotStarted,
    /// GPUI is running. The handle keeps it alive for the life of the process and reaches it when the locales
    /// change; `cx` schedules work on GPUI's next looper turn without entering it; `fonts` is `None` when the
    /// system fonts did not load (logged), then there is no order to change.
    Running {
        app: Rc<ApplicationHandle>,
        cx: AsyncApp,
        fonts: Option<Arc<AndroidTextSystem>>,
    },
}

impl MainThreadHost {
    /// Takes Java's density and touch slop (sent with every surface and insets report, [`crate::metrics::Metrics::rescaled`]) and logs
    /// when either moved. A moved logical slop goes to the app's [`TouchSlopChanged`] hook on the next looper turn,
    /// not inside this JNI call, which may be mid-report (the insets are not stored yet) or reached while GPUI runs;
    /// before launch, the launch reads it ([`crate::touch_slop`]). Returns whether the density moved. Each Activity's
    /// view reports its own: `window`'s metrics change.
    fn rescale_and_notify(&self, window: &ActivityWindow, density: f32, touch_slop: jint) -> bool {
        let rescaled = window
            .metrics
            .get()
            .rescaled(density, DevicePixels(touch_slop));
        window.metrics.set(rescaled.metrics);
        if rescaled.density_moved || rescaled.touch_slop_moved.is_some() {
            let logical = rescaled.metrics.touch_slop();
            log::info!(
                "parallax: Activity {}: touch slop {touch_slop} px at density {density}: {logical:?}",
                window.activity.0
            );
        }
        if let (Some(new), AppState::Running { cx, .. }) =
            (rescaled.touch_slop_moved, &*self.app.borrow())
        {
            let (hook, handle) = (self.hooks.touch_slop_changed, window.gpui_handle());
            cx.spawn(async move |cx| cx.update(|cx| hook(cx, handle, new)))
                .detach();
        }
        rescaled.density_moved
    }

    /// Asks the app for `window`'s Activity's GPUI window, on its first surface (`Waiting → Requested`): the app's
    /// `open_window`, after starting GPUI and running its `launch` for the first Activity (once per process, as on
    /// desktop).
    /// [`Shell::open_window`] binds the window it opens.
    fn request_window(&self, window: &ActivityWindow, locales: &[String]) {
        // Cloned so the borrow ends before GPUI runs: the app's code may reach `self.app` again.
        let running = match &*self.app.borrow() {
            AppState::NotStarted => None,
            AppState::Running { app, .. } => Some(app.clone()),
        };
        let open = window.open_with.take();
        self.shell.asked.borrow_mut().push_back(window.activity);
        let (launch, open_window) = (self.launch, self.open_window);
        match (running, open) {
            (Some(app), Some(open)) => app.update(open),
            (Some(app), None) => app.update(open_window),
            // An island's host starts the app its own way (crate::embedded).
            (None, Some(open)) => self.start(locales, open),
            (None, None) => self.start(locales, move |cx| {
                launch(cx);
                open_window(cx);
            }),
        }
        // GPUI opens windows asynchronously (0.3.16, Zed 2593960): the app's open request is a task on GPUI's
        // executor, so the check is one too, spawned after it, and runs once the window had its turn to open.
        let activity = window.activity;
        if let AppState::Running { cx, .. } = &*self.app.borrow() {
            cx.spawn(async move |_| {
                with_host(|host| {
                    host.shell
                        .asked
                        .borrow_mut()
                        .retain(|asked| *asked != activity);
                    if host
                        .shell
                        .window(activity)
                        .is_some_and(|window| window.is_requested())
                    {
                        log::warn!(
                            "parallax: the app opened no window for Activity {}: it stays black",
                            activity.0
                        );
                    }
                })
            })
            .detach();
        }
    }

    /// Runs the app's `launch` with no window (`NotStarted → Running`), for a Service, receiver or Worker that
    /// woke the process; the first Activity's surface then runs only `open_window` ([`Self::request_window`]).
    /// Already running: nothing to do.
    fn start_without_window(&self, locales: &[String]) {
        let not_started = matches!(&*self.app.borrow(), AppState::NotStarted);
        if not_started {
            log::info!("parallax: starting without a window");
            self.start(locales, self.launch);
        }
    }

    /// Starts GPUI: `launch` sets the app up, and opens the first Activity's window unless the app starts without
    /// one ([`Self::start_without_window`]).
    fn start(&self, locales: &[String], launch: impl FnOnce(&mut App) + 'static) {
        let fonts = crate::text_system::load(&self.shell.vm, locales);
        let platform =
            match crate::platform::AndroidPlatform::new(self.shell.clone(), fonts.clone()) {
                Ok(platform) => platform,
                Err(error) => return log::error!("parallax: cannot start the app: {error}"),
            };
        let platform: Rc<dyn gpui::Platform> = Rc::new(platform);
        let app = Application::with_platform(platform.clone()).run_embedded(launch);
        let cx = app.to_async();
        // After `launch`, so the app hears links that came before it (held by the shell) once it is set up.
        let (hook, urls_cx) = (self.hooks.urls_opened, cx.clone());
        platform.on_open_urls(Box::new(move |urls| {
            urls_cx
                .spawn(async move |cx| cx.update(|cx| hook(cx, urls)))
                .detach();
        }));
        let locales_changed = self.hooks.locales_changed;
        app.update(|cx| locales_changed(cx, locales.to_vec()));
        *self.app.borrow_mut() = AppState::Running {
            cx,
            app: Rc::new(app),
            fonts,
        };
        // GPUI launched after onStart (and usually onResume): tell its observers what they missed.
        let phases = self.shell.lifecycle.borrow().launch_phases();
        for &phase in phases {
            self.shell
                .callbacks
                .app_lifecycle
                .with(|callback| callback(phase));
        }
    }

    /// The app's locales now (a configuration change, or a recreated Activity's surface): the per-language font
    /// order follows them. If it moved, GPUI drops the font ids and line layouts it cached with the old order and
    /// redraws. Before launch there is nothing to do: the first surface brings the locales.
    fn follow_locales(&self, locales: &[String]) {
        // Cloned so the borrow ends before GPUI runs: code inside `update` may reach `self.app` again.
        let (app, fonts) = match &*self.app.borrow() {
            AppState::NotStarted | AppState::Running { fonts: None, .. } => return,
            AppState::Running {
                app,
                fonts: Some(fonts),
                ..
            } => (app.clone(), fonts.clone()),
        };
        if fonts.set_locales(locales) {
            let locales_changed = self.hooks.locales_changed;
            app.update(|cx| {
                cx.text_system().invalidate_fonts();
                cx.refresh_windows();
                locales_changed(cx, locales.to_vec());
            });
        }
    }

    /// The OS layout direction Java resolved (`nativeLayoutDirection`): stored on the shell for the
    /// launch to read ([`crate::layout_direction`]); when it moved and GPUI runs, the app's
    /// [`LayoutDirectionChanged`] hook hears it on the next looper turn, as a touch slop change does.
    /// Before launch there is nothing to do: the launch reads the stored value.
    fn follow_layout_direction(&self, rtl: bool) {
        if self.shell.layout_direction_rtl.replace(Some(rtl)) == Some(rtl) {
            return;
        }
        log::info!(
            "parallax: OS layout direction is now {}",
            if rtl { "RTL" } else { "LTR" }
        );
        let AppState::Running { cx, .. } = &*self.app.borrow() else {
            return;
        };
        let hook = self.hooks.layout_direction_changed;
        cx.spawn(async move |cx| cx.update(|cx| hook(cx, rtl)))
            .detach();
    }
}

/// The app's locales from Java: BCP-47 tags, comma-separated, preference order (`LocaleList.toLanguageTags()`),
/// per-app locales on API 33+ included, which the system property cosmic-text reads lacks. Unreadable: none (logged),
/// so the fonts keep fonts.xml order.
fn locales(env: &mut JNIEnv, tags: &JString) -> Vec<String> {
    if tags.is_null() {
        return Vec::new();
    }
    match env.get_string(tags) {
        Ok(tags) => String::from(tags)
            .split(',')
            .filter(|tag| !tag.is_empty())
            .map(str::to_string)
            .collect(),
        Err(error) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            log::error!("parallax: unreadable locales, fonts keep fonts.xml order: {error}");
            Vec::new()
        }
    }
}

thread_local! {
    // Clippy flags even the `const` form here (a false positive on this toolchain).
    #[allow(clippy::missing_const_for_thread_local)]
    static HOST: OnceCell<MainThreadHost> = const { OnceCell::new() };
}

/// The shell [`crate::current_platform`] binds to, or [`Error::NotLoaded`] off the main thread or before `on_load`.
pub(crate) fn shell() -> Result<Rc<Shell>, Error> {
    HOST.with(|host| host.get().map(|host| host.shell.clone()))
        .ok_or(Error::NotLoaded)
}

/// Called from the app's `JNI_OnLoad` (generated by [`crate::android_main!`]): logging, natives, host.
///
/// # Safety
/// `vm` must be the `JavaVM` pointer the JVM passed to `JNI_OnLoad`, on the thread that loaded the library.
pub unsafe fn on_load(
    vm: *mut jni::sys::JavaVM,
    launch: fn(&mut App),
    open_window: fn(&mut App),
    hooks: Hooks,
) -> jint {
    // SAFETY: the caller passes the JVM's own pointer (see # Safety).
    let installed = unsafe { JavaVM::from_raw(vm) }
        .map_err(Error::Jni)
        .and_then(|vm| install(vm, launch, open_window, hooks));
    match installed {
        Ok(()) => JNI_VERSION_1_6,
        Err(error) => {
            log::error!("parallax: cannot load: {error}");
            JNI_ERR
        }
    }
}

/// Logging, natives and the host, once per process: the first call's functions stay.
pub(crate) fn install(
    vm: JavaVM,
    launch: fn(&mut App),
    open_window: fn(&mut App),
    hooks: Hooks,
) -> Result<(), Error> {
    if shell().is_ok() {
        return Ok(());
    }
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("parallax"),
    );
    // A panic in a JNI callback aborts; without this hook its message goes to stderr, which Android discards.
    std::panic::set_hook(Box::new(|info| log::error!("parallax: panic: {info}")));
    vm.get_env()?
        .register_native_methods(VIEW_CLASS, &natives())?;
    HOST.with(|host| {
        host.get_or_init(|| MainThreadHost {
            shell: Rc::new(Shell::new(vm)),
            app: RefCell::new(AppState::NotStarted),
            launch,
            open_window,
            hooks,
        });
    });
    Ok(())
}

fn with_host(f: impl FnOnce(&MainThreadHost)) {
    HOST.with(|host| match host.get() {
        Some(host) => f(host),
        None => log::error!("parallax: JNI call before JNI_OnLoad or off the main thread"),
    });
}

/// [`with_host`] for an event from `activity`'s view, which goes to that Activity's window: the one rule for
/// surface, frame, inset, touch, key and text-input events. Dropped once the Activity is destroyed.
fn with_window(activity: jint, f: impl FnOnce(&MainThreadHost, &ActivityWindow)) {
    with_host(|host| match host.shell.window(ActivityId(activity)) {
        Some(window) => f(host, &window),
        None => log::warn!("parallax: event from destroyed Activity {activity} ignored"),
    });
}

/// `tags`: the app's locales ([`locales`]). The first surface starts the platform with them; a later one brings the
/// current ones ([`MainThreadHost::follow_locales`]). An Activity's first surface asks the app for its window
/// ([`MainThreadHost::request_window`]).
extern "system" fn surface_created(
    mut env: JNIEnv,
    _class: JClass,
    activity: jint,
    surface: JObject,
    density: jfloat,
    touch_slop: jint,
    refresh_rate: jfloat,
    tags: JString,
) {
    let locales = locales(&mut env, &tags);
    // SAFETY: `env` and `surface` are this call's live JNI arguments; fromSurface returns a new reference or null.
    let raw = unsafe {
        ndk_sys::ANativeWindow_fromSurface(env.get_raw().cast(), surface.as_raw().cast())
    };
    let Some(native) = NativeWindow::from_acquired(raw) else {
        log::error!("parallax: surfaceCreated without a native window");
        return;
    };
    // A destroyed Activity's window is released on return, unused.
    with_window(activity, |host, window| {
        let size = native.size();
        host.rescale_and_notify(window, density, touch_slop);
        window.set_display(size, refresh_rate);
        window.handle(SurfaceEvent::Created {
            window: native,
            size,
        });
        host.follow_locales(&locales);
        if window.gpui_step(GpuiEvent::FirstSurface) == GpuiEffect::RequestWindow {
            host.request_window(window, &locales);
        }
    });
}

extern "system" fn surface_changed(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    width: jint,
    height: jint,
    density: jfloat,
    touch_slop: jint,
) {
    with_window(activity, |host, window| {
        let refresh_rate = window.metrics.get().refresh_rate;
        let size = size(DevicePixels(width), DevicePixels(height));
        host.rescale_and_notify(window, density, touch_slop);
        window.set_display(size, refresh_rate);
        window.handle(SurfaceEvent::Resized { size });
    });
}

extern "system" fn surface_destroyed(_env: JNIEnv, _class: JClass, activity: jint) {
    with_window(activity, |_, window| {
        window.handle(SurfaceEvent::Destroyed { at: Instant::now() })
    });
}

/// `ParallaxActivity.onCreate`: a new live Activity with its own window, which GPUI opens on its first surface;
/// Java tags its events with the returned id. `platform_plugin` is the Activity's `PlatformPlugin`. Without a host
/// there is no id to give: `onCreate` gets an `IllegalStateException`.
extern "system" fn activity_created(
    mut env: JNIEnv,
    _class: JClass,
    platform_plugin: JObject,
) -> jint {
    let created = env
        .new_global_ref(platform_plugin)
        .map_err(Error::Jni)
        .and_then(|platform_plugin| {
            let shell = shell()?;
            shell.lifecycle(ShellEvent::Create { platform_plugin });
            Ok(shell.lifecycle.borrow().newest())
        });
    let why = match created {
        Ok(Some(activity)) => return activity.0,
        Ok(None) => "the lifecycle handed out no id".to_string(),
        Err(error) => error.to_string(),
    };
    log::error!("parallax: cannot create the Activity: {why}");
    if let Err(error) = env.throw_new("java/lang/IllegalStateException", &why) {
        log::error!("parallax: cannot throw to onCreate: {error}");
    }
    0
}

/// `ParallaxActivity`'s lifecycle, focus and memory callbacks: its id, an `EVENT_*` code and its value. The
/// lifecycle itself decides what a callback from a covered or destroyed Activity does.
extern "system" fn activity_event(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    code: jint,
    value: jint,
) {
    match Callback::from_java(code, value) {
        Some(callback) => with_host(|host| {
            host.shell
                .lifecycle(ShellEvent::From(ActivityId(activity), callback))
        }),
        None => log::error!("parallax: unknown Activity event {code} ({value})"),
    }
}

/// `ParallaxActivity`'s back callback (registered while the app handles back): a `BACK_*` step and the `BackEvent`'s
/// touch in view pixels (NaN for none), progress and swipe edge. GPUI's `BackGestureEvent` has no edge: the edge is
/// the touch's side of the window, which parallax-motion's navigator reads from the start position by the same rule,
/// so it is not passed on.
extern "system" fn back_gesture(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    step: jint,
    touch_x: jfloat,
    touch_y: jfloat,
    progress: jfloat,
    _swipe_edge: jint,
) {
    with_window(activity, |host, window| {
        let density = window.metrics.get().density;
        let touch = (!touch_x.is_nan() && !touch_y.is_nan())
            .then(|| point(px(touch_x / density), px(touch_y / density)));
        let swipe = predictive_back::Swipe { touch, progress };
        let Some(callback) = predictive_back::BackCallback::from_java(step, swipe) else {
            log::error!("parallax: unknown back step {step}");
            return;
        };
        if window.back_gesture(callback) {
            log::info!("parallax: nobody handles back in Activity {activity}");
            host.shell.finish_activity(window);
        }
    });
}

/// The view's light/dark setting (`SystemColors.isDarkMode`), from its constructor and `onConfigurationChanged`
/// (the manifest handles `uiMode`, so the Activity lives on): that Activity's window's appearance.
extern "system" fn color_scheme(_env: JNIEnv, _class: JClass, activity: jint, dark: jboolean) {
    let appearance = match dark {
        JNI_FALSE => WindowAppearance::Light,
        _ => WindowAppearance::Dark,
    };
    with_window(activity, |_, window| window.follow_appearance(appearance));
}

/// The view's resolved OS layout direction (`ParallaxViewDelegate.isRtl`), from its constructor and each
/// configuration change: the app's setting, not one Activity's ([`MainThreadHost::follow_layout_direction`]).
extern "system" fn layout_direction(_env: JNIEnv, _class: JClass, _activity: jint, rtl: jboolean) {
    with_host(|host| host.follow_layout_direction(rtl != JNI_FALSE));
}

/// `UiModeManager`'s contrast listener (`SystemColors.watchContrast`): the contrast level is no configuration change,
/// so GPUI's appearance observers (parallax-platform's system colours) hear it here.
extern "system" fn contrast_changed(_env: JNIEnv, _class: JClass, activity: jint) {
    with_window(activity, |_, window| window.appearance_changed());
}

/// The view's `onConfigurationChanged` (the manifest handles `locale|layoutDirection` itself, as Flutter's does):
/// the app's locales, which may not have changed. From any live Activity's view: locales are the app's, not one
/// Activity's, and an unchanged order costs nothing.
/// `ParallaxStartWithoutWindow`: a Service, receiver or Worker needs the app running with no Activity
/// ([`MainThreadHost::start_without_window`]). `tags`: the app's locales ([`locales`]).
extern "system" fn start_without_window(mut env: JNIEnv, _class: JClass, tags: JString) {
    let locales = locales(&mut env, &tags);
    with_host(|host| host.start_without_window(&locales));
}

/// `ParallaxActivity.onCreate` and `ParallaxStartWithoutWindow`: the app's `Application`, kept as a global ref for
/// the process's life ([`Shell::application`]). The first one stays: a process has one `Application`.
extern "system" fn application_context(env: JNIEnv, _class: JClass, application: JObject) {
    // Sound to keep for the process's life: a global ref stays valid until released, and the `Application` it holds
    // is never destroyed while the process runs, so it never points at a dead Context, nor leaks one (unlike an
    // Activity's).
    let global = match env.new_global_ref(&application) {
        Ok(global) => global,
        Err(error) => return log::error!("parallax: cannot hold the Application: {error}"),
    };
    with_host(|host| {
        let _ = host.shell.application.set(global);
    });
}

/// `ParallaxActivity`: its intent is a link (`ACTION_VIEW` with data), at its create or a new intent. GPUI's
/// `on_open_urls` hears it, or the shell holds it until GPUI starts ([`Shell::open_urls`]).
extern "system" fn open_url(mut env: JNIEnv, _class: JClass, url: JString) {
    let url = match env.get_string(&url) {
        Ok(url) => String::from(url),
        Err(error) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            return log::error!("parallax: unreadable link: {error}");
        }
    };
    with_host(|host| host.shell.open_urls(vec![url]));
}

extern "system" fn locales_changed(
    mut env: JNIEnv,
    _class: JClass,
    _activity: jint,
    tags: JString,
) {
    let locales = locales(&mut env, &tags);
    with_host(|host| host.follow_locales(&locales));
}

/// `AccessibilityInfoModule`: the two animation scales' raw `Settings.Global` strings (null when never written), on
/// each Activity's create and resume and when either changes. The app's settings, not one Activity's. GPUI hears
/// only a change ([`Shell::follow_accessibility_display`]).
extern "system" fn accessibility_settings(
    mut env: JNIEnv,
    _class: JClass,
    transition_animation_scale: JString,
    animator_duration_scale: JString,
) {
    let mut read = |scale: &JString| -> Option<String> {
        if scale.is_null() {
            return None;
        }
        env.get_string(scale)
            .map(String::from)
            .inspect_err(|error| log::error!("parallax: unreadable animation scale: {error}"))
            .ok()
    };
    let (transition, animator) = (
        read(&transition_animation_scale),
        read(&animator_duration_scale),
    );
    let settings = crate::accessibility::settings(transition.as_deref(), animator.as_deref());
    with_host(|host| host.shell.follow_accessibility_display(settings));
}

/// The view's font scale (`Configuration.fontScale`), when it is made and on every configuration change, as
/// Flutter's `FlutterView.sendUserSettingsToFlutter` sends `textScaleFactor`. The app's setting, not one Activity's.
/// GPUI hears only a change ([`Shell::follow_text_scale`]).
extern "system" fn text_scale_factor(_env: JNIEnv, _class: JClass, font_scale: jfloat) {
    match crate::accessibility::text_scale_factor(font_scale) {
        Some(factor) => with_host(|host| host.shell.follow_text_scale(factor)),
        None => {
            log::error!("parallax: font scale {font_scale} is not a scale; text scale unchanged")
        }
    }
}

/// Every vsync: GPUI draws if anything changed, and the reply says whether Java posts the next one
/// (the loop parks while GPUI is idle, [`crate::frame_demand`]). Java then asks for GPUI's framework
/// calls ([`framework_calls`]) and runs them after this returns, outside GPUI's draw.
extern "system" fn frame(_env: JNIEnv, _class: JClass, activity: jint) -> jboolean {
    let mut keep = false;
    with_window(activity, |_, window| keep = window.frame());
    keep.into()
}

/// GPUI's pending calls to Java in Flutter's channel encoding, by channel ([`ActivityWindow::framework_calls`]), or null
/// when there are none. Java asks after each frame and right after `KeyboardManager` handled a key event: a key GPUI
/// edits the field with reaches Java's mirror before the IME's next call (Gboard sends DEL as a key, then may commit
/// text before the next vsync). A pull, not a call into Java: a haptic fires from a GPUI timer, where Rust holds no
/// Java frame to call through.
extern "system" fn framework_calls(env: JNIEnv, _class: JClass, activity: jint) -> jstring {
    let mut calls = None;
    with_window(activity, |_, window| calls = window.framework_calls());
    match calls.map(|calls| env.new_string(calls.to_string())) {
        Some(Ok(calls)) => calls.into_raw(),
        Some(Err(error)) => {
            log::error!("parallax: framework calls dropped: {error}");
            std::ptr::null_mut()
        }
        None => std::ptr::null_mut(),
    }
}

/// `TextInputChannel.updateEditingState`: Java's editing state after an IME edit (UTF-16 offsets, -1 for none).
extern "system" fn update_editing_state(
    mut env: JNIEnv,
    _class: JClass,
    activity: jint,
    text: JString,
    selection_start: jint,
    selection_end: jint,
    composing_start: jint,
    composing_end: jint,
) {
    let text = match env.get_string(&text) {
        Ok(text) => String::from(text),
        Err(error) => {
            log::error!("parallax: unreadable editing state: {error}");
            return;
        }
    };
    let state = EditingState::from_java(
        text,
        (selection_start, selection_end),
        (composing_start, composing_end),
    );
    with_window(activity, |_, window| window.update_editing_state(state));
}

/// `TextInputChannel`'s performAction family: the IME's editor action, by Flutter's name. One rule for every
/// action until GPUI has an action table: it is Enter ([`ActivityWindow::perform_action`]), so the name is not read.
extern "system" fn perform_action(_env: JNIEnv, _class: JClass, activity: jint, _action: JString) {
    with_window(activity, |_, window| window.perform_action());
}

/// `TextInputChannel.boundsForRange`: GPUI's bounds of a UTF-16 range in view pixels, into `ltrb`.
extern "system" fn bounds_for_range(
    env: JNIEnv,
    _class: JClass,
    activity: jint,
    start: jint,
    end: jint,
    ltrb: JFloatArray,
) -> jboolean {
    let (Ok(start), Ok(end)) = (usize::try_from(start), usize::try_from(end)) else {
        return JNI_FALSE;
    };
    if start > end {
        return JNI_FALSE;
    }
    let mut bounds = None;
    with_window(activity, |_, window| {
        bounds = window.bounds_for_range(start..end)
    });
    let Some(bounds) = bounds else {
        return JNI_FALSE;
    };
    match env.set_float_array_region(&ltrb, 0, &bounds) {
        Ok(()) => JNI_TRUE,
        Err(error) => {
            log::error!("parallax: cannot write the range bounds: {error}");
            JNI_FALSE
        }
    }
}

/// `ParallaxActivity.onCreate`, once `activity`'s view exists: the `NativeViews` that places its native views.
extern "system" fn view_created(
    env: JNIEnv,
    _class: JClass,
    activity: jint,
    native_views: JObject,
) {
    // Two global refs to the one Java object: NativeViews keeps its own, the frame waker calls
    // wakeFrames on the other, possibly off the main thread.
    let created = (
        env.new_global_ref(&native_views),
        env.new_global_ref(native_views),
    );
    match created {
        (Ok(native_views), Ok(wake_host)) => with_window(activity, |_, window| {
            window.native_views.created(native_views);
            window.frame_waker.set_host(wake_host);
        }),
        _ => log::error!("parallax: Activity {activity} shows no native views"),
    }
}

/// `NativeViewTouchDispatcher`, on a touch down at `(x, y)` view pixels: the handle of the native view GPUI shows
/// topmost there, unless its touches are GPUI's (`NativeViewPointerInput::PageOnly`), else -1.
extern "system" fn hit_test_native_view(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    x: jfloat,
    y: jfloat,
) -> jint {
    let mut handle = -1;
    with_window(activity, |_, window| handle = window.native_view_at(x, y));
    handle
}

/// `NativeViewTouchDispatcher`, on a wheel turn at `(x, y)` view pixels: the handle of the native view that has the
/// scroll it is part of, else -1. The deltas have GPUI's signs; only their direction counts.
extern "system" fn native_view_having_scroll(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    x: jfloat,
    y: jfloat,
    delta_x: jfloat,
    delta_y: jfloat,
) -> jint {
    let mut handle = -1;
    with_window(activity, |_, window| {
        handle = window.native_view_having_scroll(x, y, point(px(delta_x), px(delta_y)));
    });
    handle
}

/// `NativeViews`, after Android focus moved into the native view `native_view` without GPUI asking: GPUI focuses its
/// handle. From the main looper, never from inside a GPUI update.
extern "system" fn focus_native_view(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    native_view: jint,
) {
    with_window(activity, |_, window| window.focus_native_view(native_view));
}

/// `NativeViews`, after Tab went past an end of the native view `native_view`. From the main looper, as above.
extern "system" fn leave_native_view(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    native_view: jint,
    past_last_part: jboolean,
) {
    let exit = match past_last_part {
        0 => NativeViewFocusExit::BeforeFirstPart,
        _ => NativeViewFocusExit::PastLastPart,
    };
    with_window(activity, |_, window| {
        window.leave_native_view(native_view, exit)
    });
}

/// `NativeViews`, after Android focus moved: whether a View of the app around an island has it. From the main looper,
/// as above.
extern "system" fn host_view_focused(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    focused: jboolean,
) {
    with_window(activity, |host, window| {
        let was_active = host.shell.is_active(window);
        window.focus_owner.set(match focused {
            0 => FocusOwner::Window,
            _ => FocusOwner::HostApp,
        });
        let active = host.shell.is_active(window);
        if was_active != active {
            (window.callbacks.active_status).with(|callback| callback(active));
        }
    });
}

/// The ported `AndroidTouchProcessor` hands over Flutter's pointer data packet: the first `position` bytes of
/// a direct `ByteBuffer`, from `activity`'s view. `native_view`: the handle of the native view that has its touches
/// too, or -1; returns whether GPUI has won one of them.
extern "system" fn dispatch_pointer_data_packet(
    env: JNIEnv,
    _class: JClass,
    activity: jint,
    buffer: JByteBuffer,
    position: jint,
    native_view: jint,
) -> jboolean {
    let address = env.get_direct_buffer_address(&buffer);
    let capacity = env.get_direct_buffer_capacity(&buffer);
    let (address, length) = match (address, capacity, usize::try_from(position)) {
        (Ok(address), Ok(capacity), Ok(length)) if length <= capacity => (address, length),
        (address, capacity, _) => {
            log::error!(
                "parallax: unreadable pointer data packet: position {position}, capacity {capacity:?}, \
                 address {:?}",
                address.map(|_| ())
            );
            return JNI_FALSE;
        }
    };
    // SAFETY: `buffer` is a live direct buffer for this call, `length` is within its capacity, and Java does
    // not touch it until this call returns (AndroidTouchProcessor allocates one per event).
    let packet = unsafe { std::slice::from_raw_parts(address.cast_const(), length) };
    let mut won = false;
    with_window(activity, |_, window| {
        won = window.pointer(packet, native_view)
    });
    won.into()
}

/// The ported `KeyEmbedderResponder` hands over one Flutter key data packet from `activity`'s view: the whole
/// direct `ByteBuffer`, and the Android event's `isCanceled()` and `getMetaState()` (Parallax's addition: key data has
/// no field for them).
/// Returns whether GPUI handled it; Java then redispatches unhandled keys (and a destroyed Activity's) to Android.
extern "system" fn dispatch_key_data(
    env: JNIEnv,
    _class: JClass,
    activity: jint,
    packet: JByteBuffer,
    canceled: jboolean,
    meta_state: jint,
) -> jboolean {
    let extras = keys::KeyEventExtras {
        canceled: canceled != JNI_FALSE,
        meta_state,
    };
    let (address, length) = match (
        env.get_direct_buffer_address(&packet),
        env.get_direct_buffer_capacity(&packet),
    ) {
        (Ok(address), Ok(length)) => (address, length),
        (address, length) => {
            log::error!(
                "parallax: unreadable key data packet: capacity {length:?}, address {:?}",
                address.map(|_| ())
            );
            return JNI_FALSE;
        }
    };
    // SAFETY: `packet` is a live direct buffer for this call, `length` is its capacity, and Java does not touch
    // it until this call returns (KeyData.toBytes allocates one per event).
    let packet = unsafe { std::slice::from_raw_parts(address.cast_const(), length) };
    let mut handled = false;
    with_window(activity, |_, window| handled = window.key(packet, extras));
    if handled { JNI_TRUE } else { JNI_FALSE }
}

#[allow(
    clippy::too_many_arguments,
    reason = "the JNI signature: the Activity, its scale and two edge sets"
)]
extern "system" fn insets(
    _env: JNIEnv,
    _class: JClass,
    activity: jint,
    density: jfloat,
    touch_slop: jint,
    safe_left: jint,
    safe_top: jint,
    safe_right: jint,
    safe_bottom: jint,
    ime_left: jint,
    ime_top: jint,
    ime_right: jint,
    ime_bottom: jint,
) {
    let edges = |left, top, right, bottom| Edges {
        top: DevicePixels(top),
        right: DevicePixels(right),
        bottom: DevicePixels(bottom),
        left: DevicePixels(left),
    };
    with_window(activity, |host, window| {
        // A density change keeps the surface's pixel size, so no surfaceChanged brings it: GPUI's scale changes here.
        let density_changed = host.rescale_and_notify(window, density, touch_slop);
        window.set_insets(
            edges(safe_left, safe_top, safe_right, safe_bottom),
            edges(ime_left, ime_top, ime_right, ime_bottom),
        );
        if density_changed {
            window.resized();
        }
    });
}

/// An alert's answer, React Native's `(action, which)` ([`services::dialog_result`]).
extern "system" fn dialog_result(
    mut env: JNIEnv,
    _class: JClass,
    token: jint,
    action: JString,
    which: jint,
) {
    let action = match env.get_string(&action) {
        Ok(action) => String::from(action),
        Err(error) => return log::error!("parallax: alert answer unreadable: {error}"),
    };
    with_host(|host| services::dialog_result(&host.shell, token, &action, which));
}

/// A file prompt's answer: paths, or both null for a cancel, or an error message ([`services::paths_result`]).
extern "system" fn paths_result(
    mut env: JNIEnv,
    _class: JClass,
    token: jint,
    paths: JObjectArray,
    error: JString,
) {
    let paths = services::paths_from_java(&mut env, &paths, &error)
        .unwrap_or_else(|error| Err(format!("unreadable answer: {error}")));
    with_host(|host| services::paths_result(&host.shell, token, paths));
}

/// The platform's callbacks, not a window's: `Platform::on_app_lifecycle` and `on_memory_warning`.
#[derive(Default)]
pub(crate) struct AppCallbacks {
    pub(crate) app_lifecycle: Slot<dyn FnMut(AppLifecyclePhase)>,
    pub(crate) memory_warning: Slot<dyn FnMut()>,
    pub(crate) accessibility_display_change: Slot<dyn FnMut(AccessibilityDisplaySettings)>,
    pub(crate) text_scale_change: Slot<dyn FnMut()>,
}

/// What [`Shell::lifecycle`] takes: a lifecycle event, with the Java objects that come with it. `onCreate` brings the
/// new Activity's `PlatformPlugin`, which its window keeps (the clipboard, [`ActivityWindow::platform_plugin`]).
enum ShellEvent {
    Create { platform_plugin: GlobalRef },
    From(ActivityId, Callback),
}

/// The app as Android sees it: its Activities and their windows, one each. Main thread only.
pub(crate) struct Shell {
    /// The JVM that loaded the app: the text system calls Java through it to draw emoji.
    pub(crate) vm: JavaVM,
    pub(crate) lifecycle: RefCell<Lifecycle>,
    /// Shared by every window's renderer, as on GPUI's other wgpu platforms.
    gpu: GpuContext,
    /// Picks the renderer's backend order ([`crate::backend`]); `ro.hardware` never changes, so it is read once.
    device: Device,
    /// Each live Activity's window. Its keys are derived from `lifecycle` after every transition, in
    /// [`Shell::lifecycle`] only: the live Activity a `Create` adds gets a window, one the lifecycle no longer holds
    /// loses its window (and its GPUI window closes).
    windows: RefCell<BTreeMap<ActivityId, Rc<ActivityWindow>>>,
    /// The Activities whose window the app was asked for, first first, until it had its turn to open
    /// ([`MainThreadHost::request_window`]).
    asked: RefCell<VecDeque<ActivityId>>,
    pub(crate) callbacks: AppCallbacks,
    /// As Java last sent them; GPUI's app reads them when it starts, after the first Activity's create.
    pub(crate) accessibility_display: Cell<AccessibilityDisplaySettings>,
    /// GPUI's text scale factor: the font scale Java last sent (1 until it does).
    pub(crate) text_scale: Cell<f32>,
    /// The OS layout direction Java last resolved (`true` is RTL; `None` until a view reports one):
    /// the launch reads it ([`crate::layout_direction`]).
    pub(crate) layout_direction_rtl: Cell<Option<bool>>,
    /// Prompts and file prompts Java has not answered yet ([`crate::services`]).
    pub(crate) requests: Requests,
    /// Where links that opened the app go ([`Shell::open_urls`]).
    links: RefCell<Links>,
    /// The app's `Application` (`getApplicationContext`, never an Activity), for the process's life: set by the first
    /// Activity's create or by `ParallaxStartWithoutWindow`, so [`crate::with_application`] reaches Java with no
    /// Activity (docs/run-without-a-window.md).
    pub(crate) application: OnceCell<GlobalRef>,
}

/// Where links that opened the app go: held until GPUI listens (`Platform::on_open_urls`), since an Activity's create
/// brings its link before GPUI starts, then to GPUI's callback.
enum Links {
    Held(Vec<String>),
    Listening(Box<dyn FnMut(Vec<String>)>),
}

impl Shell {
    fn new(vm: JavaVM) -> Self {
        Self {
            vm,
            lifecycle: RefCell::new(Lifecycle::Loaded),
            gpu: Rc::new(RefCell::new(None)),
            device: renderer::device(),
            windows: RefCell::new(BTreeMap::new()),
            asked: RefCell::default(),
            callbacks: AppCallbacks::default(),
            accessibility_display: Cell::new(crate::accessibility::settings(None, None)),
            text_scale: Cell::new(1.0),
            layout_direction_rtl: Cell::new(None),
            requests: Requests::default(),
            links: RefCell::new(Links::Held(Vec::new())),
            application: OnceCell::new(),
        }
    }

    /// Links that opened the app: to GPUI's callback, or held for it (`Held → Held`). From a JNI call on a looper turn
    /// of its own, never inside GPUI. The callback runs with the state taken out, so it may set a new one.
    pub(crate) fn open_urls(&self, urls: Vec<String>) {
        let taken = self.links.replace(Links::Held(Vec::new()));
        match taken {
            Links::Held(mut held) => {
                held.extend(urls);
                self.links.replace(Links::Held(held));
            }
            Links::Listening(mut callback) => {
                callback(urls);
                let mut links = self.links.borrow_mut();
                // A callback GPUI set while this one ran wins.
                if matches!(&*links, Links::Held(_)) {
                    *links = Links::Listening(callback);
                }
            }
        }
    }

    /// GPUI listens for links (`Held → Listening`): the held ones go to it at once. Set again: the new one listens.
    pub(crate) fn listen_for_urls(&self, mut callback: Box<dyn FnMut(Vec<String>)>) {
        if let Links::Held(held) = self.links.replace(Links::Held(Vec::new()))
            && !held.is_empty()
        {
            callback(held);
        }
        self.links.replace(Links::Listening(callback));
    }

    /// Java's latest settings: GPUI's callback runs when they moved. From a looper turn of its own (a `ContentObserver`
    /// or an Activity callback), never inside GPUI, so the callback runs at once.
    fn follow_accessibility_display(&self, settings: AccessibilityDisplaySettings) {
        if self.accessibility_display.replace(settings) != settings {
            log::info!("parallax: accessibility display settings: {settings:?}");
            self.callbacks
                .accessibility_display_change
                .with(|callback| callback(settings));
        }
    }

    /// Java's font scale: GPUI's callback runs when it moved. From a configuration change or a new view, never inside
    /// GPUI, so the callback runs at once.
    fn follow_text_scale(&self, factor: f32) {
        if self.text_scale.replace(factor) != factor {
            log::info!("parallax: text scale factor {factor}");
            self.callbacks.text_scale_change.with(|callback| callback());
        }
    }

    /// Calls `method` (JNI signature `sig`) on `window`'s Java `PlatformPlugin` (Flutter's, ported), now: a
    /// synchronous JNI call on the main thread, as the clipboard's are. A Java exception becomes an error and is
    /// cleared.
    fn call_platform_plugin(
        &self,
        window: &ActivityWindow,
        method: &str,
        sig: &str,
        args: &[JValue],
    ) -> jni::errors::Result<()> {
        self.vm.get_env().and_then(|mut env| {
            let result = env.with_local_frame(4, |env| {
                env.call_method(window.platform_plugin.as_obj(), method, sig, args)
                    .map(drop)
            });
            if result.is_err() && env.exception_check()? {
                env.exception_clear()?;
            }
            result
        })
    }

    /// Finishes `window`'s Activity through `PlatformPlugin.popSystemNavigator`: the app closed its window, or nobody
    /// handled back. `finish` only schedules the Activity's destruction, so nothing re-enters GPUI.
    pub(crate) fn finish_activity(&self, window: &ActivityWindow) {
        match self.call_platform_plugin(window, "popSystemNavigator", "()V", &[]) {
            Ok(()) => log::info!("parallax: Activity {} finishes", window.activity.0),
            Err(error) => log::error!(
                "parallax: cannot finish Activity {}: {error}",
                window.activity.0
            ),
        }
    }

    /// `PlatformPlugin.setFrameworkHandlesBack`: the Activity registers its back callback while the app handles back
    /// (docs/android-predictive-back.md). Registering calls nothing back, so nothing re-enters GPUI.
    pub(crate) fn set_framework_handles_back(&self, window: &ActivityWindow, handles: bool) {
        let args = [JValue::Bool(u8::from(handles))];
        match self.call_platform_plugin(window, "setFrameworkHandlesBack", "(Z)V", &args) {
            Ok(()) => log::debug!(
                "parallax: Activity {} handles back: {handles}",
                window.activity.0
            ),
            Err(error) => log::error!(
                "parallax: cannot set Activity {}'s back callback: {error}",
                window.activity.0
            ),
        }
    }

    /// The Activity window GPUI's `handle` is; `None` for one no live Activity shows.
    pub(crate) fn window_for(&self, handle: AnyWindowHandle) -> Option<Rc<ActivityWindow>> {
        self.windows
            .borrow()
            .values()
            .find(|window| window.gpui_handle() == Some(handle))
            .cloned()
    }

    /// Activity `id`'s window; `None` once it is destroyed.
    pub(crate) fn window(&self, id: ActivityId) -> Option<Rc<ActivityWindow>> {
        self.windows.borrow().get(&id).cloned()
    }

    /// The most recently created Activity's window: the one whose metrics stand for the display.
    pub(crate) fn newest_window(&self) -> Option<Rc<ActivityWindow>> {
        self.windows.borrow().values().next_back().cloned()
    }

    /// GPUI's active window: the resumed, focused Activity's, once open.
    pub(crate) fn active_window(&self) -> Option<AnyWindowHandle> {
        let active = self.lifecycle.borrow().active()?;
        self.window(active)?.gpui_handle()
    }

    /// Whether `window` is active: its Activity is, and no field of the app around it has Android focus.
    pub(crate) fn is_active(&self, window: &ActivityWindow) -> bool {
        match window.focus_owner.get() {
            FocusOwner::Window => self.lifecycle.borrow().is_active(window.activity),
            FocusOwner::HostApp => false,
        }
    }

    /// GPUI's visibility of `window`: its Activity's, and an island's only while the page shows it.
    pub(crate) fn visibility(&self, window: &ActivityWindow) -> WindowVisibility {
        match window.sight.get() {
            WindowVisibility::Visible => self.lifecycle.borrow().visibility(window.activity),
            hidden => hidden,
        }
    }

    /// Opens the window the app was asked for: the Activity it is for ([`MainThreadHost::request_window`]), the first
    /// asked (GPUI opens windows in the order they were asked for, in turns of their own), else, for an app that takes
    /// longer, the newest waiting for one. Android opens no window without an Activity, and the first asked being gone
    /// opens none either: the next Activity's window is the next request's.
    pub(crate) fn open_window(
        &self,
        handle: AnyWindowHandle,
        dynamic_range: gpui::DynamicRange,
    ) -> Result<(Rc<ActivityWindow>, Arc<dyn PlatformAtlas>), Error> {
        // Past those with a window already: their app opened one more than it was asked for.
        let asked = std::iter::from_fn(|| self.asked.borrow_mut().pop_front())
            .map(|activity| self.window(activity))
            .find(|window| window.as_ref().is_none_or(|window| window.is_requested()));
        let window = match asked {
            Some(asked) => asked,
            None => {
                let windows = self.windows.borrow();
                let waiting = windows.values().rev().find(|window| window.is_requested());
                waiting.cloned()
            }
        }
        .ok_or(Error::NoActivityForWindow)?;
        let atlas = window.open(handle, dynamic_range)?;
        log::info!("parallax: window opened for Activity {}", window.activity.0);
        Ok((window, atlas))
    }

    /// Feeds one Activity callback through the lifecycle and tells GPUI what changed: that Activity's window first,
    /// then the app's observers, in the order `gpui_ios` uses. A new Activity gets a window; a destroyed one's
    /// window closes.
    fn lifecycle(&self, event: ShellEvent) {
        let (event, platform_plugin) = match event {
            ShellEvent::Create { platform_plugin } => {
                (ActivityEvent::Create, Some(platform_plugin))
            }
            ShellEvent::From(id, callback) => (ActivityEvent::From(id, callback), None),
        };
        let before = self.lifecycle.replace(Lifecycle::Loaded);
        let id = match event {
            ActivityEvent::From(id, _) => Some(id),
            ActivityEvent::Create => None,
        };
        let was = id.map(|id| (before.is_active(id), before.visibility(id)));
        let (next, effect) = before.next(event);
        log::info!("parallax: lifecycle {event:?}: {next:?}, {effect:?}");
        let now = id.map(|id| (next.is_active(id), next.visibility(id)));
        let runs_frames = id.is_some_and(|id| next.runs_frames(id));
        // Only `Create` brings a `PlatformPlugin`, and only it adds a live Activity: the newest.
        let created = platform_plugin.and_then(|platform_plugin| {
            let newest = next.newest()?;
            (next.contains(newest) && self.window(newest).is_none())
                .then_some((newest, platform_plugin))
        });
        *self.lifecycle.borrow_mut() = next;
        if let Some((created, platform_plugin)) = created {
            let window = ActivityWindow::new(
                created,
                self.gpu.clone(),
                self.device,
                platform_plugin,
                self.vm.get_java_vm_pointer(),
            );
            self.windows.borrow_mut().insert(created, Rc::new(window));
        }
        let window = id.and_then(|id| self.window(id));
        if let (Some(window), Some((was_active, was_visible)), Some((active, visibility))) =
            (&window, was, now)
        {
            if runs_frames {
                window.resume_frames();
            } else {
                // Paused: nobody pulls them now, and a haptic must not play late, on resume.
                window.stop_frames();
                window.haptics.borrow_mut().clear();
            }
            if was_active != active && window.focus_owner.get() == FocusOwner::Window {
                window
                    .callbacks
                    .active_status
                    .with(|callback| callback(active));
            }
            if was_visible != visibility && window.sight.get() == WindowVisibility::Visible {
                window
                    .callbacks
                    .visibility
                    .with(|callback| callback(visibility));
            }
        }
        // After the callbacks above, so a destroyed Activity's window hears it went inactive and hidden.
        let gone: Vec<Rc<ActivityWindow>> = {
            let lifecycle = self.lifecycle.borrow();
            let mut windows = self.windows.borrow_mut();
            let ids: Vec<ActivityId> = windows
                .keys()
                .copied()
                .filter(|id| !lifecycle.contains(*id))
                .collect();
            ids.iter().filter_map(|id| windows.remove(id)).collect()
        };
        for closed in gone {
            log::info!(
                "parallax: Activity {} destroyed: its window closes",
                closed.activity.0
            );
            closed.close();
        }
        match effect {
            Effect::Phases(phases) => {
                for &phase in phases {
                    self.callbacks
                        .app_lifecycle
                        .with(|callback| callback(phase));
                }
            }
            Effect::MemoryWarning => {
                self.callbacks.memory_warning.with(|callback| callback());
            }
            Effect::Nothing => {}
            Effect::Reject { why } => log::warn!("parallax: lifecycle event ignored: {why}"),
        }
    }
}
