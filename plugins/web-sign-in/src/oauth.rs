//! The authorization code flow with PKCE (RFC 7636, RFC 8252), with the id token checks of OpenID Connect Core 3.1.3.7.
//!
//! Ported from Prism `crates/prism-http/src/oauth.rs` @ d8dad48 (MIT, LICENSE-PRISM; ledger
//! third_party/prism/PORTED.md). Dropped: discovery, dynamic registration, revocation, the stored registration, the
//! secret-hiding `Debug` wrappers (secrets are `Secret` here), the `Request` type (a plain `ureq` call).

use std::collections::HashMap;
use std::fmt;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Error;

/// Seconds an id token may be past its expiry (clocks differ).
const CLOCK_SKEW: u64 = 5 * 60;
/// The most a token endpoint may answer with.
const MAX_ANSWER: u64 = 1024 * 1024;
const GOOGLE_ISSUER: &str = "https://accounts.google.com";

/// A secret that never prints.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// A secret from its text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text, for the one place that sends it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() {
            "Secret(empty)"
        } else {
            "Secret(..)"
        })
    }
}

/// One provider and client: where to ask, who is asking, for what.
#[derive(Clone, Debug)]
pub struct OAuth {
    /// The page the person signs in on.
    pub authorize_url: String,
    /// Where the code is exchanged. Empty with `code_only`.
    pub token_url: String,
    /// The app's client id with the provider.
    pub client_id: String,
    /// A secret a provider insists on for an app (a public client has none).
    pub client_secret: Option<Secret>,
    /// The issuer, which the id token's `iss` must be. `None` skips that check.
    pub issuer: Option<String>,
    /// What the app asks for. `openid` makes it an OpenID Connect sign-in (nonce and id token checks).
    pub scopes: Vec<String>,
    /// More query parameters for the authorize page (`prompt`, `login_hint`).
    pub params: Vec<(String, String)>,
    /// The link scheme the app owns (`com.example.app`): where the iPhone, the Mac and Android catch the redirect
    /// (`<scheme>:/oauth`, which a provider must list for the client). Desktops use a loopback address instead.
    pub app_scheme: String,
    /// No cookies shared with the browser (where the OS can).
    pub ephemeral: bool,
    /// Return the code and its PKCE verifier, for the app's own server to exchange.
    pub code_only: bool,
}

impl OAuth {
    /// A provider's two endpoints and the client id; `scopes` and the rest are set on the fields.
    pub fn new(
        authorize_url: impl Into<String>,
        token_url: impl Into<String>,
        client_id: impl Into<String>,
        app_scheme: impl Into<String>,
    ) -> Self {
        Self {
            authorize_url: authorize_url.into(),
            token_url: token_url.into(),
            client_id: client_id.into(),
            client_secret: None,
            issuer: None,
            scopes: Vec::new(),
            params: Vec::new(),
            app_scheme: app_scheme.into(),
            ephemeral: false,
            code_only: false,
        }
    }

    /// Google, with `openid email profile`.
    pub fn google(client_id: impl Into<String>, app_scheme: impl Into<String>) -> Self {
        let mut google = Self::new(
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
            client_id,
            app_scheme,
        );
        google.issuer = Some(GOOGLE_ISSUER.into());
        google.scopes = ["openid", "email", "profile"].map(String::from).to_vec();
        google
    }

    fn is_oidc(&self) -> bool {
        self.scopes.iter().any(|s| s == "openid")
    }

