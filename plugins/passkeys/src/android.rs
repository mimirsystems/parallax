//! Android: androidx.credentials' `CredentialManager` through Passkeys.kt, which takes and gives WebAuthn's JSON as it
//! is.

use std::ffi::c_void;
use std::future::Future;

use futures_channel::oneshot;
use parallax::android::jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use parallax::android::jni::sys::jlong;
use parallax::android::jni::{JNIEnv, JavaVM, NativeMethod, errors};
use parallax::android::jni_helpers::framed;
use parallax::gpui::Window;

use crate::{Error, Sheet};

type Answer = Result<String, Error>;

/// The Kotlin class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.passkeys.PasskeyRequest";

/// Every Android Parallax runs on has the API (API 28); whether a provider is installed shows in a request's answer.
pub(crate) fn sheet_is_supported() -> bool {
    true
}

pub(crate) fn show_sheet(
    sheet: Sheet,
    options_json: &str,
    window: &Window,
) -> Result<impl Future<Output = Answer> + use<>, Error> {
    let method = match sheet {
        Sheet::CreatePasskey => "createPasskey",
        Sheet::SignIn => "signInWithPasskey",
    };
    let (send, answer) = oneshot::channel::<Answer>();
    let opened = parallax::android::with_activity(window, |env, activity| {
        framed(env, |env| open(env, activity, method, options_json, send))
    });
    let open = opened
        .map_err(|error| Error::Failed(error.to_string()))?
        .map_err(|error| Error::Failed(error.to_string()))?;
    Ok(async move {
        let _open = open;
        answer.await.unwrap_or(Err(Error::CancelledByPerson))
    })
}

/// Kotlin's request, while its sheet is up.
struct OpenSheet {
    vm: JavaVM,
    request: GlobalRef,
}

impl Drop for OpenSheet {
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

fn open(
    env: &mut JNIEnv,
    activity: &JObject,
    method: &str,
    options_json: &str,
    send: oneshot::Sender<Answer>,
) -> errors::Result<OpenSheet> {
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
    let natives = [NativeMethod {
        name: "nativeAnswer".into(),
        sig: "(JLjava/lang/String;Ljava/lang/String;)V".into(),
        fn_ptr: native_answer as *mut c_void,
    }];
    env.register_native_methods(&class, &natives)?;
    let vm = env.get_java_vm()?;
    let options_json = env.new_string(options_json)?;
    // Kotlin's from here: `PasskeyRequest.answer` gives the pointer back to `native_answer` once and zeroes it. Once the
    // request is `open`, a failed call below drops it, and its `cancel` answers if nothing has yet.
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
    let open = OpenSheet { vm, request };
    env.call_method(
        &open.request,
        method,
        "(Landroid/app/Activity;Ljava/lang/String;)V",
        &[JValue::Object(activity), JValue::Object(&options_json)],
    )?;
    Ok(open)
}

/// `PasskeyRequest.nativeAnswer`: a null `errorName` is the response JSON in `text`, any other is an error's name
/// (error.rs' table) and the OS's words.
extern "system" fn native_answer(
    mut env: JNIEnv,
    _request: JObject,
    reply: jlong,
    error_name: JString,
    text: JString,
) {
    // SAFETY: `open`'s pointer, which `PasskeyRequest.answer` zeroes as it gives it back, so this runs once for it.
    let send = unsafe { Box::from_raw(reply as *mut oneshot::Sender<Answer>) };
    let mut string = |text: &JString| match text.is_null() {
        true => Ok(None),
        false => env.get_string(text).map(|text| Some(String::from(text))),
    };
    let answer = match (string(&error_name), string(&text)) {
        (Ok(None), Ok(Some(response_json))) => Ok(response_json),
        (Ok(Some(name)), Ok(words)) => {
            Err(Error::from_webauthn_name(&name, words.unwrap_or_default()))
        }
        (Ok(None), Ok(None)) => Err(Error::Failed("Android gave no response".into())),
        (Err(error), _) | (_, Err(error)) => Err(Error::Failed(error.to_string())),
    };
    // The request may have ended already; then nobody waits for this.
    let _ = send.send(answer);
}
