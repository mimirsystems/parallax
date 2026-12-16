//! GPUI `Platform` and `PlatformWindow` for Android: GPUI on the main Looper, `gpui_wgpu` on the
//! `ParallaxSurfaceView` surface, Java glue in `java/`. How it fits together: `docs/android.md`.
//!
//! Apps reach it through the facade (`parallax::android_main!`, `parallax::platform`); its public items are the
//! native-view helpers, the plugins' [`jni_helpers`], [`share_text`], [`commit_saved_file`] and [`touch_slop`]. Off Android it holds only the hidden `android_main!`, which
//! expands to nothing there.

#![warn(missing_docs)]

#[cfg(any(target_os = "android", test))]
#[cfg_attr(
    not(target_os = "android"),
    allow(dead_code, reason = "host tests drive the adapter, not its JNI half")
)]
mod a11y;
#[cfg(any(target_os = "android", test))]
mod accessibility;
#[cfg(target_os = "android")]
mod activity_window;
#[cfg(any(target_os = "android", test))]
mod backend;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(
    not(target_os = "android"),
    allow(dead_code, reason = "the services that show it are Android only")
)]
mod dialog;
#[cfg(target_os = "android")]
mod dispatcher;
#[cfg(target_os = "android")]
#[doc(hidden)]
pub mod embedded;
#[cfg(any(target_os = "android", test))]
mod emoji;
#[cfg(any(target_os = "android", test))]
mod fonts;
#[cfg(any(target_os = "android", test))]
mod frame_demand;
#[cfg(any(target_os = "android", test))]
mod gpui_window;
#[cfg(any(target_os = "android", test))]
mod haptics;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(
    not(target_os = "android"),
    allow(dead_code, reason = "the window, which reads it, is Android only")
)]
mod hdr;
#[cfg(target_os = "android")]
mod host;
#[cfg(target_os = "android")]
pub mod jni_helpers;
#[cfg(any(target_os = "android", test))]
mod keys;
#[cfg(any(target_os = "android", test))]
mod lifecycle;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(
    not(target_os = "android"),
    allow(
        dead_code,
        reason = "the shell and window, which read most of it, are Android only"
    )
)]
mod metrics;
#[cfg(target_os = "android")]
mod native_view;
#[cfg(any(target_os = "android", test))]
mod native_view_placement;
#[cfg(target_os = "android")]
mod platform;
#[cfg(any(target_os = "android", test))]
mod pointer;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(
    not(target_os = "android"),
    allow(
        dead_code,
        reason = "the window that sends its gestures is Android only"
    )
)]
mod predictive_back;
#[cfg(target_os = "android")]
mod renderer;
#[cfg(target_os = "android")]
mod services;
#[cfg(any(target_os = "android", test))]
mod surface;
#[cfg(any(target_os = "android", test))]
mod text_input;
#[cfg(target_os = "android")]
mod text_system;
#[cfg(target_os = "android")]
mod window;

// Hidden: what the macro below expands to; apps call the facade's `parallax::android_main!`.
#[doc(hidden)]
#[cfg(target_os = "android")]
pub use host::{LayoutDirectionChanged, TouchSlopChanged, UrlsOpened, on_load};
/// The `jni` crate this backend is built on: what a plugin's Rust calls its Java with, inside [`with_activity`]
/// (docs/plugins.md). Tier A: its major version changes only with a new Parallax line.
#[cfg(target_os = "android")]
pub use jni;
#[cfg(target_os = "android")]
pub use native_view::{
    gpui_view_position_in_activity_content, in_surface, with_activity, with_application,
};

/// The GPU backends this device draws with, in order: its row of the backend table (`Device::backends`, Vulkan then
/// GL, GL first on emulators; docs/android.md), for a wgpu renderer of the app's own beside GPUI's (parallax-3d).
#[cfg(target_os = "android")]
pub fn gpu_backends() -> [gpui_wgpu::wgpu::Backends; 2] {
    renderer::device().backends().map(Into::into)
}

