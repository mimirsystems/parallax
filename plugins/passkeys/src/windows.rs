// Ported from chromium/chromium device/fido/win/webauthn_api.cc (`AuthenticatorMakeCredentialBlocking`,
// `AuthenticatorGetAssertionBlocking`), device/fido/win/type_conversions.cc (`ToWinCredentialExVector`,
// `ToWinCredentialVector`, the transport, verification, attachment and attestation conversions,
// `ToAuthenticatorMakeCredentialResponse`) @ 159.0.8154.59. Copyright The Chromium Authors. BSD-3-Clause, see
// third_party/chromium/LICENSE.
//
// Dropped (the ledger says more): extensions, hints, enterprise attestation, incognito, U2F app ids, loading
// webauthn.dll by hand. Added: the client data, which a browser writes elsewhere.

//! Windows: the WebAuthn API (`webauthn.dll`, Windows 10 1903), whose calls block, so each runs on its own thread.

use std::future::Future;
use std::{ptr, slice, thread};

use futures_channel::oneshot;
use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::Serialize;
use windows::Win32::Foundation::{HWND, NTE_NOT_FOUND};
use windows::Win32::Networking::WindowsWebServices::*;
use windows::core::{BOOL, GUID, HSTRING, PCWSTR};

use crate::webauthn_json::{
    Base64Url, CreationOptions, CredentialDescriptor, RequestOptions, authentication_response,
    parse, registration_response,
};
use crate::{Error, Sheet};

/// Chromium's `kWinWebAuthnTimeoutMilliseconds`.
const TIMEOUT_MILLISECONDS: u32 = 1000 * 60 * 5;

/// Chromium's `kTransportMap`: WebAuthn's transport ↔ Windows' bit.
const TRANSPORTS: &[(&str, u32)] = &[
    ("usb", WEBAUTHN_CTAP_TRANSPORT_USB),
    ("nfc", WEBAUTHN_CTAP_TRANSPORT_NFC),
    ("ble", WEBAUTHN_CTAP_TRANSPORT_BLE),
    ("internal", WEBAUTHN_CTAP_TRANSPORT_INTERNAL),
    ("hybrid", WEBAUTHN_CTAP_TRANSPORT_HYBRID),
];

/// `UserVerificationRequirement` → Windows' (`ToWinUserVerificationRequirement`).
const USER_VERIFICATION: &[(&str, u32)] = &[
    ("required", WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED),
    (
        "preferred",
        WEBAUTHN_USER_VERIFICATION_REQUIREMENT_PREFERRED,
    ),
    (
        "discouraged",
        WEBAUTHN_USER_VERIFICATION_REQUIREMENT_DISCOURAGED,
    ),
];

/// `AuthenticatorAttachment` → Windows' (`ToWinAuthenticatorAttachment`).
const ATTACHMENT: &[(&str, u32)] = &[
    ("platform", WEBAUTHN_AUTHENTICATOR_ATTACHMENT_PLATFORM),
    (
        "cross-platform",
        WEBAUTHN_AUTHENTICATOR_ATTACHMENT_CROSS_PLATFORM,
    ),
];

/// `AttestationConveyancePreference` → Windows' (`ToWinAttestationConveyancePreference`).
const ATTESTATION: &[(&str, u32)] = &[
    ("none", WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE),
    (
        "indirect",
        WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_DIRECT,
    ),
    ("direct", WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_DIRECT),
    (
        "enterprise",
        WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE,
    ),
];

/// `name`'s row in one of the tables above, or WebAuthn's default for a missing or unknown name.
fn row(table: &[(&str, u32)], name: Option<&str>, default: u32) -> u32 {
    let found = table.iter().find(|(known, _)| Some(*known) == name);
    found.map_or(default, |(_, value)| *value)
}

pub(crate) fn sheet_is_supported() -> bool {
    // SAFETY: takes nothing and only reads a version.
    unsafe { WebAuthNGetApiVersionNumber() >= WEBAUTHN_API_VERSION_1 }
}

