//! Islands in a page of Views or Compose: the natives of `ParallaxNativeIslandView` (crates/android/java), whose
//! window is an Activity's to parallax-android (docs/native-islands-android.md). Main thread only, as everything a View
//! does.

use std::{cell::Cell, rc::Rc};

use gpui::{AnyWindowHandle, App, Bounds, Pixels, WindowVisibility, point, px, size};

use super::{Host, NativeIslandMessage, NativeIslandTableRow, State, Tell};
use crate::{
    android::{
        embedded,
        jni::{
            JNIEnv, JavaVM, NativeMethod, errors,
            objects::{GlobalRef, JClass, JObject, JString, JValue},
            sys::{jfloat, jint},
        },
        jni_helpers::framed,
    },
    visibility_lifecycle::{ScreenProximity, ViewLifecyclePhase as Phase},
};

/// `ParallaxNativeIslandView`'s native methods → the functions here. To add one: declare it there and add a row
/// with its signature.
fn natives() -> [NativeMethod; 5] {
    let row = |name: &str, sig: &str, fn_ptr| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    };
    [
        row(
            "nativeOpen",
            "(Lio/github/xuckless/parallax/ParallaxNativeIslandView;Ljava/lang/String;Ljava/lang/String;)I",
            open as *mut _,
        ),
        row("nativeMoved", "(IFFFFFFFF)V", moved as *mut _),
        row(
            "nativeSend",
            "(ILjava/lang/String;Ljava/lang/String;)V",
            send as *mut _,
        ),
        row("nativeClose", "(I)V", closed as *mut _),
        row("nativeMounted", "(III)V", mounted as *mut _),
    ]
}

/// The `ParallaxNativeIslandView` that holds an island.
pub(super) struct Place {
    vm: JavaVM,
    view: GlobalRef,
    /// Its window's id to parallax-android, while it has one ([`mounted`]).
    activity: Cell<Option<jint>>,
}

impl Place {
    pub(super) fn tell(&self, tell: Tell) {
        // `ParallaxNativeIslandView.TOLD_*`, with what each carries.
        let (code, mount, name, json) = match tell {
            Tell::Waiting => (0, 0, "", ""),
            Tell::Mount(mount) => (1, mount, "", ""),
            Tell::Live => (2, 0, "", ""),
            Tell::Failed(why) => (3, 0, "", why),
            Tell::Message { name, json } => (4, 0, name, json),
            Tell::Draw => (5, 0, "", ""),
            Tell::Rest => (6, 0, "", ""),
        };
        let told = self.vm.get_env().and_then(|mut env| {
            framed(&mut env, |env| {
                let (name, json) = (env.new_string(name)?, env.new_string(json)?);
                env.call_method(
                    &self.view,
                    "told",
                    "(IILjava/lang/String;Ljava/lang/String;)V",
                    &[
                        JValue::Int(code),
                        JValue::Int(mount),
                        JValue::Object(&name),
                        JValue::Object(&json),
                    ],
                )?
                .v()
            })
        });
        if let Err(error) = told {
            log::error!("parallax: an island's view does not hear {tell:?}: {error}");
        }
    }
}

/// The app's islands, for the host's `ParallaxNativeIslandView`s: what the app's `nativeIslands` does, before the first
/// of them and again before every other. GPUI starts at the first island's surface, not here.
pub fn bind(
    mut env: JNIEnv,
    view: JClass,
    rows: &'static [NativeIslandTableRow],
    launch: fn(&mut App),
) {
    Host::install(rows, launch);
    let bound = embedded::load_into_host_app(
        &env,
        crate::device_touch_slop_changed,
        crate::device_layout_direction_changed,
    )
    .map_err(|error| error.to_string())
    .and_then(|()| {
        env.register_native_methods(view, &natives())
            .map_err(|error| error.to_string())
    });
    // Java throws at its next native call, naming it.
    if let Err(error) = bound {
        log::error!("parallax: no islands: {error}");
    }
}

/// The host's string; empty for null.
fn read(env: &mut JNIEnv, text: &JString) -> String {
    if text.is_null() {
        return String::new();
    }
    let read = env.get_string(text).map(String::from);
    read.unwrap_or_else(|error| {
        log::error!("parallax: an unreadable string from the host: {error}");
        String::new()
    })
}

