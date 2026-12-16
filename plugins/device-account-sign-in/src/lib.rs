//! Sign in with the account the device already has: Apple's sheet (iPhone, Mac) and Google's, through Credential
//! Manager (Android). Every other target answers [`Error::NotAvailable`]; for those, `parallax-web-sign-in`. Per target:
//! README.md.

mod error;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    path = "unsupported.rs"
)]
mod backend;

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};
use serde_json::Value;

pub use error::Error;

/// Who vouches for the account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Provider {
    /// Sign in with Apple.
    Apple,
    /// Google, through the phone's accounts.
    Google,
}

/// What Apple may give the app about the person, when they allow it (the first sign-in only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AppleScope {
    /// The person's name.
    FullName,
    /// An email address, which may be Apple's private relay.
    Email,
}

/// What to ask for. `Default` asks Apple for the name and email, and offers every Google account.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Request {
    /// Apple: what the app wants to know.
    pub apple_scopes: Vec<AppleScope>,
    /// Google: the server's OAuth client id, of type Web, which the id token is for. Required on Android.
    pub google_server_client_id: Option<String>,
    /// Google: only the accounts that signed in to this app before.
    pub google_only_authorized: bool,
    /// A string the id token echoes back (`nonce`), which the server checks to be sure the token is fresh.
    pub nonce: Option<String>,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            apple_scopes: vec![AppleScope::FullName, AppleScope::Email],
            google_server_client_id: None,
            google_only_authorized: false,
            nonce: None,
        }
    }
}

/// The account that signed in. Send the `id_token` to the app's server, which verifies it with the provider's keys.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Account {
    /// Whose account.
    pub provider: Provider,
    /// The provider's stable id for the person (Apple's `user`, Google's `id`).
    pub user_id: String,
    /// The email, when the provider gave one.
    pub email: Option<String>,
    /// The name as the person wrote it (Apple: only on the first sign-in).
    pub display_name: Option<String>,
    /// Given name.
    pub given_name: Option<String>,
    /// Family name.
    pub family_name: Option<String>,
    /// The profile picture's address (Google).
    pub picture: Option<String>,
    /// A signed JWT for the server.
    pub id_token: Option<String>,
    /// Apple's one-time authorization code for the server.
    pub authorization_code: Option<String>,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The tokens are the person's: they stay out of logs.
        f.debug_struct("Account")
            .field("provider", &self.provider)
            .field("user_id", &self.user_id)
            .field("email", &self.email)
            .finish_non_exhaustive()
    }
}

impl Account {
    /// From the JSON a native side answers with.
    #[cfg_attr(
        not(any(target_vendor = "apple", target_os = "android")),
        allow(dead_code)
    )]
    pub(crate) fn from_json(json: &str) -> Result<Self, Error> {
        let value: Value = serde_json::from_str(json).map_err(|e| Error::Failed(e.to_string()))?;
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let provider = match text("provider").as_deref() {
            Some("apple") => Provider::Apple,
            Some("google") => Provider::Google,
            other => return Err(Error::Failed(format!("unknown provider {other:?}"))),
        };
        Ok(Self {
            provider,
            user_id: text("user").ok_or_else(|| Error::Failed("the account has no id".into()))?,
            email: text("email"),
            display_name: text("displayName"),
            given_name: text("givenName"),
            family_name: text("familyName"),
            picture: text("picture"),
            id_token: text("idToken"),
            authorization_code: text("authorizationCode"),
        })
    }
}

/// Shows the device's sign-in sheet: Apple's on iPhone and Mac, Google's on Android. Dropping the task on Android closes
/// the sheet.
///
/// The answer is [`Error::CancelledByPerson`] when the sheet was closed, [`Error::NoAccount`] on a phone with no Google
/// account, and [`Error::NotConfigured`] without the server client id (Android) or the entitlement (Apple).
pub fn sign_in(request: Request, window: &Window, cx: &mut App) -> Task<Result<Account, Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::sign_in(&request, send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer.await.unwrap_or(Err(Error::CancelledByPerson))
    })
}

/// Forgets the signed-in account for next time (Google's `clearCredentialState`); Apple keeps the choice in Settings and
/// answers `Ok`.
pub fn sign_out(window: &Window, cx: &mut App) -> Task<Result<(), Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::sign_out(send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer.await.unwrap_or(Err(Error::CancelledByPerson))
    })
}

pub(crate) type Answer<T> = oneshot::Sender<Result<T, Error>>;