pub(crate) fn show_sheet(
    sheet: Sheet,
    options_json: &str,
    window: &Window,
) -> Result<impl Future<Output = Result<String, Error>> + use<>, Error> {
    /// What the sheet is for, with its options.
    enum Options {
        CreatePasskey(CreationOptions),
        SignIn(RequestOptions),
    }
    let options = match sheet {
        Sheet::CreatePasskey => Options::CreatePasskey(parse(options_json)?),
        Sheet::SignIn => Options::SignIn(parse(options_json)?),
    };
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    let Ok(RawWindowHandle::Win32(handle)) = handle else {
        return Err(Error::Failed("the app's window is gone".into()));
    };
    let hwnd = handle.hwnd.get();
    // SAFETY: takes nothing and returns an id by value.
    let cancellation_id = unsafe { WebAuthNGetCancellationId() }.map_err(os_error)?;
    let (send, answer) = oneshot::channel();
    thread::Builder::new()
        .name("parallax-passkeys".into())
        .spawn(move || {
            let hwnd = HWND(hwnd as *mut _);
            let answer = match options {
                Options::CreatePasskey(options) => make_credential(hwnd, cancellation_id, &options),
                Options::SignIn(options) => get_assertion(hwnd, cancellation_id, &options),
            };
            // The request may have ended already; then nobody waits for this.
            let _ = send.send(answer);
        })
        .map_err(|error| Error::Failed(error.to_string()))?;
    let open = OpenSheet { cancellation_id };
    Ok(async move {
        let _open = open;
        answer
            .await
            .unwrap_or_else(|_| Err(Error::Failed("the passkey thread ended early".into())))
    })
}

/// The sheet while it is up.
struct OpenSheet {
    cancellation_id: GUID,
}

impl Drop for OpenSheet {
    fn drop(&mut self) {
        // SAFETY: the id is a live GUID. One whose call has ended cancels nothing.
        let _ = unsafe { WebAuthNCancelCurrentOperation(&self.cancellation_id) };
    }
}

/// WebAuthn's `CollectedClientData`, its fields in the order the specification writes them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClientData<'a> {
    r#type: &'static str,
    challenge: &'a Base64Url,
    origin: String,
    cross_origin: bool,
}

fn client_data_json(
    r#type: &'static str,
    challenge: &Base64Url,
    relying_party: &str,
) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(&ClientData {
        r#type,
        challenge,
        // As Apple's apps answer: an app has no origin of its own, so its domain's.
        origin: format!("https://{relying_party}"),
        cross_origin: false,
    })
    .map_err(|error| Error::Failed(error.to_string()))
}

/// Windows' view of client data; it points into `json`.
fn client_data(json: &[u8]) -> WEBAUTHN_CLIENT_DATA {
    WEBAUTHN_CLIENT_DATA {
        dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION,
        cbClientDataJSON: json.len() as u32,
        pbClientDataJSON: json.as_ptr().cast_mut(),
        pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256,
    }
}

/// Chromium's `ToWinCredentialExVector`; each entry points into `credentials`.
fn credentials_ex(credentials: &[CredentialDescriptor]) -> Vec<WEBAUTHN_CREDENTIAL_EX> {
    let credential_ex = |credential: &CredentialDescriptor| WEBAUTHN_CREDENTIAL_EX {
        dwVersion: WEBAUTHN_CREDENTIAL_EX_CURRENT_VERSION,
        cbId: credential.id.0.len() as u32,
        pbId: credential.id.0.as_ptr().cast_mut(),
        pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
        dwTransports: (credential.transports.iter().flatten())
            .fold(0, |mask, name| mask | row(TRANSPORTS, Some(name), 0)),
    };
    credentials.iter().map(credential_ex).collect()
}

/// Windows' list of `credentials`, which `pointers` (one to each) keeps in place.
fn credential_list(pointers: &mut [*mut WEBAUTHN_CREDENTIAL_EX]) -> WEBAUTHN_CREDENTIAL_LIST {
    WEBAUTHN_CREDENTIAL_LIST {
        cCredentials: pointers.len() as u32,
        ppCredentials: pointers.as_mut_ptr(),
    }
}

