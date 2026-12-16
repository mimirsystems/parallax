// Ported from longbridge/nsh crates/nsh-cli/src/publish_ios.rs @ e7587d98f (`Asc`, `wait_for_build`, `prepare_version`,
// `submit`, the version states) and store.rs (`query_value`). Copyright 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE-APACHE. Ledger: third_party/nsh/PORTED.md. Parallax changes: the app is found by its bundle id
// (no app id setting); the token is signed with jwt.rs; the HTTP transport is microsoft_store's; no TestFlight groups,
// export compliance, phased release, Mac App Store or listing here (listing.rs); iOS only.
//! `cargo parallax publish app-store --public`: after `altool` uploaded the build, waits for Apple to process it, puts
//! it on an App Store version of the app (made or reused) and submits that for App Review. The release itself happens
//! when Apple approves it (`AFTER_APPROVAL`).

use std::time::Duration;

use anyhow::{Context as _, bail, ensure};
use serde_json::{Value, json};

use super::appstore::AscKey;
use super::jwt;
use super::microsoft_store::{Request, Transport};

const API: &str = "https://api.appstoreconnect.apple.com/v1";

/// The App Store Connect API over a [`Transport`], signing a fresh token per call: a long processing wait outlives any one.
pub(crate) struct Asc<'a> {
    pub transport: &'a mut dyn Transport,
    pub key: &'a AscKey,
    pub now: fn() -> u64,
}

