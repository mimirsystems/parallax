use std::time::Duration;

/// What the person pressed: a media key, a lock screen or overlay button, a headset button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MediaKey {
    /// Play.
    Play,
    /// Pause.
    Pause,
    /// One key for both: play when paused, pause when playing.
    PlayPause,
    /// Stop.
    Stop,
    /// The next track.
    Next,
    /// The previous track.
    Previous,
    /// Skip forward a little.
    SeekForward,
    /// Skip back a little.
    SeekBackward,
    /// Go to this point.
    SeekTo(Duration),
}

/// Whether it is video or audio that plays: Windows' overlay shows them differently.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum MediaKind {
    /// Music, a podcast.
    #[default]
    Audio,
    /// A film, a clip.
    Video,
}

/// How the controls start.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MediaControlsConfig {
    /// A name of the app with only letters, digits, `.` and `-` (`com.example.notes`): Linux's MPRIS name is made of it.
    pub app_id: String,
    /// What the OS shows as the player's name.
    pub display_name: String,
    /// Audio or video.
    pub kind: MediaKind,
    /// Whether the next button is on (Windows; the others always offer it).
    pub can_go_next: bool,
    /// Whether the previous button is on (Windows; the others always offer it).
    pub can_go_previous: bool,
}

impl MediaControlsConfig {
    /// Play, pause and stop; no next and previous; audio.
    pub fn new(app_id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            display_name: display_name.into(),
            kind: MediaKind::Audio,
            can_go_next: false,
            can_go_previous: false,
        }
    }
}

/// What the lock screen or overlay shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NowPlaying {
    /// The title.
    pub title: String,
    /// The artist, or the channel.
    pub artist: String,
    /// The album (not on Windows' video overlay).
    pub album: Option<String>,
    /// How long it is.
    pub duration: Option<Duration>,
    /// A picture's address: `https://` or `file://` (Mac, iPhone and Linux).
    pub cover_url: Option<String>,
}

impl NowPlaying {
    /// A title and an artist.
    pub fn new(title: impl Into<String>, artist: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            artist: artist.into(),
            ..Self::default()
        }
    }
}

/// Whether it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Playback {
    /// Nothing plays.
    Stopped,
    /// Paused, `position` into it when known.
    Paused {
        /// How far in.
        position: Option<Duration>,
    },
    /// Playing, `position` into it when known.
    Playing {
        /// How far in.
        position: Option<Duration>,
    },
}
