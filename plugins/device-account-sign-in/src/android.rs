//! Android: Credential Manager's Google ID option through AccountRequest.kt, which answers the account as JSON.

use std::ffi::c_void;

use parallax::android::jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use parallax::android::jni::sys::jlong;
use parallax::android::jni::{JNIEnv, JavaVM, NativeMethod, errors};
use parallax::android::jni_helpers::framed;
use parallax::gpui::Window;

use crate::{Account, Answer, Error, Request};

/// The Kotlin class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.deviceaccount.AccountRequest";

/// How a request's answer becomes the value the caller waits for.
trait Reply: Sized + Send + 'static {
    fn from_native(text: String) -> Result<Self, Error>;
}

impl Reply for Account {
    fn from_native(text: String) -> Result<Self, Error> {
        Account::from_json(&text)
    }
}

impl Reply for () {
    fn from_native(_text: String) -> Result<Self, Error> {
        Ok(())
    }
}

/// Kotlin's request, while its sheet is up.
pub(crate) struct Open {
    vm: JavaVM,
    request: GlobalRef,
}

impl Drop for Open {
    fn drop(&mut self) {
        // Does nothing to a request that has its answer. Dropped on the main thread, which is attached; a JNI failure
        // leaves the sheet to the person.
        if let Ok(mut env) = self.vm.get_env() {
            let _ = framed(&mut env, |env| {
                env.call_method(&self.request, "cancel", "()V", &[])?.v()
            });
        }
    }
}

pub(crate) fn sign_in(
    request: &Request,
    send: Answer<Account>,
    window: &Window,
) -> Result<Open, Error> {
    let options = serde_json::json!({
        "serverClientId": request.google_server_client_id,
        "onlyAuthorized": request.google_only_authorized,
        "nonce": request.nonce,
    })
    .to_string();
    start(window, "signIn", Some(&options), send)
}

pub(crate) fn sign_out(send: Answer<()>, window: &Window) -> Result<Open, Error> {
    start(window, "signOut", None, send)
}

fn start<T: Reply>(
    window: &Window,
    method: &str,
    options: Option<&str>,
    send: Answer<T>,
) -> Result<Open, Error> {
    let opened = parallax::android::with_activity(window, |env, activity| {
        framed(env, |env| open(env, activity, method, options, send))
    });
    opened
        .map_err(|error| Error::Failed(error.to_string()))?
        .map_err(|error| Error::Failed(error.to_string()))
}

fn open<T: Reply>(
    env: &mut JNIEnv,
    activity: &JObject,
    method: &str,
    options: Option<&str>,
    send: Answer<T>,
) -> errors::Result<Open> {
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
    // Bound with RegisterNatives: a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library. One
    // function per answer type, since the pointer is a boxed sender of that type.
    let natives = [NativeMethod {
        name: "nativeAnswer".into(),
        sig: "(JLjava/lang/String;Ljava/lang/String;)V".into(),
        fn_ptr: native_answer::<T> as *mut c_void,
    }];
    env.register_native_methods(&class, &natives)?;
    let vm = env.get_java_vm()?;
    let options = options.map(|options| env.new_string(options)).transpose()?;
    // Kotlin's from here: `AccountRequest.answer` gives the pointer back to `native_answer` once and zeroes it. A failed
    // call below may leak the few bytes, when Kotlin threw before it started a request that `cancel` could end; the
    // zeroing keeps it from ever answering twice.
    let reply = Box::into_raw(Box::new(send));
    let request = env
        .new_object(&class, "(J)V", &[JValue::Long(reply as jlong)])
        .and_then(|request| env.new_global_ref(request));
    let request = match request {
        Ok(request) => request,
        Err(error) => {
            // SAFETY: `reply` is the box made just above, and Kotlin cannot give it back: the constructor only stores
            // it, no method that answers has run, and without a global ref nothing else can call one.
            drop(unsafe { Box::from_raw(reply) });
            return Err(error);
        }
    };
    let open = Open { vm, request };
    match options {
        Some(options) => env.call_method(
            &open.request,
            method,
            "(Landroid/app/Activity;Ljava/lang/String;)V",
            &[JValue::Object(activity), JValue::Object(&options)],
        )?,
        None => env.call_method(
            &open.request,
            method,
            "(Landroid/app/Activity;)V",
            &[JValue::Object(activity)],
        )?,
    };
    Ok(open)
}

/// `AccountRequest.nativeAnswer`: a null `errorName` is the answer's text, any other is an error's name (error.rs) and
/// the OS's words.
extern "system" fn native_answer<T: Reply>(
    mut env: JNIEnv,
    _request: JObject,
    reply: jlong,
    error_name: JString,
    text: JString,
) {
    // SAFETY: `open`'s pointer, which `AccountRequest.answer` zeroes as it gives it back, so this runs once for it.
    let send = unsafe { Box::from_raw(reply as *mut Answer<T>) };
    let mut string = |text: &JString| match text.is_null() {
        true => Ok(None),
        false => env.get_string(text).map(|text| Some(String::from(text))),
    };
    let answer = match (string(&error_name), string(&text)) {
        (Ok(None), Ok(Some(text))) => T::from_native(text),
        (Ok(Some(name)), Ok(words)) => Err(Error::from_native(&name, words.unwrap_or_default())),
        (Ok(None), Ok(None)) => Err(Error::Failed("Android gave no answer".into())),
        (Err(error), _) | (_, Err(error)) => Err(Error::Failed(error.to_string())),
    };
    // The request may have ended already; then nobody waits for this.
    let _ = send.send(answer);
}