/// Declares the app's entry point on Android. Write it once in the app's `cdylib` crate:
///
/// ```ignore
/// fn launch(cx: &mut parallax::gpui::App) { /* bind keys, set globals */ }
/// fn open_window(cx: &mut parallax::gpui::App) { /* cx.open_window(...) */ }
/// parallax::android_main!(launch, open_window);
/// ```
///
/// On Android it defines `JNI_OnLoad`, which `ParallaxActivity`'s `System.loadLibrary` calls. Each
/// `ParallaxActivity` has its own GPUI window. When the first Activity's surface exists GPUI starts on the main
/// thread and runs `launch`, once per process, as desktop GPUI runs its launch; then `open_window` opens that
/// Activity's window. Every later Activity (split screen, a deep link, a relaunch after the last one was destroyed)
/// gets its window from `open_window` too, in the running app. On other targets it expands to nothing.
///
/// Use the facade's `parallax::android_main!`, as above: it applies the platform behaviour table (Android's
/// touch slop, scroll physics and velocity tracker, docs/behaviour.md) before `launch`. This crate's own
/// `parallax_android::android_main!` does not: the table lives in `parallax-platform`, which depends on this crate,
/// so without the facade GPUI keeps `GestureTuning::default()` (Flutter's iOS values) unless `launch` sets one.
///
/// The optional third argument is a `TouchSlopChanged` hook, run on its own looper turn when an Activity's view
/// reports a new device touch slop while the app runs (a density change), with that Activity's window. The facade
/// passes one that re-applies the table's row. The optional fourth is a `LayoutDirectionChanged` hook, run the
/// same way when the OS layout direction changes; the facade passes one that sets the widgets' global. The optional
/// fifth is a `UrlsOpened` hook, run the same way with links that opened the app; the facade's makes them `AppOpened`.
///
/// Hidden: apps write the facade's `parallax::android_main!`, which calls this one.
#[doc(hidden)]
#[macro_export]
macro_rules! android_main {
    ($launch:expr, $open_window:expr) => {
        $crate::android_main!($launch, $open_window, |_, _, _| {}, |_, _| {});
    };
    ($launch:expr, $open_window:expr, $touch_slop_changed:expr) => {
        $crate::android_main!($launch, $open_window, $touch_slop_changed, |_, _| {});
    };
    ($launch:expr, $open_window:expr, $touch_slop_changed:expr, $layout_direction_changed:expr) => {
        $crate::android_main!(
            $launch,
            $open_window,
            $touch_slop_changed,
            $layout_direction_changed,
            |_, _| {}
        );
    };
    (
        $launch:expr,
        $open_window:expr,
        $touch_slop_changed:expr,
        $layout_direction_changed:expr,
        $urls_opened:expr
    ) => {
        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        /// # Safety
        ///
        /// Only the JVM calls this, with its own valid `JavaVM` pointer, on the thread loading the library.
        pub unsafe extern "system" fn JNI_OnLoad(
            vm: *mut $crate::jni::sys::JavaVM,
            _reserved: *mut ::core::ffi::c_void,
        ) -> $crate::jni::sys::jint {
            // SAFETY: the JVM calls JNI_OnLoad with its own JavaVM pointer, on the thread loading the library.
            unsafe {
                $crate::on_load(
                    vm,
                    $launch,
                    $open_window,
                    $touch_slop_changed,
                    $layout_direction_changed,
                    $urls_opened,
                )
            }
        }
    };
}

