//! Play, pause, next and what is playing: the keyboard's media keys, the lock screen, the media overlay, a headset's
//! buttons. The Windows side is ported from souvlaki; the Mac, iPhone and Linux sides depend on it. Per target:
//! README.md.

mod error;
mod types;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;

#[cfg(any(target_vendor = "apple", target_os = "linux"))]
mod souvlaki_backend;
#[cfg(any(target_vendor = "apple", target_os = "linux"))]
use souvlaki_backend as backend;

#[cfg(not(any(windows, target_vendor = "apple", target_os = "linux")))]
mod unsupported;
#[cfg(not(any(windows, target_vendor = "apple", target_os = "linux")))]
use unsupported as backend;

pub use error::Error;
pub use types::{MediaControlsConfig, MediaKey, MediaKind, NowPlaying, Playback};

use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use parallax::gpui::{App, Task, Window};

/// The app's media controls: what the OS shows as playing, and what the person presses. Dropping it takes them away.
pub struct MediaControls {
    backend: backend::Backend,
    _pump: Option<Task<()>>,
}

impl MediaControls {
    /// What the lock screen or overlay shows.
    pub fn set_now_playing(&self, now: &NowPlaying) -> Result<(), Error> {
        self.backend.set_now_playing(now)
    }

    /// Whether it plays. Say it when it changes, the position included: the OS counts on from there.
    pub fn set_playback(&self, playback: Playback) -> Result<(), Error> {
        self.backend.set_playback(playback)
    }
}

/// The window's handle on Windows, where the overlay belongs to a window.
#[cfg(windows)]
fn window_handle(window: &Window) -> Result<isize, Error> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(handle.hwnd.get()),
        _ => Err(Error::NotAvailable),
    }
}

/// Puts the app's controls on `window` (Windows' overlay belongs to a window; elsewhere it is the app's) and calls
/// `on_key` on the main thread for each press. Make them once the window is open, on the main thread. A Mac or iPhone
/// shows the controls once something is playing.
pub fn start_media_controls(
    config: MediaControlsConfig,
    window: &Window,
    mut on_key: impl FnMut(MediaKey, &mut App) + 'static,
    cx: &mut App,
) -> Task<Result<MediaControls, Error>> {
    let (sender, mut receiver) = unbounded();
    let send = move |key| {
        sender.unbounded_send(key).ok();
    };
    #[cfg(windows)]
    let backend = window_handle(window).and_then(|hwnd| backend::Backend::new(hwnd, &config, send));
    #[cfg(not(windows))]
    let backend = {
        let _ = window;
        backend::Backend::new(&config, send)
    };
    Task::ready(backend.map(|backend| {
        let pump = cx.spawn(async move |cx| {
            while let Some(key) = receiver.next().await {
                cx.update(|cx| on_key(key, cx));
            }
        });
        MediaControls {
            backend,
            _pump: Some(pump),
        }
    }))
}

#[cfg(windows)]
impl MediaControls {
    /// The controls of a window by its `HWND`, for code that has the handle and no `Window` (parallax-inlay-video's
    /// player, whose engine takes the keys on its own thread). `on_key` is called on a thread Windows chooses. Make
    /// them on the window's own thread.
    pub fn for_hwnd(
        hwnd: isize,
        config: &MediaControlsConfig,
        on_key: impl Fn(MediaKey) + Send + Sync + 'static,
    ) -> Result<Self, Error> {
        Ok(MediaControls {
            backend: backend::Backend::new(hwnd, config, on_key)?,
            _pump: None,
        })
    }
}
