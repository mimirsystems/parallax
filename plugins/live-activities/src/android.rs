//! Android: ongoing notifications drawn from the lock-screen surface, or Live Updates with a progress track
//! (android/java/.../liveactivities/LiveUpdates.java). Buttons broadcast to SurfacePress.java, which starts the app
//! without a window and hands the press here.

use std::ffi::c_void;

use parallax::android::jni::errors;
use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni::{JNIEnv, NativeMethod};
use parallax::android::jni_helpers::framed;
use parallax::gpui::App;

use crate::bridge::take_id;
use crate::{ActivityContent, ActivityId, Error, PushToken};

const LIVE_UPDATES: &str = "io.github.xuckless.parallax.liveactivities.LiveUpdates";
const SURFACE_PRESS: &str = "io.github.xuckless.parallax.liveactivities.SurfacePress";

/// `LiveUpdates.show`'s results, as LiveUpdates.java numbers them.
const RESULTS: [Result<(), Error>; 3] = [Ok(()), Err(Error::TurnedOff), Err(Error::NotAvailable)];
/// `LiveUpdates.show`'s `state`.
const LIVE: i32 = 0;
const ENDED: i32 = 1;
const ENDED_IMMEDIATELY: i32 = 2;

/// Loads `name` with the app's class loader (JNI's FindClass from a native frame sees only the system classes).
fn class<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject,
    name: &str,
) -> errors::Result<JClass<'local>> {
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(name)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(JClass::from(class))
}

/// Runs `f` with the app's `Context` and LiveUpdates, SurfacePress's native bound first and the presses that waited
/// for it heard (after `f`, so a press dispatched now finds the call done).
fn with_live_updates<T>(
    f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> errors::Result<T>,
) -> Result<T, Error> {
    parallax::android::with_application(|env, context| {
        framed(env, |env| {
            let press = class(env, context, SURFACE_PRESS)?;
            env.register_native_methods(
                &press,
                &[NativeMethod {
                    name: "nativePressed".into(),
                    sig: "(Ljava/lang/String;Ljava/lang/String;)V".into(),
                    fn_ptr: pressed as *mut c_void,
                }],
            )?;
            let live = class(env, context, LIVE_UPDATES)?;
            let result = f(env, context, &live)?;
            env.call_static_method(&press, "heard", "()V", &[])?;
            Ok(result)
        })
    })
    .map_err(|error| Error::Os(error.to_string()))?
    .map_err(|error| Error::Os(error.to_string()))
}

pub fn init(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) {
    if crate::bridge::start(cx, on_push_token) {
        // Binds the press native, when an Activity is there to reach Java through.
        if let Err(error) = with_live_updates(|_, _, _| Ok(())) {
            log::info!("Live Activities: buttons are heard from the first call ({error})");
        }
    }
}

pub fn available() -> bool {
    with_live_updates(|env, context, class| {
        env.call_static_method(
            class,
            "available",
            "(Landroid/content/Context;)Z",
            &[JValue::Object(context)],
        )?
        .z()
    })
    .unwrap_or(false)
}

/// `LiveUpdates.show` for activity `id`.
fn show(
    id: ActivityId,
    json: Option<&str>,
    content: Option<&ActivityContent>,
    state: i32,
) -> Result<(), Error> {
    let track = content
        .and_then(|c| c.progress_track.as_ref())
        .map(|t| t.to_json());
    let result = with_live_updates(|env, context, class| {
        let key = env.new_string(id.0.to_string())?;
        let json = match json {
            Some(json) => JObject::from(env.new_string(json)?),
            None => JObject::null(),
        };
        let track = match &track {
            Some(track) => JObject::from(env.new_string(track)?),
            None => JObject::null(),
        };
        env.call_static_method(
            class,
            "show",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)I",
            &[
                JValue::Object(context),
                JValue::Object(&key),
                JValue::Object(&json),
                JValue::Object(&track),
                JValue::Int(state),
            ],
        )?
        .i()
    })?;
    RESULTS
        .get(result as usize)
        .cloned()
        .unwrap_or(Err(Error::Refused))
}

pub fn start(
    _kind: &str,
    json: &str,
    content: &ActivityContent,
    _push: bool,
) -> Result<ActivityId, Error> {
    let id = ActivityId(take_id(0)?);
    show(id, Some(json), Some(content), LIVE)?;
    Ok(id)
}

pub fn update(id: ActivityId, json: &str, content: &ActivityContent) -> Result<(), Error> {
    show(id, Some(json), Some(content), LIVE)
}

pub fn end(
    id: ActivityId,
    json: Option<&str>,
    last: Option<&ActivityContent>,
    immediately: bool,
) -> Result<(), Error> {
    let state = match immediately {
        true => ENDED_IMMEDIATELY,
        false => ENDED,
    };
    show(id, json, last, state)
}

/// SurfacePress's `nativePressed`: a button was pressed (`crate::bridge::press`).
extern "system" fn pressed(mut env: JNIEnv, _class: JClass, action: JString, payload: JString) {
    let mut text = |text: &JString| -> String {
        match text.is_null() {
            true => String::new(),
            false => env.get_string(text).map(String::from).unwrap_or_default(),
        }
    };
    let (action, payload) = (text(&action), text(&payload));
    crate::bridge::press(action, payload);
}
