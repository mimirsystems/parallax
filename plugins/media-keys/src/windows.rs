//! Windows' media overlay and media keys: what plays, and the person's buttons.
//!
//! Ported from Sinono3/souvlaki src/platform/windows/mod.rs @ ba2b21e3188d6471cf6d70a37e5316d660c3e382. Copyright (c)
//! 2021 Aldo Acevedo. MIT, see third_party/souvlaki/LICENSE. (Moved here from parallax-inlay-video, which uses this
//! crate.) Dropped: fast forward, rewind, the timeline and its seeking, cover art.

use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsDisplayUpdater,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Ref};

use crate::{Error, MediaControlsConfig, MediaKey, MediaKind, NowPlaying, Playback};

/// The window's one set of controls. Windows has one per window and tells every listener of them.
pub(crate) struct Backend {
    controls: SystemMediaTransportControls,
    display_updater: SystemMediaTransportControlsDisplayUpdater,
    button_handler_token: i64,
    kind: MediaKind,
}

/// The overlay's button → ours, so that a new button is a row.
const BUTTONS: [(SystemMediaTransportControlsButton, MediaKey); 5] = [
    (SystemMediaTransportControlsButton::Play, MediaKey::Play),
    (SystemMediaTransportControlsButton::Pause, MediaKey::Pause),
    (SystemMediaTransportControlsButton::Stop, MediaKey::Stop),
    (SystemMediaTransportControlsButton::Next, MediaKey::Next),
    (
        SystemMediaTransportControlsButton::Previous,
        MediaKey::Previous,
    ),
];

fn failed(error: windows::core::Error) -> Error {
    Error::failed(error)
}

impl Backend {
    /// `on_key` is called on a thread Windows chooses.
    pub(crate) fn new(
        hwnd: isize,
        config: &MediaControlsConfig,
        on_key: impl Fn(MediaKey) + Send + Sync + 'static,
    ) -> Result<Self, Error> {
        Self::try_new(hwnd, config, on_key).map_err(failed)
    }

    fn try_new(
        hwnd: isize,
        config: &MediaControlsConfig,
        on_key: impl Fn(MediaKey) + Send + Sync + 'static,
    ) -> windows::core::Result<Self> {
        let interop: ISystemMediaTransportControlsInterop = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()?;
        // SAFETY: plain call with the app's own live window.
        let controls: SystemMediaTransportControls =
            unsafe { interop.GetForWindow(HWND(hwnd as *mut _)) }?;
        let display_updater = controls.DisplayUpdater()?;
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsStopEnabled(true)?;
        controls.SetIsNextEnabled(config.can_go_next)?;
        controls.SetIsPreviousEnabled(config.can_go_previous)?;
        display_updater.SetType(match config.kind {
            MediaKind::Audio => MediaPlaybackType::Music,
            MediaKind::Video => MediaPlaybackType::Video,
        })?;
        let button_handler = TypedEventHandler::new(
            move |_, args: Ref<'_, SystemMediaTransportControlsButtonPressedEventArgs>| {
                let button = args.ok()?.Button()?;
                // A button that is not on is never pressed.
                if let Some((_, key)) = BUTTONS.iter().find(|(theirs, _)| *theirs == button) {
                    on_key(*key);
                }
                Ok(())
            },
        );
        let button_handler_token = controls.ButtonPressed(&button_handler)?;
        Ok(Self {
            controls,
            display_updater,
            button_handler_token,
            kind: config.kind,
        })
    }

    pub(crate) fn set_now_playing(&self, now: &NowPlaying) -> Result<(), Error> {
        self.try_set_now_playing(now).map_err(failed)
    }

    fn try_set_now_playing(&self, now: &NowPlaying) -> windows::core::Result<()> {
        let (title, artist) = (
            HSTRING::from(now.title.as_str()),
            HSTRING::from(now.artist.as_str()),
        );
        match self.kind {
            MediaKind::Video => {
                let properties = self.display_updater.VideoProperties()?;
                properties.SetTitle(&title)?;
                properties.SetSubtitle(&artist)?;
            }
            MediaKind::Audio => {
                let properties = self.display_updater.MusicProperties()?;
                properties.SetTitle(&title)?;
                properties.SetArtist(&artist)?;
                if let Some(album) = &now.album {
                    properties.SetAlbumTitle(&HSTRING::from(album.as_str()))?;
                }
            }
        }
        self.display_updater.Update()
    }

    pub(crate) fn set_playback(&self, playback: Playback) -> Result<(), Error> {
        self.controls
            .SetPlaybackStatus(match playback {
                Playback::Playing { .. } => MediaPlaybackStatus::Playing,
                Playback::Paused { .. } => MediaPlaybackStatus::Paused,
                Playback::Stopped => MediaPlaybackStatus::Stopped,
            })
            .map_err(failed)
    }
}

/// The overlay goes with the controls.
impl Drop for Backend {
    fn drop(&mut self) {
        // The window may be gone already, and the controls with it.
        self.controls
            .RemoveButtonPressed(self.button_handler_token)
            .and_then(|()| self.controls.SetIsEnabled(false))
            .ok();
    }
}
