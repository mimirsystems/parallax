# CI checks, locally

The checks [ci.yml](../.github/workflows/ci.yml) runs ([ci.md](ci.md)), from a checkout:

```sh
scripts/apply-patches.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/java-test.sh
scripts/patch-test.sh
scripts/android-smoke.sh            # with one emulator or device running
cargo package -p parallax-inlay-code-generator -p cargo-parallax
scripts/publish-fork.sh --dry-run
scripts/publish-fork.sh --published && cargo package -p parallax-web -p parallax-ios -p parallax-android -p parallax-motion -p parallax-platform -p parallax-ext -p parallax-icons -p parallax-widgets -p parallax
cargo check --workspace --exclude cargo-parallax --exclude parallax-push-sender --target wasm32-unknown-unknown
scripts/check-facade-deps.sh        # examples and plugins depend on `parallax` only (facade.md)
scripts/check-service-arrows.sh     # no 0.10 service crate depends on one that asks for more
scripts/api-snapshot.sh --check     # Tier A API snapshots; tools and nightly first: api-checks.md
scripts/semver-check.sh             # no break within the line (api-checks.md)
scripts/ci-docs-check.py            # links, the docs index, lean docs
```

Which of these a change needs is CI's tier table ([ci-tiers.md](ci-tiers.md)).

Android needs the NDK's clang as C compiler and linker (CI reads `$ANDROID_NDK_LATEST_HOME`; locally use your
`~/Android/Sdk/ndk/<version>`):

```sh
bin=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
CC_aarch64_linux_android=$bin/aarch64-linux-android28-clang AR_aarch64_linux_android=$bin/llvm-ar \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android28-clang \
  cargo clippy --workspace --all-targets --target aarch64-linux-android -- -D warnings
```

iOS checks need macOS with Xcode: `cargo check --workspace --target aarch64-apple-ios`. Windows touch needs a Windows
desktop session: `scripts/record-traces.sh windows && scripts/windows-touch-checks.sh`. Linux touch needs Weston's
build dependencies: `WESTON_SCALE=2 scripts/record-traces.sh wayland`, then `wayland` and `x11` at scale 1, each
followed by `cargo test -p parallax-platform --test trace_replay` ([traces-desktop.md](traces-desktop.md)).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
