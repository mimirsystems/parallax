//! Windows and Linux: the default browser, and a server for one request on `127.0.0.1` that catches the redirect
//! (RFC 8252 section 7.3: a loopback redirect, any port).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};

use crate::Error;

/// How long the page waits for the person: the sign-in is given up after this.
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// What the browser sees once the redirect came. No script, no outside resource.
const THANKS: &str = "<!doctype html><meta charset=utf-8><title>Signed in</title><p>You can close this tab and go back to the app.";

pub(crate) struct Redirect {
    listener: TcpListener,
    port: u16,
}

impl Redirect {
    /// Binds a port on the loopback address only; the app's scheme is not used here.
    pub(crate) fn prepare(_app_scheme: &str) -> Result<Self, Error> {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).map_err(|e| Error::Failed(e.to_string()))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| Error::Failed(e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| Error::Failed(e.to_string()))?
            .port();
        Ok(Self { listener, port })
    }

    pub(crate) fn uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }
}

/// The `state` this sign-in sent the browser out with, from the authorize address.
fn state_in(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(key, _)| *key == "state")
        .map(|(_, value)| value.to_owned())
}

/// Waits for this sign-in's callback: the request line's target, or why none came.
/// A callback whose `state` is not this sign-in's (a port probe, a stray earlier
/// request) is answered and ignored — only a match, or the provider's own `error`,
/// ends the wait; `finish` re-checks `state` regardless.
fn catch(
    redirect: &Redirect,
    gone: &mut oneshot::Sender<Result<String, Error>>,
    expected_state: Option<&str>,
) -> Result<String, Error> {
    let started = Instant::now();
    loop {
        if gone.is_canceled() {
            return Err(Error::Cancelled);
        }
        if started.elapsed() > PATIENCE {
            return Err(Error::Cancelled);
        }
        let mut stream = match redirect.listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(Error::Failed(e.to_string())),
        };
        // A connection that says nothing must not hold the sign-in.
        stream.set_nonblocking(false).ok();
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
        // Read until the head ends: one `read` may hold only a fragment of the request line.
        let mut bytes: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 1024];
        while !bytes.windows(4).any(|w| w == b"\r\n\r\n") && bytes.len() < 8192 {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => bytes.extend_from_slice(&chunk[..read]),
                Err(_) => break,
            }
        }
        let head = String::from_utf8_lossy(&bytes);
        let target = head.lines().next().and_then(|line| {
            let mut parts = line.split(' ');
            (parts.next() == Some("GET"))
                .then(|| parts.next())
                .flatten()
                .map(str::to_owned)
        });
        // Anything but the callback (a favicon, a probe) is answered and ignored.
        let Some(target) = target.filter(|t| t == "/callback" || t.starts_with("/callback?"))
        else {
            stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                )
                .ok();
            continue;
        };
        let query = target.split_once('?').map_or("", |(_, q)| q);
        let params: Vec<(&str, &str)> = query
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .collect();
        let provider_error = params.iter().any(|(key, _)| *key == "error");
        let state_ok = expected_state.is_none_or(|expected| {
            params.iter().filter(|(key, _)| *key == "state").count() == 1
                && params
                    .iter()
                    .find(|(key, _)| *key == "state")
                    .is_some_and(|(_, value)| *value == expected)
        });
        if !state_ok && !provider_error {
            stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                )
                .ok();
            continue;
        }
        let answer = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{THANKS}",
            THANKS.len()
        );
        stream.write_all(answer.as_bytes()).ok();
        return Ok(target);
    }
}

pub(crate) fn open(
    redirect: Redirect,
    url: String,
    _ephemeral: bool,
    _window: &Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    let expected_state = state_in(&url);
    cx.open_url(&url);
    let base = format!("http://127.0.0.1:{}", redirect.port);
    let (mut send, mut answer) = oneshot::channel::<Result<String, Error>>();
    let waiting = cx.background_executor().spawn(async move {
        let caught = catch(&redirect, &mut send, expected_state.as_deref())
            .map(|target| format!("{base}{target}"));
        send.send(caught).ok();
    });
    cx.spawn(async move |_| {
        // The thread notices a dropped task (the sender's `is_canceled`) within a tenth of a second.
        let _waiting = waiting;
        (&mut answer).await.unwrap_or(Err(Error::Cancelled))
    })
}