impl Asc<'_> {
    /// An ES256 token for the API key, good for two minutes.
    fn token(&self) -> anyhow::Result<String> {
        let now = (self.now)();
        let pem = std::fs::read_to_string(&self.key.path).context("the App Store Connect key")?;
        let der = jwt::pkcs8_der(&pem).map_err(anyhow::Error::msg)?;
        jwt::es256(
            &der,
            &json!({"alg":"ES256", "kid":self.key.id, "typ":"JWT"}),
            &json!({"iss":self.key.issuer, "iat":now, "exp":now + 120, "aud":"appstoreconnect-v1"}),
        )
        .map_err(anyhow::Error::msg)
    }

    pub(crate) fn call(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<Value>,
    ) -> anyhow::Result<Value> {
        let token = self.token()?;
        let mut headers = vec![("Authorization", format!("Bearer {token}"))];
        if body.is_some() {
            headers.push(("Content-Type", "application/json".to_owned()));
        }
        let response = self.transport.send(Request {
            method,
            url: format!("{API}/{path}"),
            headers,
            body: body.map(|b| b.to_string().into_bytes()).unwrap_or_default(),
        })?;
        let value: Value = if response.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&response.body).with_context(|| {
                format!(
                    "App Store Connect returned HTTP {} with an invalid JSON response",
                    response.status
                )
            })?
        };
        if !(200..300).contains(&response.status) {
            let errors = value["errors"]
                .as_array()
                .map(|errors| {
                    errors
                        .iter()
                        .map(|e| {
                            format!(
                                "{}: {}",
                                e["code"].as_str().unwrap_or("UNKNOWN"),
                                e["detail"]
                                    .as_str()
                                    .or(e["title"].as_str())
                                    .unwrap_or("request rejected")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                })
                .unwrap_or_default();
            bail!(
                "App Store Connect {method} {} HTTP {}: {errors}",
                path.split('?').next().unwrap_or(path),
                response.status
            );
        }
        Ok(value)
    }

    pub(crate) fn get(&mut self, path: &str) -> anyhow::Result<Value> {
        self.call("GET", path, None)
    }

    pub(crate) fn list(&mut self, path: &str) -> anyhow::Result<Vec<Value>> {
        Ok(self.get(path)?["data"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    /// Every item of the collection at `path`, page after page: 200 a page,
    /// the most App Store Connect returns, then its `links.next`.
    pub(crate) fn list_all(&mut self, path: &str) -> anyhow::Result<Vec<Value>> {
        let separator = if path.contains('?') { '&' } else { '?' };
        let mut next = Some(format!("{path}{separator}limit=200"));
        let mut items = Vec::new();
        while let Some(path) = next.take() {
            let page = self.get(&path)?;
            items.extend(page["data"].as_array().cloned().unwrap_or_default());
            if let Some(url) = page["links"]["next"].as_str() {
                // The token goes to App Store Connect's API only.
                let rest = url
                    .strip_prefix(&format!("{API}/"))
                    .context("App Store Connect's next page is outside its API")?;
                ensure!(
                    rest != path,
                    "App Store Connect's next page is the same page"
                );
                next = Some(rest.to_owned());
            }
        }
        Ok(items)
    }
}

pub(crate) fn resource_id(response: &Value) -> anyhow::Result<&str> {
    id_of(&response["data"])
}

/// A resource's ID, checked so that it cannot change an API path.
pub(crate) fn id_of(resource: &Value) -> anyhow::Result<&str> {
    let id = resource["id"]
        .as_str()
        .context("App Store Connect response has no resource ID")?;
    ensure!(
        !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "invalid App Store Connect resource ID"
    );
    Ok(id)
}

pub(crate) fn link(kind: &str, id: &str) -> Value {
    json!({"data":{"type":kind, "id":id}})
}
pub(crate) fn query_value(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// How long and how often to ask whether Apple has processed the build.
pub(crate) struct Wait {
    pub timeout: Duration,
    pub poll: Duration,
    pub sleep: fn(Duration),
}

/// App Store states in which a version can still be edited.
const EDITABLE: [&str; 6] = [
    "PREPARE_FOR_SUBMISSION",
    "DEVELOPER_REJECTED",
    "REJECTED",
    "METADATA_REJECTED",
    "INVALID_BINARY",
    "READY_FOR_REVIEW",
];

/// App Store states of a version that was released.
const RELEASED: [&str; 5] = [
    "READY_FOR_SALE",
    "READY_FOR_DISTRIBUTION",
    "REPLACED_WITH_NEW_VERSION",
    "DEVELOPER_REMOVED_FROM_SALE",
    "REMOVED_FROM_SALE",
];

fn version_state(version: &Value) -> &str {
    version["attributes"]["appVersionState"]
        .as_str()
        .or(version["attributes"]["appStoreState"].as_str())
        .unwrap_or("UNKNOWN")
}

/// The numeric ID of the app with bundle id `bundle_id`.
fn app_id(asc: &mut Asc, bundle_id: &str) -> anyhow::Result<String> {
    let apps = asc.list(&format!("apps?filter[bundleId]={}", query_value(bundle_id)))?;
    match apps.first() {
        Some(app) => Ok(id_of(app)?.to_owned()),
        None => bail!(
            "App Store Connect has no app with bundle id {bundle_id}: create it in App Store Connect first"
        ),
    }
}

/// Waits for the uploaded build `build` of `version` to be processed and returns it.
fn wait_for_build(
    asc: &mut Asc,
    wait: &Wait,
    app_id: &str,
    version: &str,
    build: &str,
) -> anyhow::Result<Value> {
    let path = format!(
        "builds?filter[app]={app_id}&filter[version]={}&filter[preReleaseVersion.version]={}&filter[preReleaseVersion.platform]=IOS&limit=1",
        query_value(build),
        query_value(version),
    );
    let mut waited = Duration::ZERO;
    loop {
        if let Some(found) = asc.list(&path)?.into_iter().next() {
            match found["attributes"]["processingState"].as_str() {
                Some("VALID") => return Ok(found),
                Some(state @ ("INVALID" | "FAILED")) => bail!(
                    "Apple could not process build {version} ({build}): {state}; App Store Connect emails the reason"
                ),
                _ => {}
            }
        }
        ensure!(
            waited < wait.timeout,
            "build {version} ({build}) is still processing after {} minutes; submit it from App Store Connect later",
            wait.timeout.as_secs() / 60
        );
        (wait.sleep)(wait.poll);
        waited += wait.poll;
    }
}

/// Creates the App Store version, or reuses the one with the same version string, else the editable one (a new app's
/// "1.0"), giving it the version string; attaches the build and sets the release to follow approval.
fn prepare_version(
    asc: &mut Asc,
    app_id: &str,
    version: &str,
    build_id: &str,
) -> anyhow::Result<(String, bool)> {
    let release_type = "AFTER_APPROVAL";
    let versions = asc.list_all(&format!(
        "apps/{app_id}/appStoreVersions?filter[platform]=IOS"
    ))?;
    let same = versions
        .iter()
        .find(|v| v["attributes"]["versionString"].as_str() == Some(version));
    // App Store Connect keeps one editable version per platform, and a new app's record comes with one ("1.0"): it
    // takes the version string rather than a second version being created.
    let editable = versions
        .iter()
        .find(|v| EDITABLE.contains(&version_state(v)));
    let found = same.or(editable);
    // An app's first version takes no release notes: App Store Connect refuses them until one was released.
    let released_before = versions.iter().any(|v| {
        RELEASED.contains(&version_state(v)) && found.is_none_or(|f| id_of(f).ok() != id_of(v).ok())
    });
    let id = match found {
        Some(found) => {
            let state = version_state(found);
            ensure!(
                EDITABLE.contains(&state),
                "App Store version {version} is {state} and can no longer change; raise app.version"
            );
            let id = id_of(found)?.to_owned();
            let mut attributes = json!({"releaseType":release_type});
            if let Some(other) = found["attributes"]["versionString"]
                .as_str()
                .filter(|other| *other != version)
            {
                println!(
                    "  App Store version {other} ({state}) becomes {version}: App Store Connect keeps one editable version"
                );
                attributes["versionString"] = json!(version);
            }
            asc.call(
                "PATCH",
                &format!("appStoreVersions/{id}"),
                Some(json!({"data":{"type":"appStoreVersions", "id":id, "attributes":attributes}})),
            )?;
            asc.call(
                "PATCH",
                &format!("appStoreVersions/{id}/relationships/build"),
                Some(link("builds", build_id)),
            )?;
            id
        }
        None => {
            let created = asc.call(
                "POST",
                "appStoreVersions",
                Some(json!({"data":{"type":"appStoreVersions",
                    "attributes":{"platform":"IOS", "versionString":version, "releaseType":release_type},
                    "relationships":{"app":link("apps", app_id), "build":link("builds", build_id)}}})),
            )?;
            resource_id(&created)?.to_owned()
        }
    };
    Ok((id, released_before))
}

/// Submits the version for App Review, reusing a submission not yet sent.
fn submit(asc: &mut Asc, app_id: &str, version_id: &str) -> anyhow::Result<()> {
    let open = asc.list(&format!(
        "reviewSubmissions?filter[app]={app_id}&filter[platform]=IOS&filter[state]=READY_FOR_REVIEW"
    ))?;
    let submission = match open.first() {
        Some(found) => id_of(found)?.to_owned(),
        None => {
            let created = asc.call(
                "POST",
                "reviewSubmissions",
                Some(
                    json!({"data":{"type":"reviewSubmissions", "attributes":{"platform":"IOS"},
                    "relationships":{"app":link("apps", app_id)}}}),
                ),
            )?;
            resource_id(&created)?.to_owned()
        }
    };
    asc.call(
        "POST",
        "reviewSubmissionItems",
        Some(json!({"data":{"type":"reviewSubmissionItems",
            "relationships":{"reviewSubmission":link("reviewSubmissions", &submission),
                "appStoreVersion":link("appStoreVersions", version_id)}}})),
    )?;
    asc.call(
        "PATCH",
        &format!("reviewSubmissions/{submission}"),
        Some(json!({"data":{"type":"reviewSubmissions", "id":submission,
            "attributes":{"submitted":true}}})),
    )?;
    Ok(())
}

/// After the upload: waits for the build, attaches it to the App Store version of `version` and submits that for
/// App Review. `listing` runs between the two, with the app's and the version's ids and whether an earlier version was released
/// (the store listing, listing.rs).
pub(crate) fn submit_for_review(
    asc: &mut Asc,
    wait: &Wait,
    bundle_id: &str,
    version: &str,
    build: &str,
    listing: impl FnOnce(&mut Asc, &str, &str, bool) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let app = app_id(asc, bundle_id)?;
    println!("  waiting for Apple to process build {version} ({build})");
    let built = wait_for_build(asc, wait, &app, version, build)?;
    let build_id = id_of(&built)?.to_owned();
    let (version_id, released_before) = prepare_version(asc, &app, version, &build_id)?;
    println!("  App Store version {version} has the build");
    listing(asc, &app, &version_id, released_before)?;
    submit(asc, &app, &version_id)?;
    println!("  version {version} is submitted for App Review");
    Ok(())
}
