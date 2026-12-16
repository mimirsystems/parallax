//! The app's side of Live Activities on iPhone and Android, on the main thread: what `init` set up and the ids of the
//! app's activities.

use std::cell::RefCell;
use std::rc::Rc;

use parallax::gpui::{App, AsyncApp};

use crate::{ActivityId, Error, PushToken, RunningActivity};

pub(crate) type OnPushToken = Rc<dyn Fn(PushToken, &mut App)>;

/// The bridge's one state.
enum Bridge {
    NotStarted,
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
    static BRIDGE: RefCell<Bridge> = const { RefCell::new(Bridge::NotStarted) };
}

/// `NotStarted → Started`; whether it started now.
pub(crate) fn start(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) -> bool {
    BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::Started { .. } => false,
        Bridge::NotStarted => {
            *bridge = Bridge::Started {
                cx: cx.to_async(),
                on_push_token: Rc::new(on_push_token),
                next: 1,
            };
            true
        }
    })
}

/// A new id, or `requested` (nonzero) itself.
pub(crate) fn take_id(requested: u64) -> Result<u64, Error> {
    BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::NotStarted => Err(Error::NotStarted),
        Bridge::Started { next, .. } => {
            let id = match requested {
                0 => *next,
                requested => requested,
            };
            // `u64::MAX` as an id (from a push payload, unvalidated) would overflow
            // `next` into the `0` sentinel in release and panic in debug.
            *next = (*next).max(id).checked_add(1).ok_or(Error::Refused)?;
            Ok(id)
        }
    })
}

/// A native side's list of running activities, JSON `[{"id": "…", "kind": "…"}]`.
#[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
pub(crate) fn running_from_json(json: &str) -> Result<Vec<RunningActivity>, Error> {
    let listed: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|_| Error::Refused)?;
    Ok(listed
        .iter()
        .filter_map(|entry| {
            Some(RunningActivity {
                id: ActivityId(entry["id"].as_str()?.parse().ok()?),
                kind: entry["kind"].as_str()?.to_owned(),
            })
        })
        .collect())
}

/// `Ok` once `init` ran.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub(crate) fn started() -> Result<(), Error> {
    BRIDGE.with_borrow(|bridge| match bridge {
        Bridge::NotStarted => Err(Error::NotStarted),
        Bridge::Started { .. } => Ok(()),
    })
}

/// Runs `f` with the app, once `init` ran (iOS's push tokens).
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(crate) fn with_app(f: impl FnOnce(&OnPushToken, &mut App)) {
    let started = BRIDGE.with_borrow(|bridge| match bridge {
        Bridge::NotStarted => None,
        Bridge::Started {
            cx, on_push_token, ..
        } => Some((cx.clone(), on_push_token.clone())),
    });
    if let Some((cx, on_push_token)) = started {
        cx.update(|cx| f(&on_push_token, cx));
    }
}
