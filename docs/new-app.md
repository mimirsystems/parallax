# Your first app

A new Parallax app crate from nothing, with crates.io's `parallax` (no clone of this repo). Set up Rust and
cargo-parallax first: [getting-started.md](getting-started.md), steps 1 and 2. Then:

```sh
cargo parallax new myapp && cd myapp && cargo parallax run
```

`new <name>` makes an app and `new --plugin <name>` makes a plugin. The app command writes the five files below from [templates/app/](../crates/cli/templates/app/) ([new.rs](../crates/cli/src/new.rs));
the name takes lower-case letters, digits, `-` and `_`, and the app id is `com.example.<name>`: change it before you
publish. A plugin is `new --plugin <name>` ([plugins.md](plugins.md)). The files, for reading or writing by hand
(checked with 0.9.0 on Linux, 2026-12-12: host build and `cargo check --target wasm32-unknown-unknown`):

## rust-toolchain.toml

The line's Rust ([compatibility.md](compatibility.md)) and the mobile and web targets, as this repo's
[rust-toolchain.toml](../rust-toolchain.toml):

```toml
[toolchain]
channel = "1.100.0"
targets = ["aarch64-linux-android", "x86_64-linux-android", "aarch64-apple-ios", "aarch64-apple-ios-sim", "wasm32-unknown-unknown"]
```

## Cargo.toml

`parallax` is the only Parallax dependency ([facade.md](facade.md)): never add `gpui`, `parallax-gpui*`,
`parallax-widgets` or `parallax-motion` yourself.

```toml
[package]
name = "myapp"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib", "rlib"]   # the Android .so and the web .wasm; rlib for main.rs

[dependencies]
parallax = "0.10"
log = "0.4"

[target.'cfg(target_family = "wasm")'.dependencies]
wasm-bindgen = "0.2"

[target.'cfg(not(any(target_os = "android", target_family = "wasm")))'.dependencies]
env_logger = "0.11"
```

## parallax.toml

```toml
[app]
name = "My App"            # launcher, home-screen and window name
id = "com.example.myapp"   # Android application id and Apple bundle id
```

Optional keys per target: [cli.md](cli-toml.md).

## The code

`src/main.rs` (desktop and iOS) and `src/lib.rs` (the app, Android's and the web's entry points):
[new-app-code.md](new-app-code.md). The web needs a font file in `fonts/` (any `.ttf` you may ship, e.g. Noto Sans
from Google Fonts, OFL).

## Build and run

```sh
cargo parallax run                 # this machine's desktop
cargo parallax build android       # or run android, ios, web: each target's page in getting-started.md
```

Next: a widget ([widgets.md](widgets.md), one page per widget), motion ([motion.md](motion.md),
[motion-chains.md](motion-chains.md)), touch ([touch-and-mouse.md](touch-and-mouse.md)). A complete app with
text fields, gestures and a screen-reader screen: [examples/hello](../examples/hello/src/lib.rs).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
