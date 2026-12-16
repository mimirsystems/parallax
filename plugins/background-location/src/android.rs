//! Android: `BackgroundLocation` (Java), which answers text and tells of events.

use std::ffi::c_void;

use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni::sys::jlong;
use parallax::android::jni::{JNIEnv, NativeMethod, errors};
use parallax::android::jni_helpers::framed;
use parallax::gpui::Window;

use crate::{Error, bridge::Answer};

/// The class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.backgroundlocation.BackgroundLocation";

/// Nothing to close: the OS's own UI answers.
pub(crate) struct Open;

/// Runs `f` with a `Context`: the window's Activity when there is a window, else the app's.
fn with_context<R>(
    window: Option<&Window>,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> R,
) -> Result<R, Error> {
    match window {
        Some(window) => parallax::android::with_activity(window, f),
        None => parallax::android::with_application(f),
    }
    .map_err(|error| Error::Failed(error.to_string()))
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: Option<&Window>,
) -> Result<Open, Error> {
    let opened = with_context(window, |env, context| {
        framed(env, |env| {
            let class = class(env, context)?;
            let (name, argument) = (
                env.new_string(name)?,
                env.new_string(argument.unwrap_or_default())?,
            );
            // Java's from here: it gives the pointer back to `native_answer` exactly once. Boxed last, so a failure
            // before the call drops `send` and the task hears the cancel. A failed call leaks the few bytes: Java may
            // have answered before it threw, and freeing them here could free them twice.
            let reply = Box::into_raw(Box::new(send)) as jlong;
            env.call_static_method(
                &class,
                "call",
                "(Landroid/content/Context;JLjava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Object(context),
                    JValue::Long(reply),
                    JValue::Object(&name),
                    JValue::Object(&argument),
                ],
            )?
            .v()
        })
    });
    opened?.map_err(|error| Error::Failed(error.to_string()))?;
    Ok(Open)
}

/// Binds the natives and tells the class it may send what it held while the app started.
pub(crate) fn watch(window: Option<&Window>) -> Result<(), Error> {
    let opened = with_context(window, |env, context| {
        framed(env, |env| {
            let class = class(env, context)?;
            env.call_static_method(
                &class,
                "watch",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context)],
            )?
            .v()
        })
    });
    opened?.map_err(|error| Error::Failed(error.to_string()))
}

/// The class, with its natives bound.
fn class<'a>(env: &mut JNIEnv<'a>, context: &JObject) -> errors::Result<JClass<'a>> {
    // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(CLASS)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    let class = JClass::from(class);
    // Bound with RegisterNatives: a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library.
    let natives = [
        NativeMethod {
            name: "nativeAnswer".into(),
            sig: "(JLjava/lang/String;Ljava/lang/String;)V".into(),
            fn_ptr: native_answer as *mut c_void,
        },
        NativeMethod {
            name: "nativeEvent".into(),
            sig: "(Ljava/lang/String;Ljava/lang/String;)V".into(),
            fn_ptr: native_event as *mut c_void,
        },
    ];
    env.register_native_methods(&class, &natives)?;
    Ok(class)
}

/// `nativeAnswer`: a null `error_name` is the answer's text, any other is an error's name (error.rs) and the OS's words.
extern "system" fn native_answer(
    mut env: JNIEnv,
    _class: JClass,
    reply: jlong,
    error_name: JString,
    text: JString,
) {
    // SAFETY: `call`'s pointer, which Java gives back once per call.
    let send = unsafe { Box::from_raw(reply as *mut Answer) };
    let mut string = |text: &JString| match text.is_null() {
        true => Ok(None),
        false => env.get_string(text).map(|text| Some(String::from(text))),
    };
    let answer = match (string(&error_name), string(&text)) {
        (Ok(None), Ok(Some(text))) => Ok(text),
        (Ok(Some(name)), Ok(words)) => Err(Error::from_native(&name, words.unwrap_or_default())),
        (Ok(None), Ok(None)) => Err(Error::Failed("Android gave no answer".into())),
        (Err(error), _) | (_, Err(error)) => Err(Error::Failed(error.to_string())),
    };
    // The task may be gone already.
    let _ = send.send(answer);
}

/// `nativeEvent`: the event's name and its JSON.
extern "system" fn native_event(mut env: JNIEnv, _class: JClass, name: JString, json: JString) {
    if let (Ok(name), Ok(json)) = (env.get_string(&name), env.get_string(&json)) {
        crate::events::push(&String::from(name), &String::from(json));
    }
}
