//! Android: HomeScreenWidget.java keeps a kind's drawings and draws its placed widgets with parallax-os-surfaces'
//! RemoteViews renderer.

use parallax::android::jni::objects::{JClass, JValue};
use parallax::android::jni_helpers::framed;

use crate::Error;

const HOME_SCREEN_WIDGET: &str = "io.github.xuckless.parallax.homescreenwidgets.HomeScreenWidget";

pub fn write(kind: &str, json: &str) -> Result<(), Error> {
    parallax::android::with_application(|env, context| {
        framed(env, |env| {
            // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
            let loader = env
                .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
                .l()?;
            let name = env.new_string(HOME_SCREEN_WIDGET)?;
            let class = env
                .call_method(
                    &loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let (kind, json) = (env.new_string(kind)?, env.new_string(json)?);
            env.call_static_method(
                JClass::from(class),
                "reload",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Object(context),
                    JValue::Object(&kind),
                    JValue::Object(&json),
                ],
            )?;
            Ok(())
        })
    })
    .map_err(|error| Error::Os(error.to_string()))?
    .map_err(|error| Error::Os(error.to_string()))
}