    /// The authorization URL for one sign-in.
    pub(crate) fn authorization_url(
        &self,
        redirect: &str,
        pkce: &Pkce,
        state: &str,
        nonce: Option<&str>,
    ) -> String {
        let scope = self.scopes.join(" ");
        let mut query: Vec<(&str, &str)> = vec![
            ("response_type", "code"),
            ("client_id", &self.client_id),
            ("redirect_uri", redirect),
            ("code_challenge", &pkce.challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
        ];
        if !scope.is_empty() {
            query.push(("scope", &scope));
        }
        if let Some(nonce) = nonce {
            query.push(("nonce", nonce));
        }
        query.extend(self.params.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let sep = if self.authorize_url.contains('?') {
            '&'
        } else {
            '?'
        };
        format!("{}{sep}{}", self.authorize_url, form(&query))
    }

    /// Form fields for the token endpoint with the client's credentials (RFC 6749 section 2.3.1).
    fn token_fields<'a>(&'a self, fields: &[(&'a str, &'a str)]) -> String {
        let mut body = fields.to_vec();
        body.push(("client_id", &self.client_id));
        if let Some(secret) = &self.client_secret {
            body.push(("client_secret", secret.expose()));
        }
        form(&body)
    }

    /// Everything a finished sign-in does after the redirect: checks it, then exchanges the code. Blocking.
    pub(crate) fn finish(&self, callback: &str, flight: Flight) -> Result<Tokens, Error> {
        let code = parse_callback(callback, &flight.state)?;
        let mut tokens = Tokens {
            code,
            code_verifier: flight.pkce.verifier,
            redirect_uri: flight.redirect,
            ..Tokens::default()
        };
        if self.code_only || self.token_url.is_empty() {
            return Ok(tokens);
        }
        let granted = self.exchange(&[
            ("grant_type", "authorization_code"),
            ("code", &tokens.code),
            ("redirect_uri", &tokens.redirect_uri),
            ("code_verifier", &tokens.code_verifier),
        ])?;
        tokens = Tokens {
            code: tokens.code,
            code_verifier: tokens.code_verifier,
            redirect_uri: tokens.redirect_uri,
            ..granted
        };
        self.check_tokens(&tokens, flight.nonce.as_deref(), unix_now())?;
        Ok(tokens)
    }

    /// New tokens from a refresh token. Blocking.
    pub(crate) fn refresh(&self, refresh_token: &str) -> Result<Tokens, Error> {
        let mut tokens = self.exchange(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ])?;
        if tokens.id_token.is_some() {
            self.check_tokens(&tokens, None, unix_now())?;
        }
        // The server keeps the refresh token unless it rotates it.
        tokens
            .refresh_token
            .get_or_insert_with(|| Secret::new(refresh_token));
        Ok(tokens)
    }

    fn exchange(&self, fields: &[(&str, &str)]) -> Result<Tokens, Error> {
        secure("the token endpoint", &self.token_url)?;
        let (status, body) =
            crate::system::post_form(&self.token_url, &self.token_fields(fields), MAX_ANSWER)?;
        parse_token_response(status, &body)
    }

    fn check_tokens(&self, tokens: &Tokens, nonce: Option<&str>, now: u64) -> Result<(), Error> {
        match (&tokens.id_token, self.is_oidc()) {
            (Some(token), _) => check_id_token(token.expose(), self, nonce, now).map(drop),
            (None, true) if nonce.is_some() => Err(Error::InvalidIdToken("missing".into())),
            _ => Ok(()),
        }
    }
}

/// What a sign-in keeps between opening the browser and the redirect.
pub(crate) struct Flight {
    pkce: Pkce,
    state: String,
    nonce: Option<String>,
    redirect: String,
}

impl Flight {
    /// Fresh PKCE pair, state and nonce, and the authorize address to open.
    pub(crate) fn start(config: &OAuth, redirect: String) -> Result<(Self, String), Error> {
        secure("the authorization endpoint", &config.authorize_url)?;
        let pkce = Pkce::new()?;
        let state = random_token(16)?;
        let nonce = if config.is_oidc() {
            Some(random_token(16)?)
        } else {
            None
        };
        let url = config.authorization_url(&redirect, &pkce, &state, nonce.as_deref());
        Ok((
            Self {
                pkce,
                state,
                nonce,
                redirect,
            },
            url,
        ))
    }
}