/// Chromium's `AuthenticatorMakeCredentialBlocking`.
fn make_credential(
    hwnd: HWND,
    mut cancellation_id: GUID,
    options: &CreationOptions,
) -> Result<String, Error> {
    let rp_id = HSTRING::from(&options.rp.id);
    let rp_name = HSTRING::from(&options.rp.name);
    let rp_info = WEBAUTHN_RP_ENTITY_INFORMATION {
        dwVersion: WEBAUTHN_RP_ENTITY_INFORMATION_CURRENT_VERSION,
        pwszId: PCWSTR(rp_id.as_ptr()),
        pwszName: PCWSTR(rp_name.as_ptr()),
        pwszIcon: PCWSTR::null(),
    };

    let user_name = HSTRING::from(&options.user.name);
    let user_display_name = HSTRING::from(&options.user.display_name);
    let user_info = WEBAUTHN_USER_ENTITY_INFORMATION {
        dwVersion: WEBAUTHN_USER_ENTITY_INFORMATION_CURRENT_VERSION,
        cbId: options.user.id.0.len() as u32,
        pbId: options.user.id.0.as_ptr().cast_mut(),
        pwszName: PCWSTR(user_name.as_ptr()),
        pwszIcon: PCWSTR::null(),
        pwszDisplayName: PCWSTR(user_display_name.as_ptr()),
    };

    // WebAuthn: an empty list means ES256 and RS256.
    let algorithms: Vec<i32> = match options.pub_key_cred_params.as_slice() {
        [] => vec![
            WEBAUTHN_COSE_ALGORITHM_ECDSA_P256_WITH_SHA256,
            WEBAUTHN_COSE_ALGORITHM_RSASSA_PKCS1_V1_5_WITH_SHA256,
        ],
        parameters => parameters.iter().map(|one| one.alg).collect(),
    };
    let mut parameters: Vec<_> = algorithms
        .into_iter()
        .map(|algorithm| WEBAUTHN_COSE_CREDENTIAL_PARAMETER {
            dwVersion: WEBAUTHN_COSE_CREDENTIAL_PARAMETER_CURRENT_VERSION,
            pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
            lAlg: algorithm,
        })
        .collect();
    let cose_credential_parameters = WEBAUTHN_COSE_CREDENTIAL_PARAMETERS {
        cCredentialParameters: parameters.len() as u32,
        pCredentialParameters: parameters.as_mut_ptr(),
    };

    let json = client_data_json("webauthn.create", &options.challenge, &options.rp.id)?;
    let client_data = client_data(&json);

    let mut excluded = credentials_ex(options.exclude_credentials.as_deref().unwrap_or_default());
    let mut excluded: Vec<_> = excluded.iter_mut().map(ptr::from_mut).collect();
    let mut exclude_credential_list = credential_list(&mut excluded);

    let selection = options.authenticator_selection.as_ref();
    let resident_key = selection.and_then(|selection| selection.resident_key.as_deref());
    // WebAuthn: the older `requireResidentKey` counts only without a `residentKey`.
    let resident_key_required = match resident_key {
        Some(requirement) => requirement == "required",
        None => selection.is_some_and(|selection| selection.require_resident_key == Some(true)),
    };
    let win_options = WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS {
        // An older webauthn.dll takes a newer version and reads the part it knows, as Chromium relies on.
        dwVersion: WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS_CURRENT_VERSION,
        dwTimeoutMilliseconds: TIMEOUT_MILLISECONDS,
        dwAuthenticatorAttachment: row(
            ATTACHMENT,
            selection.and_then(|selection| selection.authenticator_attachment.as_deref()),
            WEBAUTHN_AUTHENTICATOR_ATTACHMENT_ANY,
        ),
        bRequireResidentKey: BOOL::from(resident_key_required),
        dwUserVerificationRequirement: row(
            USER_VERIFICATION,
            selection.and_then(|selection| selection.user_verification.as_deref()),
            WEBAUTHN_USER_VERIFICATION_REQUIREMENT_PREFERRED,
        ),
        dwAttestationConveyancePreference: row(
            ATTESTATION,
            options.attestation.as_deref(),
            WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE,
        ),
        pCancellationId: &mut cancellation_id,
        pExcludeCredentialList: &mut exclude_credential_list,
        bPreferResidentKey: BOOL::from(resident_key == Some("preferred")),
        ..Default::default()
    };

    // SAFETY: every structure is the version it names, and it and what it points into (strings, ids, lists) live in this
    // function and `options` past the call, which keeps none of them.
    let attestation = unsafe {
        WebAuthNAuthenticatorMakeCredential(
            hwnd,
            &rp_info,
            &user_info,
            &cose_credential_parameters,
            &client_data,
            Some(&win_options),
        )
    }
    .map_err(os_error)?;
    let attestation = Attestation(attestation);
    // SAFETY: the call succeeded, so this is its attestation, live until `Attestation` frees it.
    let given = unsafe { &*attestation.0 };
    // `dwUsedTransport` came with version 3: exactly one of the WEBAUTHN_CTAP_TRANSPORT_* values.
    let used = (given.dwVersion >= WEBAUTHN_CREDENTIAL_ATTESTATION_VERSION_3)
        .then_some(given.dwUsedTransport);
    let transports = TRANSPORTS
        .iter()
        .filter(|(_, bit)| Some(*bit) == used)
        .map(|(name, _)| name.to_string())
        .collect();
    // SAFETY: each pointer and length is a buffer of the live attestation.
    let (credential_id, attestation_object) = unsafe {
        (
            bytes(given.pbCredentialId, given.cbCredentialId),
            bytes(given.pbAttestationObject, given.cbAttestationObject),
        )
    };
    registration_response(credential_id, json, attestation_object, transports)
}

