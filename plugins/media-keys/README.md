# parallax-media-keys

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Play, pause, next and what is playing: the keyboard's media keys, the lock screen, the media overlay, a headset's buttons.
The Windows side is ported from [souvlaki](https://github.com/Sinono3/souvlaki); the Mac, iPhone and Linux sides depend on
it (MPRemoteCommandCenter and MPNowPlayingInfoCenter, and MPRIS over D-Bus with zbus, no libdbus).

```rust
use parallax_media_keys::{MediaControlsConfig, MediaKey, NowPlaying, Playback, start_media_controls};

let config = MediaControlsConfig::new("com.example.player", "Example Player");
let started = start_media_controls(config, window, |key, cx| match key {
    MediaKey::PlayPause => toggle(cx),
    MediaKey::Next => next_track(cx),
    _ => {}
}, cx);
// Keep the MediaControls it answers with, then, as the track changes:
controls.set_now_playing(&NowPlaying::new("Title", "Artist"))?;
controls.set_playback(Playback::Playing { position: Some(elapsed) })?;
```

Android and browsers answer `Error::NotAvailable` for now (their media sessions are not here yet).

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none; an iPhone app that plays in the background declares the `audio` background mode (that is playing, not this crate) |
| Libraries | souvlaki; on Windows the `windows` crate and `raw-window-handle` |
| Windows | the overlay belongs to a window; it shows once the app names what plays |
| Mac, iPhone | shown once audio plays through the app |
| Linux | an MPRIS service named after `app_id`; needs a session bus |

## Compatibility

| parallax-media-keys | parallax | Rust |
|---|---|---|
| 0.9.x | 0.9.x | 1.100.0 |
