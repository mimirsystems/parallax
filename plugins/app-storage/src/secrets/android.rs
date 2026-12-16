//! Android: SecureStore.java, AES-GCM with a key in the Android Keystore (ported from Prism).

use std::path::PathBuf;

use parallax::android::jni::JNIEnv;
use parallax::android::jni::errors;
use parallax::android::jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
use parallax::android::jni_helpers::{framed, read_string_array};

use crate::Error;

const CLASS: &str = "io.github.xuckless.parallax.appstorage.SecureStore";

/// Runs `f` with the app's `Context` and the Java class, on the main thread.
fn with_class<T>(
    f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> errors::Result<T>,
) -> Result<T, Error> {
    parallax::android::with_application(|env, context| {
        framed(env, |env| {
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
            f(env, context, &JClass::from(class))
        })
    })
    .map_err(Error::failed)?
    .map_err(Error::failed)
}

pub(crate) fn folders() -> Result<[PathBuf; 2], Error> {
    let folders = with_class(|env, context, class| {
        let array: JObjectArray = env
            .call_static_method(
                class,
                "folders",
                "(Landroid/content/Context;)[Ljava/lang/String;",
                &[JValue::Object(context)],
            )?
            .l()?
            .into();
        read_string_array(env, &array)
    })?;
    match <[String; 2]>::try_from(folders) {
        Ok([files, cache]) => Ok([PathBuf::from(files), PathBuf::from(cache)]),
        Err(_) => Err(Error::Failed("Android gave no folders".into())),
    }
}

pub(crate) fn set(key: &str, value: &str) -> Result<(), Error> {
    with_class(|env, context, class| {
        let (key, value) = (env.new_string(key)?, env.new_string(value)?);
        env.call_static_method(
            class,
            "set",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(context),
                JValue::Object(&key),
                JValue::Object(&value),
            ],
        )?
        .v()
    })
}

pub(crate) fn get(key: &str) -> Result<Option<String>, Error> {
    with_class(|env, context, class| {
        let key = env.new_string(key)?;
        let value: JString = env
            .call_static_method(
                class,
                "get",
                "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(context), JValue::Object(&key)],
            )?
            .l()?
            .into();
        match value.is_null() {
            true => Ok(None),
            false => Ok(Some(String::from(env.get_string(&value)?))),
        }
    })
}

pub(crate) fn remove(key: &str) -> Result<(), Error> {
    with_class(|env, context, class| {
        let key = env.new_string(key)?;
        env.call_static_method(
            class,
            "remove",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(context), JValue::Object(&key)],
        )?
        .v()
    })
}
