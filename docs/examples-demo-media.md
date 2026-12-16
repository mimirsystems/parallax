# The demo's pictures and video

How [Paraphrase](examples-demo.md) gets its photos, avatars and clips.

The photos, HDR photos, avatars and banners are generative art encoded as a social app serves them, by
[tools/](../examples/demo/tools/) (`cargo run --release --manifest-path examples/demo/tools/Cargo.toml`; needs `ffmpeg`
with libaom and libwebp, and ImageMagick): AVIF at 360, 680 and 1440 px wide with a WebP fallback, HDR as 10-bit PQ
AVIF and as Ultra HDR JPEG (an SDR base, a gain map and its XMP, assembled by a libultrahdr port), avatars at 96 and
200 px. It writes [assets/images/](../examples/demo/assets/images/) and `src/art/catalog.rs` (sizes, alt text, BlurHash
and each file's path); rerun it after changing a scene. The files ship as the app's assets ([cli-assets.md](cli-assets.md))
and load when first drawn, off the main thread: GPUI reads a file path (desktop, iOS and macOS bundles) or fetches a
URL (the web; `parallax::run` gives GPUI the browser's fetch), and on Android `art/apk.rs` reads the APK through its
`AssetManager`. `Picture::at` picks the smallest rendition at least the drawn width × the window's scale; the BlurHash
(a port of Wolt's decoder, `src/art/blurhash.rs`) shows until the file decodes, then the photo fades in. HDR files
draw HDR where the window's surface is ([hdr-images.md](hdr-images.md)).

The video is one clip as an HLS ladder of progressive MP4s (AV1, HEVC and H.264 rungs, `tools/encode-video.sh`), in
`assets/video/`. [parallax-inlay-video](inlay-media.md) plays it with the target's own player; where there is none, the
poster stays. The feed plays it muted while half of it shows, one at a time, as X does; the media viewer takes the same
player over without a restart, with sound.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