#[cfg(any(target_os = "android", test))]
#[cfg_attr(
    not(target_os = "android"),
    allow(dead_code, reason = "host tests build only the pure modules")
)]
/// What can go wrong in parallax-android. More variants may come in any release.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No `android_main!` host on this thread.
    #[error(
        "parallax-android is not loaded on this thread: start the app through ParallaxActivity and android_main!"
    )]
    NotLoaded,
    /// The calling thread has no Looper.
    #[error("the calling thread has no Android Looper (GPUI must run on the main thread)")]
    NoLooper,
    /// An OS call (named) failed.
    #[error("{0} failed: {1}")]
    Os(&'static str, #[source] std::io::Error),
    /// A JNI call failed.
    #[cfg(any(target_os = "android", test))]
    #[error("JNI: {0}")]
    Jni(#[from] jni::errors::Error),
    /// GPUI asked for a window before the surface exists.
    #[error("no surface yet: GPUI opens its window once ParallaxSurfaceView has one")]
    NoSurface,
    /// No renderer backend works on this surface.
    #[error("no GPU backend in the renderer table can drive this surface")]
    NoBackend,
    /// The renderer failed.
    #[error("renderer: {0}")]
    Renderer(String),
    /// A feature Android does not have yet.
    #[error("{0} is not yet on Android")]
    NotYet(&'static str),
    /// Java sent a pointer packet of a broken length.
    #[error("pointer data packet of {0} bytes is not whole records (36 fields of 8 bytes each)")]
    PacketLength(usize),
    /// Java sent an unknown pointer change.
    #[error("pointer data packet has an unknown PointerChange {0}")]
    PointerChange(i64),
    /// Java sent an unknown pointer device kind.
    #[error("pointer data packet has an unknown PointerDeviceKind {0}")]
    PointerKind(i64),
    /// Java sent an unknown pointer signal kind.
    #[error("pointer data packet has an unknown PointerSignalKind {0}")]
    PointerSignal(i64),
    /// The system font list is not XML.
    #[error("fonts.xml: {0}")]
    FontsXml(#[source] roxmltree::Error),
    /// The system font list has the wrong root element.
    #[error("fonts.xml: root element is <{0}>, not <familyset>")]
    FontsXmlRoot(String),
    /// The system font list has a missing or invalid attribute.
    #[error("fonts.xml: <{element} {attribute}> is missing or invalid: {value:?}")]
    FontsXmlAttribute {
        /// The element's name.
        element: String,
        /// The attribute's name.
        attribute: &'static str,
        /// Its value, if any.
        value: Option<String>,
    },
    /// No font file the list names is on disk.
    #[error("no system font: the font list names no font file that is on disk")]
    NoSystemFont,
    /// No font list could be read.
    #[error("no readable font list (tried {0:?})")]
    NoFontList(&'static [&'static str]),
    /// Java sent a key packet of a broken length.
    #[error(
        "key data packet of {0} bytes does not match its header (7 fields of 8 bytes, then the character)"
    )]
    KeyPacketLength(usize),
    /// Java sent an unknown key event type.
    #[error("key data packet has an unknown KeyEventType {0}")]
    KeyEventType(i64),
    /// Java sent a key character that is not UTF-8.
    #[error("key data packet's character is not UTF-8")]
    KeyCharacter,
    /// Only one of these (named) is open at a time.
    #[error("{0} is already open")]
    Busy(&'static str),
    /// The document provider failed: its message.
    #[error("the document provider failed: {0}")]
    Documents(String),
    /// GPUI opened a window with no Activity waiting for one.
    #[error(
        "no Activity waits for a window: each ParallaxActivity has one, opened by the open_window that runs for it"
    )]
    NoActivityForWindow,
}

/// The device's touch slop in logical pixels: `ViewConfiguration.getScaledTouchSlop()` over the density, which
/// Flutter's embedding sends as `physicalTouchSlop`, as the most recently created Activity's view last reported it.
/// `None` before the first surface, or off the main thread. The behaviour table's Android row resolves with it
/// (docs/behaviour.md).
#[cfg(target_os = "android")]
pub fn touch_slop() -> Option<gpui::Pixels> {
    host::shell()
        .ok()?
        .newest_window()?
        .metrics
        .get()
        .touch_slop()
}

/// The OS layout direction an Activity's view last resolved (`true` is right-to-left):
/// `Configuration.getLayoutDirection()` with the first locale's direction for INHERIT/FIRSTSTRONG, as
/// the view's constructor and each configuration change report it. `None` before a view reports one,
/// or off the main thread. The facade sets the widgets' layout-direction global from it at launch and
/// follows it through [`LayoutDirectionChanged`].
#[cfg(target_os = "android")]
pub fn layout_direction() -> Option<bool> {
    host::shell().ok()?.layout_direction_rtl.get()
}