/// What the provider granted.
#[derive(Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tokens {
    /// For the provider's API.
    pub access_token: Option<Secret>,
    /// Usually `Bearer`.
    pub token_type: Option<String>,
    /// For new access tokens later; keep it in `parallax-app-storage`'s secrets.
    pub refresh_token: Option<Secret>,
    /// The id token (OpenID Connect). Its issuer, audience, expiry, subject and nonce were checked, not its
    /// signature (it came from the token endpoint over HTTPS): verify it with the provider's keys on a server.
    pub id_token: Option<Secret>,
    /// Seconds the access token lasts.
    pub expires_in: Option<u64>,
    /// The scope granted, when it differs from the one asked.
    pub scope: Option<String>,
    /// The authorization code (already used, unless `code_only`).
    pub code: String,
    /// The PKCE verifier that goes with `code`, for a server-side exchange.
    pub code_verifier: String,
    /// The redirect address used: the exchange must repeat it.
    pub redirect_uri: String,
}

impl Tokens {
    /// The id token's claims (`sub`, `email`, `name`), decoded without checking the signature: fine to show, not to trust.
    pub fn id_claims(&self) -> Option<Value> {
        self.id_token.as_ref().and_then(|t| jwt_claims(t.expose()))
    }
}

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tokens")
            .field("access_token", &self.access_token)
            .field("refresh_token", &self.refresh_token)
            .field("id_token", &self.id_token)
            .field("expires_in", &self.expires_in)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

/// A token endpoint's answer: tokens, or the provider's error.
pub(crate) fn parse_token_response(status: u16, body: &[u8]) -> Result<Tokens, Error> {
    let v: Value = serde_json::from_slice(body).map_err(|_| {
        Error::Failed(format!(
            "token endpoint: HTTP {status}: {}",
            String::from_utf8_lossy(body)
                .chars()
                .take(200)
                .collect::<String>()
        ))
    })?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    if let Some(error) = text("error") {
        return Err(Error::Provider {
            error,
            description: text("error_description"),
        });
    }
    if !(200..300).contains(&status) {
        return Err(Error::Failed(format!("token endpoint: HTTP {status}")));
    }
    // A 2xx without an access token (a misconfigured endpoint answering `{}`) is no sign-in.
    let Some(access_token) = text("access_token") else {
        return Err(Error::Failed(format!(
            "token endpoint: HTTP {status}: no access_token"
        )));
    };
    Ok(Tokens {
        access_token: Some(Secret(access_token)),
        token_type: text("token_type"),
        refresh_token: text("refresh_token").map(Secret),
        id_token: text("id_token").map(Secret),
        expires_in: v.get("expires_in").and_then(|x| {
            x.as_u64()
                .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        }),
        scope: text("scope"),
        ..Tokens::default()
    })
}

/// Checks an id token from the token endpoint (OpenID Connect Core 3.1.3.7) and returns its claims: a JWT with a signing
/// algorithm (not `none`), from this provider, for this client, not expired, about a subject, for this sign-in.
fn check_id_token(
    token: &str,
    config: &OAuth,
    nonce: Option<&str>,
    now: u64,
) -> Result<Value, Error> {
    let bad = |what: &str| Error::InvalidIdToken(what.into());
    let object = |part: &str| {
        base64url_decode(part)
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
    };
    let parts: Vec<&str> = token.split('.').collect();
    let [header, payload, _signature] = parts[..] else {
        return Err(bad("malformed"));
    };
    let (Some(header), Some(claims)) = (object(header), object(payload)) else {
        return Err(bad("malformed"));
    };
    let alg = header.get("alg").and_then(Value::as_str).unwrap_or("none");
    if alg.is_empty() || alg.eq_ignore_ascii_case("none") {
        return Err(bad("unsigned"));
    }
    let text = |k: &str| claims.get(k).and_then(Value::as_str);
    if let Some(issuer) = config.issuer.as_deref() {
        let iss = text("iss").unwrap_or_default();
        // Google also writes its issuer without the scheme.
        let google = issuer == GOOGLE_ISSUER && iss == "accounts.google.com";
        if !same_issuer(iss, issuer) && !google {
            return Err(bad("issuer"));
        }
    }
    let audiences: Vec<&str> = match claims.get("aud") {
        Some(Value::String(a)) => vec![a.as_str()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !audiences.contains(&config.client_id.as_str()) {
        return Err(bad("audience"));
    }
    // OIDC Core 3.1.3.7: a present `azp` must be this client whatever the audience
    // count; with several audiences it must also be present.
    let azp = text("azp");
    if azp.is_some_and(|azp| azp != config.client_id.as_str())
        || (audiences.len() > 1 && azp.is_none())
    {
        return Err(bad("authorized party"));
    }
    let exp = claims.get("exp").and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_f64().filter(|f| *f >= 0.).map(|f| f as u64))
    });
    if !exp.is_some_and(|exp| now < exp.saturating_add(CLOCK_SKEW)) {
        return Err(bad("expired"));
    }
    if text("sub").is_none_or(str::is_empty) {
        return Err(bad("subject"));
    }
    if let Some(nonce) = nonce
        && text("nonce") != Some(nonce)
    {
        return Err(bad("nonce"));
    }
    Ok(claims)
}

