# parallax-inlay-camera

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The camera in a Parallax app: preview, photos and code scanning. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-camera = "0.10"
```

```rust
use parallax_inlay::{Inlay, NativeObject};
use parallax_inlay_camera::{BarcodeFormat, CameraFacing, CameraPreview, CameraSession, CameraSessionCommand};

// Once, kept in your view. The OS asks the person for the camera here.
let camera = NativeObject::new(
    CameraSession::new(CameraFacing::Back).scanned_barcode_formats([BarcodeFormat::Qr]),
    window,
    cx,
)?;
camera.send_command(CameraSessionCommand::CapturePhoto, cx); // answers with the photo_captured event

// Where it shows:
Inlay::new("preview", CameraPreview::new(camera.clone())).placeholder("No camera yet").w_full().h(px(320.))
```

The OS asks the person for the camera when it is first used; refused, `camera_failed` says so. On Apple the app declares
`NSCameraUsageDescription`, the sentence the OS shows, under `[package.metadata.parallax.apple.info_plist]` in its
`Cargo.toml` (iOS ends an app that uses the camera without one), and a Mac app signed for the hardened runtime adds the
`com.apple.security.device.camera` entitlement (`[macos] entitlements` in `parallax.toml`).

On Android this crate declares `CAMERA`; the app still asks the person.

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-camera | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
