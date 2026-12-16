//! Android: ongoing notifications drawn from the lock-screen surface, or Live Updates with a progress track
//! (android/java/.../liveactivities/LiveUpdates.java), drawn by parallax-os-surfaces' renderer, which also hears the
//! buttons.

use parallax::android::jni::JNIEnv;
use parallax::android::jni::errors;
use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni_helpers::framed;
use parallax::gpui::App;

use crate::bridge::{running_from_json, take_id};
use crate::{ActivityContent, ActivityId, Error, PushToken, RunningActivity};

const LIVE_UPDATES: &str = "io.github.xuckless.parallax.liveactivities.LiveUpdates";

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

/// Runs `f` with the app's `Context` and LiveUpdates.
fn with_live_updates<T>(
    f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> errors::Result<T>,
) -> Result<T, Error> {
    parallax::android::with_application(|env, context| {
        framed(env, |env| {
            let live = class(env, context, LIVE_UPDATES)?;
            f(env, context, &live)
        })
    })
    .map_err(|error| Error::Os(error.to_string()))?
    .map_err(|error| Error::Os(error.to_string()))
}

pub fn init(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) {
    crate::bridge::start(cx, on_push_token);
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
    kind: Option<&str>,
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
        let kind = match kind {
            Some(kind) => JObject::from(env.new_string(kind)?),
            None => JObject::null(),
        };
        env.call_static_method(
            class,
            "show",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)I",
            &[
                JValue::Object(context),
                JValue::Object(&key),
                JValue::Object(&json),
                JValue::Object(&track),
                JValue::Int(state),
                JValue::Object(&kind),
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
    kind: &str,
    json: &str,
    content: &ActivityContent,
    _push: bool,
) -> Result<ActivityId, Error> {
    // The ids of activities still on screen, an earlier run's included, are taken first, so the new one starts past
    // the highest; an OS that cannot list them fails the start rather than risk reusing one of their ids.
    for activity in running()? {
        take_id(activity.id.0)?;
    }
    let id = ActivityId(take_id(0)?);
    show(id, Some(json), Some(content), LIVE, Some(kind))?;
    Ok(id)
}

pub fn update(id: ActivityId, json: &str, content: &ActivityContent) -> Result<(), Error> {
    show(id, Some(json), Some(content), LIVE, None)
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
    show(id, json, last, state, None)
}

/// The activities still running, read back from the notifications' extras (`LiveUpdates.running`): ongoing notifications
/// outlive the process, and their ids and kinds are kept in them.
pub fn running() -> Result<Vec<RunningActivity>, Error> {
    let json: String = with_live_updates(|env, context, class| {
        let json = env
            .call_static_method(
                class,
                "running",
                "(Landroid/content/Context;)Ljava/lang/String;",
                &[JValue::Object(context)],
            )?
            .l()?;
        let text: String = env.get_string(&JString::from(json))?.into();
        Ok(text)
    })?;
    running_from_json(&json)
}
