//! What the OAuth code needs from the system: random bytes and one form post.

use crate::Error;

#[cfg(not(target_family = "wasm"))]
pub(crate) fn random_bytes(n: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![0u8; n];
    getrandom::fill(&mut bytes).map_err(|e| Error::Failed(format!("no random source: {e}")))?;
    Ok(bytes)
}

/// Posts `body` as a form to `url`, with no redirects (the credentials go to this address and no other), and answers
/// with the status and at most `limit` bytes of body, whatever the status.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn post_form(url: &str, body: &str, limit: u64) -> Result<(u16, Vec<u8>), Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut answer = agent
        .post(url)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept", "application/json")
        .send(body.as_bytes())
        .map_err(|e| Error::Network(e.to_string()))?;
    let status = answer.status().as_u16();
    let body = answer
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| Error::Network(e.to_string()))?;
    Ok((status, body))
}

#[cfg(target_family = "wasm")]
pub(crate) fn random_bytes(_n: usize) -> Result<Vec<u8>, Error> {
    Err(Error::NotAvailable)
}

#[cfg(target_family = "wasm")]
pub(crate) fn post_form(_url: &str, _body: &str, _limit: u64) -> Result<(u16, Vec<u8>), Error> {
    Err(Error::NotAvailable)
}
