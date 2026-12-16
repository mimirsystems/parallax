//! Linux and macOS: a Unix socket the first copy listens on and later copies write their arguments to.
//!
//! Ported from tauri-apps/plugins-workspace plugins/single-instance/src/platform_impl/macos.rs @ e469f01. Copyright
//! 2019-2023 Tauri Programme within The Commons Conservancy. Apache-2.0 OR MIT, used under Apache-2.0, see
//! third_party/tauri/LICENSE-APACHE. Changed: a thread and `std` instead of tokio; the socket lives in the person's own
//! runtime directory and is `0600`; the second copy answers [`Error::AnotherCopyIsRunning`] instead of exiting; Linux
//! uses it too, instead of D-Bus.

use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_channel::mpsc::UnboundedSender;

use crate::{Error, OtherLaunch};

/// A socket path must stay under `sun_path`'s 104 bytes (macOS).
const LONGEST_SOCKET_PATH: usize = 100;
/// A launch is a working directory and arguments; a writer that sends more is not one, and is dropped.
const MAX_LAUNCH_BYTES: u64 = 4 << 20;
/// A real second copy writes and closes at once. This bounds how long a connection
/// that sends nothing can hold the single listener thread (and every later launch behind it).
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Owns the socket file; dropping it removes the file and ends the listening thread.
pub(crate) struct Lock {
    path: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Drop for Lock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the thread out of `accept`.
        UnixStream::connect(&self.path).ok();
        std::fs::remove_file(&self.path).ok();
    }
}

fn socket_path(app_id: &str) -> PathBuf {
    let name = format!("{}_si.sock", app_id.replace(['.', '-'], "_"));
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let path = dir.join(&name);
    match path.as_os_str().len() > LONGEST_SOCKET_PATH {
        true => PathBuf::from("/tmp").join(name),
        false => path,
    }
}

fn notify_first_copy(socket: &Path) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    let cwd = std::env::current_dir()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let arguments = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    stream.write_all(cwd.as_bytes())?;
    stream.write_all(b"\0\0")?;
    stream.write_all(arguments.join("\0").as_bytes())?;
    stream.flush()
}

pub(crate) fn claim(app_id: &str, sender: UnboundedSender<OtherLaunch>) -> Result<Lock, Error> {
    let path = socket_path(app_id);
    match notify_first_copy(&path) {
        Ok(()) => return Err(Error::AnotherCopyIsRunning),
        // Nobody listens: this copy is the first, and a file left by a copy that crashed goes.
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::ConnectionRefused
            ) =>
        {
            std::fs::remove_file(&path).ok();
        }
        Err(error) => return Err(Error::failed(error)),
    }
    // Two copies launched together: the loser of the bind is not an error, it hands its launch to the winner.
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) if error.kind() == ErrorKind::AddrInUse => {
            notify_first_copy(&path).map_err(Error::failed)?;
            return Err(Error::AnotherCopyIsRunning);
        }
        Err(error) => return Err(Error::failed(error)),
    };
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .map_err(Error::failed)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    std::thread::Builder::new()
        .name("single-instance".into())
        .spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut stream) = stream else { continue };
                stream.set_read_timeout(Some(READ_TIMEOUT)).ok();
                let mut text = String::new();
                // One byte past the cap tells an oversized message from one that fits:
                // it is dropped whole rather than delivered as cut-off arguments.
                let read = (&mut stream)
                    .take(MAX_LAUNCH_BYTES + 1)
                    .read_to_string(&mut text);
                if read.is_err() || text.len() as u64 > MAX_LAUNCH_BYTES {
                    continue;
                }
                let (cwd, arguments) = text.split_once("\0\0").unwrap_or_default();
                let launch = OtherLaunch {
                    arguments: arguments.split('\0').map(String::from).collect(),
                    working_directory: cwd.to_owned(),
                };
                if sender.unbounded_send(launch).is_err() {
                    break;
                }
            }
        })
        .map_err(Error::failed)?;
    Ok(Lock { path, stop })
}
