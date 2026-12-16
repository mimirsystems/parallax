//! Android: a Custom Tab (`SignInBrowser.java`, after expo-web-browser), and the app's own link brings the answer back.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use futures_channel::oneshot;
use parallax::android::jni::objects::{JClass, JValue};
use parallax::android::jni_helpers::framed;
use parallax::gpui::{App, Task, Window};

use crate::Error;

const CLASS: &str = "io.github.xuckless.parallax.websignin.SignInBrowser";

pub(crate) struct Redirect {
    scheme: String,
}

impl Redirect {
    pub(crate) fn prepare(app_scheme: &str) -> Result<Self, Error> {
        Ok(Self {
            scheme: app_scheme.to_owned(),
        })
    }

    pub(crate) fn uri(&self) -> String {
        format!("{}:/oauth", self.scheme)
    }
}

thread_local! {
    /// The sign-in that waits for its link: its generation (so a stale cleanup cannot take a
    /// newer sign-in's place), the scheme to look for, and where the answer goes.
    // Clippy flags even the `const` form on Android (a false positive on this toolchain, as in parallax-android).
    #[allow(clippy::missing_const_for_thread_local)]
    static PENDING: RefCell<Option<(u64, String, oneshot::Sender<String>)>> = const { RefCell::new(None) };
}

static GENERATION: AtomicU64 = AtomicU64::new(1);

/// Clears this sign-in's `PENDING` entry when dropped — including when the sign-in task is
/// dropped at its `.await`, where code after the await never runs.
struct PendingGuard(u64);

impl Drop for PendingGuard {
    fn drop(&mut self) {
        // `try_with`: thread-local destruction must not panic on the way down.
        let _ = PENDING.try_with(|pending| {
            let mut pending = pending.borrow_mut();
            if pending.as_ref().is_some_and(|(id, ..)| *id == self.0) {
                pending.take();
            }
        });
    }
}

/// Hands a link of the app to the sign-in that waits for it. `true` when it was that one's (a link that starts with
/// the scheme it was started with): the app does nothing more with it.
pub fn finish_with_link(link: &str) -> bool {
    PENDING.with(|pending| {
        let mut pending = pending.borrow_mut();
        match pending.take() {
            Some((_, scheme, send)) if link.starts_with(&format!("{scheme}:")) => {
                send.send(link.to_owned()).ok();
                true
            }
            other => {
                *pending = other;
                false
            }
        }
    })
}

pub(crate) fn open(
    redirect: Redirect,
    url: String,
    _ephemeral: bool,
    window: &Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    // One sign-in at a time: a second would overwrite PENDING and lose the first's answer.
    if PENDING.with(|pending| pending.borrow().is_some()) {
        return Task::ready(Err(Error::Failed("a sign-in is already open".into())));
    }
    let (send, answer) = oneshot::channel();
    let launched = parallax::android::with_activity(window, |env, activity| {
        framed(env, |env| {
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
            let url = env.new_string(url)?;
            env.call_static_method(
                JClass::from(class),
                "open",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(activity), JValue::Object(&url)],
            )?
            .v()
        })
    });
    match launched {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Task::ready(Err(Error::Failed(error.to_string()))),
        Err(error) => return Task::ready(Err(Error::Failed(error.to_string()))),
    }
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    PENDING.with(|pending| *pending.borrow_mut() = Some((generation, redirect.scheme, send)));
    // Made before the spawn so dropping the task before its first poll still clears PENDING.
    let guard = PendingGuard(generation);
    cx.spawn(async move |_| {
        let _guard = guard;
        answer.await.map_err(|_| Error::Cancelled)
    })
}
