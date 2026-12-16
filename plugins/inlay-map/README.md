# parallax-inlay-map

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Maps in a Parallax app: MapKit, Google Maps, MapLibre. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-map = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_map::{MapCamera, MapCoordinate, MapMarker, MapView, MapViewInlayExt as _};

let lisbon = MapCoordinate::new(38.72, -9.14);
Inlay::new("map", MapView::new(self.camera.clone()).markers([MapMarker::new("lisbon", lisbon).title("Lisbon")]))
    .w_full()
    .h(px(240.))
    .placeholder("Loading the map")
    .on_camera_moved_by_user(cx.listener(|this, camera: &MapCamera, _, cx| {
        this.camera = camera.clone();
        cx.notify();
    }))
```

The person's place (`show_user_location`) needs the OS's location permission, which the app asks for. On Apple it
declares `NSLocationWhenInUseUsageDescription`, the sentence the OS shows, under
`[package.metadata.parallax.apple.info_plist]` in its `Cargo.toml`.

On Android the app gives Google Maps its API key, in the XML file its `[package.metadata.parallax.android]`
`application` names; without one the map breaks and the log says so. The location permission is the app's to declare
too.

```xml
<meta-data android:name="com.google.android.geo.API_KEY" android:value="…" />
```

On the web the app brings MapLibre GL JS:
[inlay-media-web.md](https://github.com/xuckless/parallax/blob/main/docs/inlay-media-web.md).

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-map | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