/// The newest Activity's launch extras as command-line style arguments (`--look liquid27 --appearance dark` from
/// `am start --es look liquid27 --es appearance dark`), the extras `ParallaxActivity.LAUNCH_EXTRAS` names, in its
/// order; empty before an Activity has a window or when none was given. Call it on the main thread.
///
/// # Errors
/// [`Error::NoActivityForWindow`] or [`Error::Jni`] when the Activity cannot be reached.
#[cfg(target_os = "android")]
pub fn launch_args() -> Result<Vec<String>, Error> {
    let Some(window) = host::shell()?.newest_window() else {
        return Ok(Vec::new());
    };
    native_view::with_activity_of(&window, |env, activity| {
        jni_helpers::framed(env, |env| {
            let array = env
                .call_method(activity, "launchArgs", "()[Ljava/lang/String;", &[])?
                .l()?;
            jni_helpers::read_string_array(env, &array.into())
        })
    })?
    .map_err(Error::Jni)
}

/// Android's share sheet for `text`: Flutter's `PlatformPlugin.share` (an `ACTION_SEND` chooser of plain text) on the
/// newest Activity, as the text field toolbar's Share does. Nothing happens before an
/// Activity has a window. Call it on the main thread.
#[cfg(target_os = "android")]
pub fn share_text(text: &str) -> Result<(), Error> {
    let shell = host::shell()?;
    let Some(window) = shell.newest_window() else {
        return Ok(());
    };
    let mut env = shell.vm.get_env()?;
    let shared = env.with_local_frame(4, |env| -> jni::errors::Result<()> {
        let text = env.new_string(text)?;
        env.call_method(
            window.platform_plugin.as_obj(),
            "share",
            "(Ljava/lang/String;)V",
            &[jni::objects::JValue::Object(&text)],
        )?;
        Ok(())
    });
    if shared.is_err() && env.exception_check()? {
        env.exception_clear()?;
    }
    Ok(shared?)
}

/// Copies the file at `path`, which `prompt_for_new_path` answered, to the document the user chose, now, and returns
/// the copy's error. On Android a save prompt answers a cache file (the storage access framework gives a document,
/// not a path); a watcher copies it to the document whenever the app closes it after writing or renames a file onto
/// it, but can only log a failure. An app that writes the file itself calls this right after, on the main thread,
/// with the window whose Activity showed the prompt (the newest one when it was asked), to learn whether the save
/// reached the document (docs/android-dialogs.md).
///
/// # Errors
/// [`Error::Documents`] when the copy fails or no save prompt of that Activity answered `path`;
/// [`Error::NoActivityForWindow`] or [`Error::Jni`] when the Activity cannot be reached.
#[cfg(target_os = "android")]
pub fn commit_saved_file(window: &gpui::Window, path: &std::path::Path) -> Result<(), Error> {
    services::commit_saved_file(&*native_view::activity_window(window)?, path)
}

/// The Android platform for GPUI, bound to the Activity that loaded the app. Call it on the main thread, once,
/// after `JNI_OnLoad`. Apps pick platforms through `parallax_platform::current_platform`, which routes Android here.
/// parallax-android starts its own platform on the first surface, with the app's locales from the view; this entry
/// has no view to ask, so its CJK fonts keep fonts.xml order and do not follow locale changes
/// (docs/android-fonts.md). Hidden: `parallax_platform::current_platform` calls it.
#[doc(hidden)]
#[cfg(target_os = "android")]
pub fn current_platform() -> Result<std::rc::Rc<dyn gpui::Platform>, Error> {
    let shell = host::shell()?;
    let fonts = text_system::load(&shell.vm, &[]);
    Ok(std::rc::Rc::new(platform::AndroidPlatform::new(
        shell, fonts,
    )?))
}
