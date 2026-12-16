//! iOS: the crate's Swift (apple/app, with apple/app/shared), linked into the app by
//! cargo-parallax. Rust calls it on the main thread GPUI runs on; it calls back here on the main thread too (its
//! callbacks run on the main actor).

use std::ffi::{CStr, CString, c_char};

use parallax::gpui::App;

use crate::bridge::{take_id, with_app};
use crate::{ActivityContent, ActivityId, Error, PushToken, RunningActivity};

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
    /// A `malloc`ed JSON string, or null.
    fn parallax_live_activities_running() -> *mut c_char;
}

unsafe extern "C" {
    fn free(pointer: *mut std::ffi::c_void);
}

pub fn init(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) {
    if crate::bridge::start(cx, on_push_token) {
        // SAFETY: no arguments; called on the main thread, as its contract asks.
        unsafe { parallax_live_activities_init() };
    }
}

pub fn available() -> bool {
    // SAFETY: no arguments; reads ActivityKit's authorisation.
    unsafe { parallax_live_activities_supported() }
}

pub fn running() -> Result<Vec<RunningActivity>, Error> {
    crate::bridge::started()?;
    // SAFETY: no arguments; main thread. The string is `malloc`ed, ours to free once copied.
    let pointer = unsafe { parallax_live_activities_running() };
    if pointer.is_null() {
        return Ok(Vec::new());
    }
    // SAFETY: Swift returned a NUL-terminated string.
    let json = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: `pointer` came from `strdup` and is not used again.
    unsafe { free(pointer.cast()) };
    let listed: Vec<serde_json::Value> = serde_json::from_str(&json).map_err(|_| Error::Refused)?;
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

/// `text` for C, cut at a NUL (JSON and ids never hold one).
fn c_string(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

pub fn start(
    kind: &str,
    json: &str,
    content: &ActivityContent,
    push: bool,
) -> Result<ActivityId, Error> {
    let stale = content.stale_seconds();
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

pub fn update(id: ActivityId, json: &str, content: &ActivityContent) -> Result<(), Error> {
    let (key, json) = (c_string(&id.0.to_string()), c_string(json));
    // SAFETY: the strings live for the call.
    unsafe {
        parallax_live_activities_update(key.as_ptr(), json.as_ptr(), content.stale_seconds())
    };
    Ok(())
}

pub fn end(
    id: ActivityId,
    json: Option<&str>,
    _last: Option<&ActivityContent>,
    immediately: bool,
) -> Result<(), Error> {
    let key = c_string(&id.0.to_string());
    let json = json.map(c_string);
    let json_ptr = json.as_ref().map_or(std::ptr::null(), |json| json.as_ptr());
    // SAFETY: the strings live for the call; Swift reads a null `json` as none.
    unsafe { parallax_live_activities_end(key.as_ptr(), json_ptr, immediately) };
    Ok(())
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
