// Ported from longbridge/nsh crates/nsh-cli/src/publish_windows.rs @ e7587d98f. Copyright 2026 Longbridge. Apache-2.0,
// see third_party/nsh/LICENSE-APACHE. Ledger: third_party/nsh/PORTED.md. Parallax changes: no clap, `status` or `doctor`;
// `PARALLAX_MS_*` names; the Prism zip writer for the upload; `Send` and `login` for `--dry-run`.
//! `cargo parallax publish microsoft-store`: submits an MSIX package (`cargo parallax package
//! windows --format msix`) to the Microsoft Store with the Store submission
//! API, and with `--wait` follows its certification.
//!
//! The flow: an Azure AD token (client credentials of an Azure AD app
//! associated with Partner Center) → `GET` the app (a pending submission is
//! refused, so a person's draft in Partner Center is never overwritten) →
//! `POST` a submission, a copy of the last published one → mark its
//! packages for deletion and add the new one, with release notes in every
//! listing when given → `PUT` it → upload a ZIP holding the package to the
//! submission's blob URL → `POST commit` → with `--wait`, poll its status
//! until certification ends. A submission that fails before it is
//! committed is deleted.
//!
//! Credentials come from the environment only (`PARALLAX_MS_TENANT_ID`,
//! `PARALLAX_MS_CLIENT_ID`, `PARALLAX_MS_CLIENT_SECRET`) and are never printed.
//! HTTP goes through [`Transport`], so the flow is tested without the network.

use std::{
    path::Path,
    time::{Duration, SystemTime},
};

use anyhow::{Context as _, bail};
use serde_json::{Value, json};

use super::zip::ZipWriter;

const API: &str = "https://manage.devcenter.microsoft.com/v1.0/my/applications";
const RESOURCE: &str = "https://manage.devcenter.microsoft.com";
const ENV: [&str; 3] = [
    "PARALLAX_MS_TENANT_ID",
    "PARALLAX_MS_CLIENT_ID",
    "PARALLAX_MS_CLIENT_SECRET",
];

/// An HTTP request, as [`Transport`] sends it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

pub(crate) struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub(crate) trait Transport {
    fn send(&mut self, request: Request) -> anyhow::Result<Response>;
}

pub(crate) struct Http(ureq::Agent);

impl Transport for Http {
    fn send(&mut self, request: Request) -> anyhow::Result<Response> {
        let mut builder = ureq::http::Request::builder()
            .method(request.method)
            .uri(&request.url);
        for (name, value) in &request.headers {
            builder = builder.header(*name, value);
        }
        // Never the blob URL's signature in an error.
        let shown = request.url.split('?').next().unwrap_or_default().to_owned();
        let mut response = self
            .0
            .run(builder.body(request.body)?)
            .with_context(|| format!("{} {shown}", request.method))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(16 * 1024 * 1024)
            .read_to_vec()?;
        Ok(Response { status, body })
    }
}

pub(crate) fn http() -> Http {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30 * 60)))
        .build();
    Http(config.into())
}

/// The Store API, authorized.
pub(crate) struct Store<'a, T> {
    pub transport: &'a mut T,
    pub token: String,
}

impl<T: Transport> Store<'_, T> {
    fn call(
        &mut self,
        method: &'static str,
        url: String,
        body: Option<&Value>,
    ) -> anyhow::Result<Value> {
        let mut headers = vec![("Authorization", format!("Bearer {}", self.token))];
        if body.is_some() {
            headers.push(("Content-Type", "application/json".to_owned()));
        }
        let response = self.transport.send(Request {
            method,
            url: url.clone(),
            headers,
            body: body.map(|b| b.to_string().into_bytes()).unwrap_or_default(),
        })?;
        let text = String::from_utf8_lossy(&response.body);
        if !(200..300).contains(&response.status) {
            bail!(
                "the Store answered {method} {url} with {}: {text}",
                response.status
            );
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).with_context(|| format!("{method} {url}: not JSON"))
    }
}

/// Whether `id` may stand in an API path: letters, digits, `-` (tenant domains also `.`).
/// A `/` in a configured product id or tenant would restructure the path the bearer token calls.
fn path_id(id: &str, dot: bool) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || (dot && c == b'.'))
}