/// Whether two issuer identifiers are the same, a trailing `/` aside.
fn same_issuer(a: &str, b: &str) -> bool {
    !a.is_empty() && a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// `Ok` when `url` may carry credentials: HTTPS, or plain HTTP to this machine (development servers).
fn secure(what: &str, url: &str) -> Result<(), Error> {
    let https = url
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    let loopback = ["http://localhost", "http://127.0.0.1", "http://[::1]"]
        .iter()
        .any(|prefix| {
            url.get(..prefix.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
                && matches!(
                    url.as_bytes().get(prefix.len()),
                    None | Some(b':' | b'/' | b'?' | b'#')
                )
        });
    if https || loopback {
        Ok(())
    } else {
        Err(Error::NotHttps(what.into()))
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The code from a redirect address, after checking `state`.
pub(crate) fn parse_callback(url: &str, state: &str) -> Result<String, Error> {
    // Parameters arrive in the query, or the fragment for some providers.
    let query = url
        .split_once('?')
        .map(|(_, q)| q.split('#').next().unwrap_or(q))
        .or_else(|| url.split_once('#').map(|(_, f)| f))
        .unwrap_or_default();
    let params = parse_query(query);
    // Exactly one `state`: with two, which one the app read would be a guess.
    let states = query
        .split('&')
        .filter(|kv| decode(kv.split_once('=').map_or(*kv, |(k, _)| k)) == "state")
        .count();
    if states != 1 || params.get("state").map(String::as_str) != Some(state) {
        return Err(Error::StateMismatch);
    }
    if let Some(error) = params.get("error") {
        return Err(if error == "access_denied" {
            Error::Cancelled
        } else {
            Error::Provider {
                error: error.clone(),
                description: params.get("error_description").cloned(),
            }
        });
    }
    params
        .get("code")
        .cloned()
        .ok_or_else(|| Error::Failed("no code in the redirect".into()))
}

/// A PKCE pair (RFC 7636): a random verifier and its S256 challenge.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Pkce {
    verifier: String,
    challenge: String,
}

impl Pkce {
    fn new() -> Result<Self, Error> {
        let verifier = random_token(32)?;
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        Ok(Pkce {
            verifier,
            challenge,
        })
    }
}

/// `n` random bytes, base64url (unpadded).
fn random_token(n: usize) -> Result<String, Error> {
    Ok(base64url(&crate::system::random_bytes(n)?))
}

/// Base64url without padding (RFC 4648 section 5).
fn base64url(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = match chunk.len() {
            3 => (chunk[0] as u32) << 16 | (chunk[1] as u32) << 8 | chunk[2] as u32,
            2 => (chunk[0] as u32) << 16 | (chunk[1] as u32) << 8,
            _ => (chunk[0] as u32) << 16,
        };
        for i in 0..=chunk.len() {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// Decodes base64url or standard base64 (padding optional).
fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            b'=' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// A JWT's payload, unverified.
fn jwt_claims(jwt: &str) -> Option<Value> {
    let payload = jwt.split('.').nth(1)?;
    serde_json::from_slice(&base64url_decode(payload)?).ok()
}

/// `application/x-www-form-urlencoded`.
fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A query string's parameters (`+` is a space).
fn parse_query(q: &str) -> HashMap<String, String> {
    q.split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (decode(k), decode(v))
        })
        .collect()
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(v)) => {
                out.push(v);
                i += 2;
            }
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
