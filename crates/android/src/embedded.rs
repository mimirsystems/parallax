//! GPUI in an Activity someone else wrote (`ParallaxNativeIslandView`, docs/native-islands-android.md): what the
//! facade's `parallax::native_island` needs beside the `ParallaxActivity` way in. Each island has an [`ActivityId`] of
//! its own, which Java walks through the host Activity's lifecycle. Hidden: apps write `parallax::native_islands!`.
//! Main thread only.

use gpui::{App, WindowVisibility};
use jni::JNIEnv;

use crate::{
    Error,
    host::{self, LayoutDirectionChanged, TouchSlopChanged},
    lifecycle::ActivityId,
};

/// What `JNI_OnLoad` does in an app with an `android_main!`, for one without; after it, nothing.
pub fn load_into_host_app(
    env: &JNIEnv,
    touch_slop_changed: TouchSlopChanged,
    layout_direction_changed: LayoutDirectionChanged,
) -> Result<(), Error> {
    host::install(
        env.get_java_vm()?,
        |_| {},
        |_| log::error!("parallax: this app has islands only, no window for a ParallaxActivity"),
        touch_slop_changed,
        layout_direction_changed,
        // Links open the app the islands sit in, not them.
        |_, _| {},
    )
}

/// `activity`'s window is opened by `open`, on its first surface, not by the app's `open_window`. The first one in the
/// process starts GPUI, and `open` is then the app's launch too.
pub fn open_window_with(activity: i32, open: impl FnOnce(&mut App) + 'static) -> Result<(), Error> {
    let window = host::shell()?
        .window(ActivityId(activity))
        .ok_or(Error::NoActivityForWindow)?;
    window.open_with.replace(Some(Box::new(open)));
    Ok(())
}

/// Whether the page shows `activity`'s view. GPUI's window hears of it at once, so never from inside an update.
pub fn set_window_visibility(activity: i32, visibility: WindowVisibility) {
    let Some(shell) = host::shell().ok() else {
        return;
    };
    // `None`: its island closed it.
    let Some(window) = shell.window(ActivityId(activity)) else {
        return;
    };
    let before = shell.visibility(&window);
    window.sight.set(visibility);
    let now = shell.visibility(&window);
    if before != now {
        window.callbacks.visibility.with(|callback| callback(now));
    }
}