/// An Azure AD access token for the Store API.
pub(crate) fn token(
    transport: &mut impl Transport,
    tenant: &str,
    client: &str,
    secret: &str,
) -> anyhow::Result<String> {
    if !path_id(tenant, true) {
        bail!("invalid Microsoft tenant id");
    }
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "client_credentials")
        .append_pair("client_id", client)
        .append_pair("client_secret", secret)
        .append_pair("resource", RESOURCE)
        .finish();
    let response = transport.send(Request {
        method: "POST",
        url: format!("https://login.microsoftonline.com/{tenant}/oauth2/token"),
        headers: vec![(
            "Content-Type",
            "application/x-www-form-urlencoded".to_owned(),
        )],
        body: form.into_bytes(),
    })?;
    let body: Value = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
    match body["access_token"].as_str() {
        Some(token) if response.status == 200 => Ok(token.to_owned()),
        _ => bail!(
            "Azure AD refused the credentials ({}): {}",
            response.status,
            body["error_description"]
                .as_str()
                .or(body["error"].as_str())
                .unwrap_or("no reason given")
        ),
    }
}

/// What a submission carries.
pub(crate) struct Submit<'a> {
    pub app: &'a str,
    pub package_name: &'a str,
    pub package: &'a [u8],
    /// `(language or None for every listing, text)`.
    pub notes: &'a [(Option<String>, String)],
}

/// Creates, fills, uploads and commits a submission; returns its id.
pub(crate) fn submit<T: Transport>(
    store: &mut Store<'_, T>,
    s: &Submit<'_>,
) -> anyhow::Result<String> {
    if !path_id(s.app, false) {
        bail!("invalid Microsoft Store product id");
    }
    let app = store.call("GET", format!("{API}/{}", s.app), None)?;
    if let Some(pending) = app["pendingApplicationSubmission"]["id"].as_str() {
        bail!(
            "the app has a pending submission ({pending}) in Partner Center: finish or delete it first"
        );
    }
    let mut submission = store.call("POST", format!("{API}/{}/submissions", s.app), None)?;
    let id = submission["id"]
        .as_str()
        .context("the Store returned a submission without an id")?
        .to_owned();
    let result = fill_and_commit(store, s, &mut submission, &id);
    if result.is_err() {
        let _ = store.call("DELETE", format!("{API}/{}/submissions/{id}", s.app), None);
    }
    result.map(|()| id)
}

fn fill_and_commit<T: Transport>(
    store: &mut Store<'_, T>,
    s: &Submit<'_>,
    submission: &mut Value,
    id: &str,
) -> anyhow::Result<()> {
    let upload_url = submission["fileUploadUrl"]
        .as_str()
        .context("the Store returned a submission without fileUploadUrl")?
        .to_owned();
    edit(submission, s.package_name, s.notes)?;
    store.call(
        "PUT",
        format!("{API}/{}/submissions/{id}", s.app),
        Some(submission),
    )?;
    let zip = upload_zip(s.package_name, s.package)?;
    let response = store.transport.send(Request {
        method: "PUT",
        url: upload_url,
        headers: vec![
            ("x-ms-blob-type", "BlockBlob".to_owned()),
            ("Content-Type", "application/zip".to_owned()),
        ],
        body: zip,
    })?;
    if !(200..300).contains(&response.status) {
        bail!("uploading the package failed ({})", response.status);
    }
    store.call(
        "POST",
        format!("{API}/{}/submissions/{id}/commit", s.app),
        None,
    )?;
    Ok(())
}

/// Replaces the submission's packages with `package_name` and sets the
/// release notes of its listings.
fn edit(
    submission: &mut Value,
    package_name: &str,
    notes: &[(Option<String>, String)],
) -> anyhow::Result<()> {
    let packages = submission["applicationPackages"]
        .as_array_mut()
        .context("the submission has no applicationPackages")?;
    for package in packages.iter_mut() {
        package["fileStatus"] = json!("PendingDelete");
    }
    packages.push(json!({
        "fileName": package_name,
        "fileStatus": "PendingUpload",
        "minimumDirectXVersion": "None",
        "minimumSystemRam": "None",
    }));
    if notes.is_empty() {
        return Ok(());
    }
    let listings = submission["listings"]
        .as_object_mut()
        .context("the submission has no listings")?;
    for (language, text) in notes {
        match language {
            None => {
                for listing in listings.values_mut() {
                    listing["baseListing"]["releaseNotes"] = json!(text);
                }
            }
            Some(language) => {
                let listing = listings
                    .iter_mut()
                    .find(|(l, _)| l.eq_ignore_ascii_case(language))
                    .map(|(_, v)| v)
                    .with_context(|| {
                        format!("the app has no `{language}` listing in Partner Center")
                    })?;
                listing["baseListing"]["releaseNotes"] = json!(text);
            }
        }
    }
    Ok(())
}

