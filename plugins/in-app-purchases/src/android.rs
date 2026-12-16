//! Android: Google Play Billing through `Billing.kt`, which answers JSON.

use std::ffi::c_void;

use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni::sys::jlong;
use parallax::android::jni::{JNIEnv, NativeMethod, errors};
use parallax::android::jni_helpers::framed;
use parallax::gpui::Window;

use crate::{Answer, Error};

/// The Kotlin class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.purchases.Billing";

/// Nothing to close: Play's sheet answers.
pub(crate) struct Open;

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: &Window,
) -> Result<Open, Error> {
    let opened = parallax::android::with_activity(window, |env, activity| {
        framed(env, |env| {
            let class = class(env, activity)?;
            let (name, argument) = (
                env.new_string(name)?,
                env.new_string(argument.unwrap_or_default())?,
            );
            // Kotlin's from here: it gives the pointer back to `native_answer` exactly once. Boxed last, so a failure
            // before the call drops `send` and the task hears the cancel. A failed call leaks the few bytes: Kotlin may
            // have answered before it threw, and freeing them here could free them twice.
            let reply = Box::into_raw(Box::new(send)) as jlong;
            env.call_static_method(
                &class,
                "call",
                "(Landroid/app/Activity;JLjava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Object(activity),
                    JValue::Long(reply),
                    JValue::Object(&name),
                    JValue::Object(&argument),
                ],
            )?
            .v()
        })
    });
    opened
        .map_err(|error| Error::Failed(error.to_string()))?
        .map_err(|error| Error::Failed(error.to_string()))?;
    Ok(Open)
}

pub(crate) fn watch(window: &Window) -> Result<(), Error> {
    let opened = parallax::android::with_activity(window, |env, activity| {
        framed(env, |env| {
            let class = class(env, activity)?;
            env.call_static_method(
                &class,
                "watch",
                "(Landroid/app/Activity;)V",
                &[JValue::Object(activity)],
            )?
            .v()
        })
    });
    opened
        .map_err(|error| Error::Failed(error.to_string()))?
        .map_err(|error| Error::Failed(error.to_string()))
}

/// `Billing`, with its natives bound.
fn class<'a>(env: &mut JNIEnv<'a>, activity: &JObject) -> errors::Result<JClass<'a>> {
    // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
    let loader = env
        .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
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
            sig: "(Ljava/lang/String;)V".into(),
            fn_ptr: native_event as *mut c_void,
        },
    ];
    env.register_native_methods(&class, &natives)?;
    Ok(class)
}

/// `Billing.nativeAnswer`: a null `errorName` is the answer's text, any other is an error's name (error.rs) and the
/// store's words.
extern "system" fn native_answer(
    mut env: JNIEnv,
    _class: JClass,
    reply: jlong,
    error_name: JString,
    text: JString,
) {
    // SAFETY: `call`'s pointer, which Kotlin gives back once per call.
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

/// `Billing.nativeEvent`: what the person owns now, as a JSON array.
extern "system" fn native_event(mut env: JNIEnv, _class: JClass, json: JString) {
    if let Ok(json) = env.get_string(&json) {
        crate::push_event(&String::from(json));
    }
}
