//! The app's side of surfaces on iPhone and Android, on the main thread: what `init` set up, the ids of the app's
//! activities, and button presses that came before `init`.

use std::cell::RefCell;
use std::rc::Rc;

use parallax::gpui::{App, AsyncApp};

use crate::{Error, PushToken};

pub(crate) type OnPushToken = Rc<dyn Fn(PushToken, &mut App)>;

/// The bridge's one state.
enum Bridge {
    /// Before `init`: button presses (action, payload) waiting for it.
    NotStarted { presses: Vec<(String, String)> },
    Started {
        cx: AsyncApp,
        /// iOS's push tokens (Android has none here).
        #[cfg_attr(target_os = "android", allow(dead_code))]
        on_push_token: OnPushToken,
        /// The id the next activity gets.
        next: u64,
    },
}

thread_local! {
    // It is const; clippy's lint misreads it on Android.
    #[allow(clippy::missing_const_for_thread_local)]
    static BRIDGE: RefCell<Bridge> = const { RefCell::new(Bridge::NotStarted { presses: Vec::new() }) };
}

/// `NotStarted → Started`, then the presses that waited; whether it started now.
pub(crate) fn start(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) -> bool {
    let presses = BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::Started { .. } => None,
        Bridge::NotStarted { presses } => {
            let presses = std::mem::take(presses);
            *bridge = Bridge::Started {
                cx: cx.to_async(),
                on_push_token: Rc::new(on_push_token),
                next: 1,
            };
            Some(presses)
        }
    });
    for (action, payload) in presses.iter().flatten() {
        crate::button_pressed(action, payload.clone(), cx);
    }
    presses.is_some()
}

/// A new id, or `requested` (nonzero) itself.
pub(crate) fn take_id(requested: u64) -> Result<u64, Error> {
    BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::NotStarted { .. } => Err(Error::NotStarted),
        Bridge::Started { next, .. } => {
            let id = match requested {
                0 => *next,
                requested => requested,
            };
            *next = (*next).max(id) + 1;
            Ok(id)
        }
    })
}

/// Runs `f` with the app, once `init` ran (iOS's push tokens).
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(crate) fn with_app(f: impl FnOnce(&OnPushToken, &mut App)) {
    let started = BRIDGE.with_borrow(|bridge| match bridge {
        Bridge::NotStarted { .. } => None,
        Bridge::Started {
            cx, on_push_token, ..
        } => Some((cx.clone(), on_push_token.clone())),
    });
    if let Some((cx, on_push_token)) = started {
        cx.update(|cx| f(&on_push_token, cx));
    }
}

/// A surface button was pressed: on GPUI's next turn once `init` ran, else when it does.
#[cfg_attr(target_os = "ios", allow(dead_code))]
pub(crate) fn press(action: String, payload: String) {
    let started = BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::NotStarted { presses } => {
            presses.push((action.clone(), payload.clone()));
            None
        }
        Bridge::Started { cx, .. } => Some(cx.clone()),
    });
    // On GPUI's next turn: Java may hand a press over from inside a call the app made (SurfacePress.heard).
    if let Some(cx) = started {
        cx.spawn(async move |cx| cx.update(|cx| crate::button_pressed(&action, payload, cx)))
            .detach();
    }
}