/// The ZIP the Store reads uploaded packages from.
fn upload_zip(name: &str, data: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Vec::new());
    zip.add(name, data, SystemTime::now())?;
    Ok(zip.finish()?)
}

/// How a submission's status reads: done, in progress or failed.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum State {
    Published,
    InProgress,
    Failed,
}

pub(crate) fn state(status: &str) -> State {
    match status {
        "Published" | "Release" => State::Published,
        s if s.ends_with("Failed") || s == "Canceled" => State::Failed,
        _ => State::InProgress,
    }
}

fn credentials() -> anyhow::Result<(String, String, String)> {
    let missing: Vec<_> = ENV
        .iter()
        .filter(|v| std::env::var(v).map_or(true, |s| s.is_empty()))
        .copied()
        .collect();
    if !missing.is_empty() {
        bail!(
            "set {} (an Azure AD app associated with Partner Center)",
            missing.join(", ")
        );
    }
    let get = |v: &str| std::env::var(v).unwrap_or_default();
    Ok((get(ENV[0]), get(ENV[1]), get(ENV[2])))
}

fn status_of<T: Transport>(
    store: &mut Store<'_, T>,
    app: &str,
    id: &str,
) -> anyhow::Result<(String, Value)> {
    let status = store.call("GET", format!("{API}/{app}/submissions/{id}/status"), None)?;
    let name = status["status"].as_str().unwrap_or("Unknown").to_owned();
    Ok((name, status))
}

/// What `publish microsoft-store` sends.
pub(crate) struct Send<'a> {
    pub package: &'a Path,
    pub product_id: &'a str,
    pub notes: &'a [(Option<String>, String)],
    pub wait: bool,
}

/// The Azure AD credentials, checked and traded for a token: what `--dry-run` proves.
pub(crate) fn login(transport: &mut impl Transport) -> anyhow::Result<String> {
    let (tenant, client, secret) = credentials()?;
    token(transport, &tenant, &client, &secret)
}

pub(crate) fn send(send: &Send<'_>) -> anyhow::Result<()> {
    let package = send.package;
    let data = std::fs::read(package).with_context(|| format!("read {}", package.display()))?;
    let mut transport = http();
    let token = login(&mut transport)?;
    let mut store = Store {
        transport: &mut transport,
        token,
    };
    println!("  submitting {} to the Microsoft Store", package.display());
    let file_name = package
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "app.msix".to_owned());
    let app = send.product_id;
    let id = submit(
        &mut store,
        &Submit {
            app,
            package_name: &file_name,
            package: &data,
            notes: send.notes,
        },
    )?;
    println!("  committed submission {id} of app {app}");
    if !send.wait {
        println!("Certification runs in the Store; add --wait to follow it.");
        return Ok(());
    }
    wait(&mut store, app, &id)
}

/// The app's name in Partner Center, which proves the product id and the credentials belong together.
pub(crate) fn app_name(store_id: &str) -> anyhow::Result<String> {
    let mut transport = http();
    let token = login(&mut transport)?;
    let mut store = Store {
        transport: &mut transport,
        token,
    };
    let app = store.call("GET", format!("{API}/{store_id}"), None)?;
    Ok(app["primaryName"].as_str().unwrap_or("?").to_owned())
}

