//! Android: DeviceInfo.java, over JNI on the main thread.

use parallax::android::jni::JNIEnv;
use parallax::android::jni::errors;
use parallax::android::jni::objects::{JClass, JObject, JObjectArray, JValue};
use parallax::android::jni_helpers::{framed, read_string_array};

use crate::{Connection, DeviceInfo, Error, NetworkStatus, Os};

const CLASS: &str = "io.github.xuckless.parallax.deviceinfo.DeviceInfo";

/// What `DeviceInfo.java`'s method `name` answers, as strings.
fn call(name: &str) -> Result<Vec<String>, Error> {
    parallax::android::with_application(|env, context| {
        framed(env, |env| call_in(env, context, name))
    })
    .map_err(Error::failed)?
    .map_err(Error::failed)
}

fn call_in(env: &mut JNIEnv, context: &JObject, name: &str) -> errors::Result<Vec<String>> {
    // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let class_name = env.new_string(CLASS)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&class_name)],
        )?
        .l()?;
    let class = JClass::from(class);
    let array: JObjectArray = env
        .call_static_method(
            &class,
            name,
            "(Landroid/content/Context;)[Ljava/lang/String;",
            &[JValue::Object(context)],
        )?
        .l()?
        .into();
    read_string_array(env, &array)
}

pub(crate) fn device_info() -> Result<DeviceInfo, Error> {
    let [manufacturer, model, release, languages] = <[String; 4]>::try_from(call("info")?)
        .map_err(|_| Error::Failed("Android gave an unexpected answer".into()))?;
    let languages = languages
        .split(',')
        .filter(|tag| !tag.is_empty())
        .map(String::from)
        .collect::<Vec<_>>();
    Ok(DeviceInfo {
        os: Os::Android,
        os_version: Some(release),
        manufacturer: Some(manufacturer),
        model: Some(model),
        language: languages.first().cloned().unwrap_or_else(|| "und".into()),
        languages,
    })
}

/// Java's word → connection, so that a new kind is a row.
const KINDS: [(&str, Connection); 5] = [
    ("wifi", Connection::Wifi),
    ("cellular", Connection::Cellular),
    ("ethernet", Connection::Ethernet),
    ("other", Connection::Other),
    ("none", Connection::Disconnected),
];

pub(crate) fn network_status() -> Result<NetworkStatus, Error> {
    let [online, kind] = <[String; 2]>::try_from(call("network")?)
        .map_err(|_| Error::Failed("Android gave an unexpected answer".into()))?;
    let connection = KINDS
        .iter()
        .find(|(word, _)| *word == kind)
        .map_or(Connection::Other, |(_, connection)| *connection);
    Ok(NetworkStatus {
        online: online == "1",
        connection,
    })
}
