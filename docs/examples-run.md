# Running hello

How to build and run [hello](examples.md#hello) on each target, from the repo root after
`scripts/apply-patches.sh`.

## Desktop (Linux, macOS, Windows)

```sh
cargo run -p hello
```

or, as one entry point for every target, `cd examples/hello && cargo parallax run` (the host's desktop: a signed
`Hello.app` on macOS, `cargo run` on Linux and Windows; [cli-desktop.md](cli-desktop.md)).

Linux needs the `LINUX_PACKAGES` of [ci.yml](../.github/workflows/ci.yml) (on Fedora: `libxkbcommon-x11-devel`,
`wayland-devel`, `fontconfig-devel`, `freetype-devel`). Desktop logs to stderr through [env_logger](https://docs.rs/env_logger):
warnings, plus `info` from hello; `RUST_LOG` overrides it (e.g. `RUST_LOG=debug`).

## Web

Single-threaded, stable Rust ([platform.md](platform.md)). [cargo-parallax](cli-web.md) builds it, writes the
host page from its template and serves it; it needs `wasm-bindgen-cli` at the version in `Cargo.lock` (it names the
`cargo install` line if not).

```sh
cargo install --path crates/cli
cd examples/hello && cargo parallax run web --port 8765
```

Open <http://127.0.0.1:8765/>. A browser gives GPUI no system fonts, so `start` loads
`WEB_FONTS` ([fonts/](../examples/hello/fonts/), OFL) first: Noto Sans and Noto Sans Arabic. Emoji come from the
browser (gpui_platform_web's Canvas fallback); CJK is not embedded (too large), so `SCRIPTS`' CJK shows missing glyphs. gpui_platform_web tries WebGPU, then falls back to WebGL2; the console
shows which (`Browser graphics initialized successfully with …`) and `hello: box colour …` on each click or tap.
`--release` builds optimised (and runs `wasm-opt` when it is on PATH).

## Android

[cargo-parallax](cli-android.md) reads [parallax.toml](../examples/hello/parallax.toml) and builds both default ABIs.

```sh
cargo install --path crates/cli
cd examples/hello && cargo parallax run android --device <serial>
adb -s <serial> logcat -s parallax
```

Logcat shows the renderer, the surface and `hello: window open`; [android-smoke.md](android-smoke.md) checks it.

## iOS

CI checks it: `cargo check --workspace --target aarch64-apple-ios` ([ci.md](ci.md)). Until `cargo parallax run ios`,
[record-traces.sh](traces.md#recording) runs main.rs's bin on a simulator as a bare `.app` (`ios_setup`).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