fn wait<T: Transport>(store: &mut Store<'_, T>, app: &str, id: &str) -> anyhow::Result<()> {
    println!("  waiting for certification");
    let mut last = String::new();
    loop {
        let (name, status) = status_of(store, app, id)?;
        if name != last {
            println!("  submission {id}: {name}");
            last = name.clone();
        }
        match state(&name) {
            State::Published => return Ok(()),
            State::Failed => bail!(
                "submission {id}: {name}: {}",
                status["statusDetails"]["errors"]
            ),
            State::InProgress => std::thread::sleep(Duration::from_secs(60)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        requests: Vec<Request>,
        responses: Vec<(u16, String)>,
    }

    impl Transport for Fake {
        fn send(&mut self, request: Request) -> anyhow::Result<Response> {
            self.requests.push(request);
            let (status, body) = self.responses.remove(0);
            Ok(Response {
                status,
                body: body.into_bytes(),
            })
        }
    }

    fn submission() -> String {
        json!({
            "id": "1152921504",
            "fileUploadUrl": "https://blob.example/x?sig=secret",
            "applicationPackages": [{ "fileName": "old.msix", "fileStatus": "Uploaded" }],
            "listings": { "en-us": { "baseListing": { "releaseNotes": "" } }, "zh-cn": { "baseListing": {} } },
        })
        .to_string()
    }

    #[test]
    fn a_submission_replaces_the_package_uploads_and_commits() {
        let mut fake = Fake {
            requests: vec![],
            responses: vec![
                (200, "{}".into()),
                (201, submission()),
                (200, "{}".into()),
                (201, String::new()),
                (202, r#"{"status":"CommitStarted"}"#.into()),
            ],
        };
        let mut store = Store {
            transport: &mut fake,
            token: "t".into(),
        };
        let notes = [
            (None, "Faster".to_owned()),
            (Some("zh-CN".to_owned()), "更快".to_owned()),
        ];
        let id = submit(
            &mut store,
            &Submit {
                app: "9N1",
                package_name: "App.msix",
                package: b"PK",
                notes: &notes,
            },
        )
        .unwrap();
        assert_eq!(id, "1152921504");
        let methods: Vec<_> = fake
            .requests
            .iter()
            .map(|r| (r.method, r.url.clone()))
            .collect();
        assert_eq!(methods[0], ("GET", format!("{API}/9N1")));
        assert_eq!(methods[1], ("POST", format!("{API}/9N1/submissions")));
        assert_eq!(
            methods[2],
            ("PUT", format!("{API}/9N1/submissions/1152921504"))
        );
        assert_eq!(
            methods[3],
            ("PUT", "https://blob.example/x?sig=secret".to_owned())
        );
        assert_eq!(
            methods[4].1,
            format!("{API}/9N1/submissions/1152921504/commit")
        );
        let put: Value = serde_json::from_slice(&fake.requests[2].body).unwrap();
        assert_eq!(put["applicationPackages"][0]["fileStatus"], "PendingDelete");
        assert_eq!(put["applicationPackages"][1]["fileName"], "App.msix");
        assert_eq!(
            put["listings"]["en-us"]["baseListing"]["releaseNotes"],
            "Faster"
        );
        assert_eq!(
            put["listings"]["zh-cn"]["baseListing"]["releaseNotes"],
            "更快"
        );
        assert!(
            fake.requests[3]
                .headers
                .contains(&("x-ms-blob-type", "BlockBlob".to_owned()))
        );
        let body = &fake.requests[3].body;
        assert!(body.starts_with(b"PK"));
        assert!(body.windows(8).any(|w| w == b"App.msix"));
    }

    #[test]
    fn a_failed_upload_deletes_the_submission() {
        let mut fake = Fake {
            requests: vec![],
            responses: vec![
                (200, "{}".into()),
                (201, submission()),
                (200, "{}".into()),
                (403, String::new()),
                (204, String::new()),
            ],
        };
        let mut store = Store {
            transport: &mut fake,
            token: "t".into(),
        };
        assert!(
            submit(
                &mut store,
                &Submit {
                    app: "9N1",
                    package_name: "a.msix",
                    package: b"",
                    notes: &[]
                }
            )
            .is_err()
        );
        let last = fake.requests.last().unwrap();
        assert_eq!(
            (last.method, last.url.as_str()),
            ("DELETE", &*format!("{API}/9N1/submissions/1152921504"))
        );
    }

    #[test]
    fn a_pending_submission_is_left_alone() {
        let mut fake = Fake {
            requests: vec![],
            responses: vec![(200, r#"{"pendingApplicationSubmission":{"id":"7"}}"#.into())],
        };
        let mut store = Store {
            transport: &mut fake,
            token: "t".into(),
        };
        let err = submit(
            &mut store,
            &Submit {
                app: "9N1",
                package_name: "a.msix",
                package: b"",
                notes: &[],
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("pending submission (7)"));
        assert_eq!(fake.requests.len(), 1);
    }

    #[test]
    fn states() {
        assert_eq!(state("Published"), State::Published);
        assert_eq!(state("CertificationFailed"), State::Failed);
        assert_eq!(state("Certification"), State::InProgress);
    }
}