extern "system" fn open(
    mut env: JNIEnv,
    _: JClass,
    view: JObject,
    name: JString,
    args: JString,
) -> jint {
    let Some(host) = Host::current() else {
        return 0;
    };
    let (name, args) = (read(&mut env, &name), read(&mut env, &args));
    let place = || -> errors::Result<Place> {
        Ok(Place {
            vm: env.get_java_vm()?,
            view: env.new_global_ref(view)?,
            activity: Cell::new(None),
        })
    };
    match place() {
        Ok(place) => host.add(&name, args, place).unwrap_or(0),
        Err(error) => {
            log::error!("parallax: no island {name:?}: {error}");
            0
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "the JNI signature: an island and two rectangles"
)]
extern "system" fn moved(
    _: JNIEnv,
    _: JClass,
    island: jint,
    left: jfloat,
    top: jfloat,
    width: jfloat,
    height: jfloat,
    seen_left: jfloat,
    seen_top: jfloat,
    seen_width: jfloat,
    seen_height: jfloat,
) {
    let rect = |left, top, width, height| Bounds::<Pixels> {
        origin: point(px(left), px(top)),
        size: size(px(width), px(height)),
    };
    if let Some(host) = Host::current() {
        host.moved(
            island,
            rect(left, top, width, height),
            rect(seen_left, seen_top, seen_width, seen_height),
        );
    }
}

extern "system" fn send(mut env: JNIEnv, _: JClass, island: jint, name: JString, json: JString) {
    if let Some(host) = Host::current() {
        let (name, payload_json) = (read(&mut env, &name), read(&mut env, &json));
        host.message(island, NativeIslandMessage { name, payload_json });
    }
}

extern "system" fn closed(_: JNIEnv, _: JClass, island: jint) {
    if let Some(host) = Host::current() {
        host.remove(island);
    }
}

/// The host made the view `mount` asked for: its surface, when it comes, opens the island's window.
extern "system" fn mounted(_: JNIEnv, _: JClass, island: jint, activity: jint, mount: jint) {
    let Some(host) = Host::current() else {
        return;
    };
    let Some(island) = host.island(island) else {
        return;
    };
    if island.is_mounted(mount)
        && let Some(place) = &*island.place.borrow()
    {
        place.activity.set(Some(activity));
    }
    // A view of an older mount too, which is about to go: its surface would ask for the app's own window.
    let opened = embedded::open_window_with(activity, {
        let island = island.clone();
        move |cx| {
            // GPUI starts with the first island.
            if host.app.get().is_none() {
                host.launched(cx);
            }
            host.open(&island, mount, cx);
        }
    });
    if let Err(error) = opened
        && island.is_mounted(mount)
    {
        island.broke(&error.to_string());
    }
}

pub(super) fn mount(_: &Host, island: &Rc<State>, mount: i32) {
    island.tell(Tell::Mount(mount));
}

/// The window is open, in the view that asked for it.
pub(super) fn opened(island: &Rc<State>, _: AnyWindowHandle, _: &mut App) {
    // It may have left sight while its window opened.
    if let Some(host) = island.host.upgrade() {
        show(&host, island);
    }
}

/// Frames run while the island can be seen, and until its first one near there. Not beside the page: a texture that is
/// not drawn takes no frames, and GPUI, on the same thread, would wait for it to.
pub(super) fn show(host: &Host, island: &Rc<State>) {
    let (tell, sight) = match (island.sight.get(), island.phase.get()) {
        (ScreenProximity::Visible, _) | (ScreenProximity::Near, Phase::Warming) => {
            (Tell::Draw, WindowVisibility::Visible)
        }
        (ScreenProximity::Near, Phase::Asleep | Phase::Live | Phase::Failed)
        | (ScreenProximity::Far, _) => (Tell::Rest, WindowVisibility::Hidden),
    };
    let activity = island
        .place
        .borrow()
        .as_ref()
        .and_then(|place| place.activity.get());
    let (Some(app), Some(activity)) = (host.app.get(), activity) else {
        return;
    };
    island.tell(tell);
    // Not `later`: the window hears of its sight in an update of its own.
    app.spawn(async move |_| embedded::set_window_visibility(activity, sight))
        .detach();
}

/// The host takes the view out when it is told, or did: the window closes with it.
pub(super) fn unmount(_: &Host, island: &Rc<State>) {
    island.window.take();
    if let Some(place) = &*island.place.borrow() {
        place.activity.set(None);
    }
}
