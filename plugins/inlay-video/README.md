# parallax-inlay-video

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Video in a Parallax app: AVPlayer, Media3, Media Foundation, GStreamer. On
[`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-video = "0.10"
```

```rust
use parallax_inlay::{Inlay, NativeObject};
use parallax_inlay_video::{VideoPlayer, VideoViewWithControls};

// Once, kept in your view: the player plays on while its picture is off the screen.
let player = NativeObject::new(VideoPlayer::new("https://example.com/clip.mp4").playing(true), window, cx)?;

// Where it shows. `VideoView` is the same picture under controls of your own.
Inlay::new("clip", VideoViewWithControls::new(player.clone())).placeholder("Loading").w_full().h(px(240.))
```

Sound that goes on in the background (`plays_in_background`), and picture in picture, need `UIBackgroundModes` with
`audio` in an iOS app's Info.plist: `[package.metadata.parallax.ios.info_plist]` in its `Cargo.toml`. The app declares
it, not this crate, because App Review asks the app why it plays there.

On Android `plays_in_background` needs three permissions of the app's own, for the same reason, under
`[package.metadata.parallax.android]` `permissions`: `android.permission.WAKE_LOCK`,
`android.permission.FOREGROUND_SERVICE` and `android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK`.

A file the app ships ([cli-assets.md](https://github.com/xuckless/parallax/blob/main/docs/cli-assets.md)) is a path on
every target but two: `asset:///video/clip.mp4` in an APK, and on the web a URL beside the page. A `VideoPlayer` takes
one source, so the app picks a codec the target decodes.

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-video | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
