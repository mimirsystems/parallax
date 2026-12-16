//! Android: a button broadcasts to SurfacePress.java, which starts the app without a window and hands the press here.

use std::ffi::c_void;

use parallax::android::jni::errors;
use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni::{JNIEnv, NativeMethod};
use parallax::android::jni_helpers::framed;

const SURFACE_PRESS: &str = "io.github.xuckless.parallax.ossurfaces.SurfacePress";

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

/// Binds SurfacePress's native, then hears the presses that waited for it.
pub fn listen() {
    let bound = parallax::android::with_application(|env, context| {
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
            env.call_static_method(&press, "heard", "()V", &[])?;
            Ok(())
        })
    });
    match bound {
        Ok(Ok(())) => {}
        Ok(Err(error)) => log::error!("surface buttons: {error}"),
        Err(error) => log::error!("surface buttons: {error}"),
    }
}

/// SurfacePress's `nativePressed`: a button was pressed (`crate::press`).
extern "system" fn pressed(mut env: JNIEnv, _class: JClass, action: JString, payload: JString) {
    let mut text = |text: &JString| -> String {
        match text.is_null() {
            true => String::new(),
            false => env.get_string(text).map(String::from).unwrap_or_default(),
        }
    };
    let (action, payload) = (text(&action), text(&payload));
    crate::press(action, payload);
}