/// Chromium's `AuthenticatorGetAssertionBlocking`.
fn get_assertion(
    hwnd: HWND,
    mut cancellation_id: GUID,
    options: &RequestOptions,
) -> Result<String, Error> {
    let rp_id = HSTRING::from(&options.rp_id);
    let json = client_data_json("webauthn.get", &options.challenge, &options.rp_id)?;
    let client_data = client_data(&json);

    let mut allowed = credentials_ex(options.allow_credentials.as_deref().unwrap_or_default());
    // "MS tells us to also set the CredentialList parameter with an accurate cCredentials count": security keys of
    // the first generation are asked through this older list.
    let mut legacy_credentials: Vec<_> = allowed
        .iter()
        .map(|credential| WEBAUTHN_CREDENTIAL {
            dwVersion: WEBAUTHN_CREDENTIAL_CURRENT_VERSION,
            cbId: credential.cbId,
            pbId: credential.pbId,
            pwszCredentialType: credential.pwszCredentialType,
        })
        .collect();
    let mut allowed: Vec<_> = allowed.iter_mut().map(ptr::from_mut).collect();
    let mut allow_credential_list = credential_list(&mut allowed);

    let win_options = WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS {
        dwVersion: WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS_CURRENT_VERSION,
        dwTimeoutMilliseconds: TIMEOUT_MILLISECONDS,
        CredentialList: WEBAUTHN_CREDENTIALS {
            cCredentials: legacy_credentials.len() as u32,
            pCredentials: legacy_credentials.as_mut_ptr(),
        },
        dwAuthenticatorAttachment: WEBAUTHN_AUTHENTICATOR_ATTACHMENT_ANY,
        dwUserVerificationRequirement: row(
            USER_VERIFICATION,
            options.user_verification.as_deref(),
            WEBAUTHN_USER_VERIFICATION_REQUIREMENT_PREFERRED,
        ),
        pCancellationId: &mut cancellation_id,
        pAllowCredentialList: &mut allow_credential_list,
        ..Default::default()
    };

    // SAFETY: as in `make_credential`.
    let assertion = unsafe {
        WebAuthNAuthenticatorGetAssertion(hwnd, &rp_id, &client_data, Some(&win_options))
    }
    .map_err(|error| match error.code() {
        NTE_NOT_FOUND => Error::NoPasskeyForThisSite,
        _ => os_error(error),
    })?;
    let assertion = Assertion(assertion);
    // SAFETY: the call succeeded, so this is its assertion, live until `Assertion` frees it, and each pointer and
    // length in it a buffer of it.
    let (credential_id, authenticator_data, signature, user_handle) = unsafe {
        let given = &*assertion.0;
        (
            bytes(given.Credential.pbId, given.Credential.cbId),
            bytes(given.pbAuthenticatorData, given.cbAuthenticatorData),
            bytes(given.pbSignature, given.cbSignature),
            bytes(given.pbUserId, given.cbUserId),
        )
    };
    authentication_response(
        credential_id,
        json,
        authenticator_data,
        signature,
        user_handle,
    )
}

/// What Windows allocated for a new passkey.
struct Attestation(*mut WEBAUTHN_CREDENTIAL_ATTESTATION);

impl Drop for Attestation {
    fn drop(&mut self) {
        // SAFETY: the pointer the successful call returned, freed once.
        unsafe { WebAuthNFreeCredentialAttestation(Some(self.0)) }
    }
}

/// What Windows allocated for a sign-in.
struct Assertion(*mut WEBAUTHN_ASSERTION);

impl Drop for Assertion {
    fn drop(&mut self) {
        // SAFETY: the pointer the successful call returned, freed once.
        unsafe { WebAuthNFreeAssertion(self.0) }
    }
}

/// A copy of one of Windows' buffers.
///
/// # Safety
/// `start` is null, or points at `length` live bytes.
unsafe fn bytes(start: *const u8, length: u32) -> Vec<u8> {
    match start.is_null() {
        true => Vec::new(),
        // SAFETY: the caller's promise.
        false => unsafe { slice::from_raw_parts(start, length as usize) }.to_vec(),
    }
}

/// The error Windows has WebAuthn's name for (`WebAuthNGetErrorName`).
fn os_error(error: windows::core::Error) -> Error {
    // SAFETY: the name is a constant string of webauthn.dll.
    let name = unsafe { WebAuthNGetErrorName(error.code()).to_string() };
    Error::from_webauthn_name(&name.unwrap_or_default(), error.message())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chromium's Windows conversions: `indirect` becomes direct (the API has no indirect), and `enterprise`, which
    /// Windows does not support, becomes none rather than direct.
    #[test]
    fn attestation_rows_follow_chromium() {
        let none = WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE;
        let direct = WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_DIRECT;
        let rows = [
            ("none", none),
            ("indirect", direct),
            ("direct", direct),
            ("enterprise", none),
        ];
        for (name, expected) in rows {
            assert_eq!(row(ATTESTATION, Some(name), none), expected, "{name}");
        }
    }
}
