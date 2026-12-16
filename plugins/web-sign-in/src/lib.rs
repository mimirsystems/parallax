//! Sign in through the OS's own browser, and OAuth's code exchange with PKCE: [`sign_in`] opens the provider's page in
//! `ASWebAuthenticationSession` (iPhone, Mac), a Custom Tab (Android) or the default browser with a one-shot loopback
//! server (Windows, Linux), catches the redirect and exchanges the code. Per target: README.md.

mod browser;
mod error;
mod oauth;
mod system;

use parallax::gpui::{App, Task, Window};

pub use error::Error;
pub use oauth::{OAuth, Secret, Tokens};

/// Android's side of the redirect: hand every link the app was opened by (`parallax::on_app_opened`'s) to this. It is
/// `true` when the link answered the sign-in that waits, and the app does nothing more with it.
#[cfg(target_os = "android")]
pub use browser::finish_with_link;

/// The same function elsewhere: no link comes that way, so it answers `false`.
#[cfg(not(target_os = "android"))]
pub fn finish_with_link(_link: &str) -> bool {
    false
}

/// Opens the sign-in browser for `config`, waits for the redirect, and exchanges the code (unless `config.code_only`).
/// Dropping the task closes what it can (the iPhone's and Mac's sheet, the loopback server).
///
/// The answer is [`Error::Cancelled`] when the person closed the browser or refused, [`Error::StateMismatch`] for a
/// redirect that is not this sign-in's, and [`Error::NotAvailable`] on the web.
pub fn sign_in(config: OAuth, window: &Window, cx: &mut App) -> Task<Result<Tokens, Error>> {
    let redirect = match browser::Redirect::prepare(&config.app_scheme) {
        Ok(redirect) => redirect,
        Err(error) => return Task::ready(Err(error)),
    };
    let (flight, url) = match oauth::Flight::start(&config, redirect.uri()) {
        Ok(started) => started,
        Err(error) => return Task::ready(Err(error)),
    };
    let opened = browser::open(redirect, url, config.ephemeral, window, cx);
    cx.spawn(async move |cx| {
        let callback = opened.await?;
        cx.background_executor()
            .spawn(async move { config.finish(&callback, flight) })
            .await
    })
}

/// New tokens from a refresh token, on a background thread. The answer keeps the refresh token unless the provider
/// rotates it.
pub fn refresh(config: OAuth, refresh_token: Secret, cx: &App) -> Task<Result<Tokens, Error>> {
    cx.background_executor()
        .spawn(async move { config.refresh(refresh_token.expose()) })
}
