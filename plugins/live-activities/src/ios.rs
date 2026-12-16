//! iOS: the crate's Swift (apple/app, with apple/app/shared), linked into the app by
//! cargo-parallax. Rust calls it on the main thread GPUI runs on; it calls back here on the main thread too (its
//! callbacks run on the main actor).

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::rc::Rc;

use parallax::gpui::{App, AsyncApp};

use crate::{ActivityId, Error, PushToken};

// apple/app/ParallaxLiveActivities.swift. Strings are NUL-terminated UTF-8, borrowed for the call.
unsafe extern "C" {
    fn parallax_live_activities_init();
    fn parallax_live_activities_supported() -> bool;
    fn parallax_live_activities_start(
        key: *const c_char,
        kind: *const c_char,
        json: *const c_char,
        stale: f64,
        push: bool,
    ) -> bool;
    fn parallax_live_activities_update(key: *const c_char, json: *const c_char, stale: f64);
    fn parallax_live_activities_end(key: *const c_char, json: *const c_char, immediately: bool);
}

type OnPushToken = Rc<dyn Fn(PushToken, &mut App)>;

/// The bridge's one state, on the main thread.
enum Bridge {
    NotStarted,
    Started {
        cx: AsyncApp,
        on_push_token: OnPushToken,
        /// The id the next activity gets.
        next: u64,
    },
}

thread_local! {
    static BRIDGE: RefCell<Bridge> = const { RefCell::new(Bridge::NotStarted) };
}

pub fn init(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) {
    let started = BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::Started { .. } => false,
        Bridge::NotStarted => {
            *bridge = Bridge::Started {
                cx: cx.to_async(),
                on_push_token: Rc::new(on_push_token),
                next: 1,
            };
            true
        }
    });
    if started {
        // SAFETY: no arguments; called on the main thread, as its contract asks.
        unsafe { parallax_live_activities_init() };
    }
}

pub fn available() -> bool {
    // SAFETY: no arguments; reads ActivityKit's authorisation.
    unsafe { parallax_live_activities_supported() }
}

/// A new id, or `requested` (nonzero) itself.
fn take_id(requested: u64) -> Result<u64, Error> {
    BRIDGE.with_borrow_mut(|bridge| match bridge {
        Bridge::NotStarted => Err(Error::NotStarted),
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

/// `text` for C, cut at a NUL (JSON and ids never hold one).
fn c_string(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

pub fn start(kind: &str, json: &str, stale: f64, push: bool) -> Result<ActivityId, Error> {
    if !available() {
        return Err(Error::TurnedOff);
    }
    let id = take_id(0)?;
    let (key, kind, json) = (c_string(&id.to_string()), c_string(kind), c_string(json));
    // SAFETY: the strings live for the call.
    let started = unsafe {
        parallax_live_activities_start(key.as_ptr(), kind.as_ptr(), json.as_ptr(), stale, push)
    };
    match started {
        true => Ok(ActivityId(id)),
        false => Err(Error::Refused),
    }
}

pub fn update(id: ActivityId, json: &str, stale: f64) {
    let (key, json) = (c_string(&id.0.to_string()), c_string(json));
    // SAFETY: the strings live for the call.
    unsafe { parallax_live_activities_update(key.as_ptr(), json.as_ptr(), stale) };
}

pub fn end(id: ActivityId, json: Option<&str>, immediately: bool) {
    let key = c_string(&id.0.to_string());
    let json = json.map(c_string);
    let json_ptr = json.as_ref().map_or(std::ptr::null(), |json| json.as_ptr());
    // SAFETY: the strings live for the call; Swift reads a null `json` as none.
    unsafe { parallax_live_activities_end(key.as_ptr(), json_ptr, immediately) };
}

/// Runs `f` with the app, once `init` ran.
fn with_app(f: impl FnOnce(&OnPushToken, &mut App)) {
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

/// # Safety
/// `text` is null or a NUL-terminated string that lives for the call.
unsafe fn text(text: *const c_char) -> Option<String> {
    // SAFETY: the function's contract.
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

/// The id an activity this run did not start joins with: `requested` when nonzero, else a new one.
#[unsafe(no_mangle)]
extern "C" fn parallax_live_activities_adopt(requested: u64) -> u64 {
    take_id(requested).unwrap_or(0)
}

/// An activity's push token (`key` its id), or a push-to-start token (`key` null), in hex.
///
/// # Safety
/// The strings are null (`key` only) or NUL-terminated and live for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_live_activities_push_token(
    key: *const c_char,
    kind: *const c_char,
    hex: *const c_char,
) {
    // SAFETY: the function's contract.
    let (key, kind, token) = unsafe { (text(key), text(kind), text(hex)) };
    let Some(token) = token else {
        return;
    };
    let push_token = match key.and_then(|key| key.parse().ok()) {
        Some(id) => PushToken::Activity {
            id: ActivityId(id),
            kind: kind.unwrap_or_default(),
            token,
        },
        None => PushToken::StartActivities { token },
    };
    with_app(|on_push_token, cx| on_push_token(push_token, cx));
}

/// A surface button was pressed: its action, built by name, is dispatched in the app.
///
/// # Safety
/// The strings are NUL-terminated and live for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_live_activities_action(
    _kind: *const c_char,
    action: *const c_char,
    _payload: *const c_char,
) {
    // SAFETY: the function's contract.
    let Some(name) = (unsafe { text(action) }) else {
        return;
    };
    with_app(|_, cx| match cx.build_action(&name, None) {
        Ok(action) => cx.dispatch_action(action.as_ref()),
        Err(error) => log::warn!("Live Activity button: no action {name}: {error}"),
    });
}
