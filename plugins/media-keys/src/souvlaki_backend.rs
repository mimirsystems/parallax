//! Every desktop and the iPhone, through souvlaki (MIT): Windows' System Media Transport Controls, the Mac's and
//! iPhone's MPRemoteCommandCenter and MPNowPlayingInfoCenter, and MPRIS.

use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

use crate::{Error, MediaControlsConfig, MediaKey, NowPlaying, Playback};

pub(crate) struct Backend {
    controls: std::cell::RefCell<MediaControls>,
}

/// souvlaki's event → ours; `None` for what an app does not hear (raise, quit, volume, open).
fn key(event: MediaControlEvent) -> Option<MediaKey> {
    Some(match event {
        MediaControlEvent::Play => MediaKey::Play,
        MediaControlEvent::Pause => MediaKey::Pause,
        MediaControlEvent::Toggle => MediaKey::PlayPause,
        MediaControlEvent::Stop => MediaKey::Stop,
        MediaControlEvent::Next => MediaKey::Next,
        MediaControlEvent::Previous => MediaKey::Previous,
        MediaControlEvent::Seek(SeekDirection::Forward)
        | MediaControlEvent::SeekBy(SeekDirection::Forward, _) => MediaKey::SeekForward,
        MediaControlEvent::Seek(SeekDirection::Backward)
        | MediaControlEvent::SeekBy(SeekDirection::Backward, _) => MediaKey::SeekBackward,
        MediaControlEvent::SetPosition(MediaPosition(at)) => MediaKey::SeekTo(at),
        _ => return None,
    })
}

/// MPRIS names are letters, digits and `_`.
fn dbus_name(app_id: &str) -> String {
    app_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

impl Backend {
    /// `on_key` is called on a thread the OS chooses. Make it on the main thread (a Mac needs that).
    pub(crate) fn new(
        config: &MediaControlsConfig,
        hwnd: Option<isize>,
        on_key: impl Fn(MediaKey) + Send + 'static,
    ) -> Result<Self, Error> {
        let mut controls = MediaControls::new(PlatformConfig {
            dbus_name: &dbus_name(&config.app_id),
            display_name: &config.display_name,
            hwnd: hwnd.map(|hwnd| hwnd as *mut std::ffi::c_void),
        })
        .map_err(Error::failed)?;
        controls
            .attach(move |event| {
                if let Some(pressed) = key(event) {
                    on_key(pressed);
                }
            })
            .map_err(Error::failed)?;
        Ok(Self {
            controls: std::cell::RefCell::new(controls),
        })
    }

    pub(crate) fn set_now_playing(&self, now: &NowPlaying) -> Result<(), Error> {
        self.controls
            .borrow_mut()
            .set_metadata(MediaMetadata {
                title: Some(&now.title),
                artist: Some(&now.artist),
                album: now.album.as_deref(),
                cover_url: now.cover_url.as_deref(),
                duration: now.duration,
            })
            .map_err(Error::failed)
    }

    pub(crate) fn set_playback(&self, playback: Playback) -> Result<(), Error> {
        let progress = |position: Option<Duration>| position.map(MediaPosition);
        self.controls
            .borrow_mut()
            .set_playback(match playback {
                Playback::Playing { position } => MediaPlayback::Playing {
                    progress: progress(position),
                },
                Playback::Paused { position } => MediaPlayback::Paused {
                    progress: progress(position),
                },
                Playback::Stopped => MediaPlayback::Stopped,
            })
            .map_err(Error::failed)
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        // Nothing to tell if the OS has let go already.
        self.controls.borrow_mut().detach().ok();
    }
}
