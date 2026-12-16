//! Windows: Windows Hello through `UserConsentVerifier` and its window interop, ported from robius-authentication.
//!
//! Ported from project-robius/robius-authentication src/sys/windows/mod.rs @ 17c6a25 (`request_verification`, `convert`,
//! the availability check; the window is the app's own and not the desktop's). MIT, see third_party/robius/LICENSE.
//! Dropped: the credential-dialog fallback (`fallback.rs`), the `uwp` feature, Bitwarden's focus tricks (the owner window
//! is the app's, which is in front), the policy builder.

use std::thread;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::core::{HSTRING, factory};
use windows_future::IAsyncOperation;

use parallax::gpui::Window;

use crate::{Answer, Error};

/// Nothing to close: Windows' own dialog answers.
pub(crate) struct Open;

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: &Window,
) -> Result<Open, Error> {
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    let Ok(RawWindowHandle::Win32(handle)) = handle else {
        return Err(Error::Failed("the app's window is gone".into()));
    };
    let hwnd = handle.hwnd.get();
    let (name, reason) = (
        name.to_owned(),
        argument
            .and_then(|a| a.split_once('\n'))
            .map_or("", |(_, reason)| reason)
            .to_owned(),
    );
    // The calls block until the person answers, so each runs on its own thread.
    thread::Builder::new()
        .name("parallax-biometric".into())
        .spawn(move || {
            let answer = match name.as_str() {
                "status" => {
                    availability().map(|available| format!("hello,{available},{available}"))
                }
                _ => verify(HWND(hwnd as *mut _), &reason),
            };
            // The request may have ended already; then nobody waits for this.
            let _ = send.send(answer);
        })
        .map_err(|error| Error::Failed(error.to_string()))?;
    Ok(Open)
}

fn os_error(error: windows::core::Error) -> Error {
    Error::Failed(error.to_string())
}

fn availability() -> Result<bool, Error> {
    let availability = UserConsentVerifier::CheckAvailabilityAsync()
        .map_err(os_error)?
        .join()
        .map_err(os_error)?;
    Ok(availability == UserConsentVerifierAvailability::Available)
}

fn verify(hwnd: HWND, reason: &str) -> Result<String, Error> {
    // NOTE (robius): without this check, `RequestVerification` hangs.
    if !availability()? {
        return Err(Error::NotSetUp);
    }
    let factory =
        factory::<UserConsentVerifier, IUserConsentVerifierInterop>().map_err(os_error)?;
    // SAFETY: `hwnd` is the app's window handle, and the call takes the caption by reference.
    let operation = unsafe {
        factory.RequestVerificationForWindowAsync::<IAsyncOperation<UserConsentVerificationResult>>(
            hwnd,
            &HSTRING::from(reason),
        )
    }
    .map_err(os_error)?;
    match operation.join().map_err(os_error)? {
        UserConsentVerificationResult::Verified => Ok("ok".into()),
        UserConsentVerificationResult::Canceled => Err(Error::CancelledByPerson),
        UserConsentVerificationResult::RetriesExhausted => Err(Error::NotRecognised),
        UserConsentVerificationResult::DeviceNotPresent
        | UserConsentVerificationResult::NotConfiguredForUser
        | UserConsentVerificationResult::DisabledByPolicy => Err(Error::NotSetUp),
        other => Err(Error::Failed(format!("Windows Hello answered {}", other.0))),
    }
}
