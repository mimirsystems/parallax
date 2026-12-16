//! The one way into the native side: a named call with a text argument, answered with text.

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};

use crate::{Error, backend};

/// A native call's answer: the text (a word or JSON) it gave.
pub(crate) type Answer = oneshot::Sender<Result<String, Error>>;

/// Calls the native side. Android's permission sheets and Apple's UI want the window; the rest pass `None`.
pub(crate) fn call(
    name: &str,
    argument: Option<String>,
    window: Option<&Window>,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::call(name, argument.as_deref(), send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer
            .await
            .unwrap_or(Err(Error::Failed("the call never answered".into())))
    })
}
