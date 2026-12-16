# cargo parallax inlays

Writes the Rust, Swift and Kotlin ends of a plugin's inlay kinds from its specs. The format and what comes out:
[inlay-specs.md](inlay-specs.md). Code: [inlays.rs](../crates/cli/src/inlays.rs) (finds the crate, formats, writes) over
the library [parallax-inlay-code-generator](../crates/inlay-code-generator/src/lib.rs).

```sh
cd plugins/inlay-controls
cargo parallax inlays           # writes the files that differ, and names them
cargo parallax inlays --check   # writes nothing; fails naming the stale files (CI)
```

It runs in the crate's directory, a plugin's or an app's own ([examples/inlay-wheel](../examples/inlay-wheel/)), and
needs no `parallax.toml`. Every `.toml` in `inlays/` is read:

| File | Written when |
|---|---|
| `src/generated.rs` | always |
| `apple/Generated.swift` | a kind has `apple` |
| `android/kotlin/<android_package as a path>/Generated.kt` | a kind has `android = true` |

```toml
[package.metadata.parallax.inlays]
android_package = "com.example.maps"   # the Kotlin package; needed once a kind has android = true
```

Commit the files: an app that depends on the plugin builds them as they are. Never edit them; change the spec and run
the command again. The crate brings the rest:

```rust
mod fallback;      // fn switch(props, accessibility_label, send_event_to_app, window, cx), for parallax_fallback = true
mod generated;
#[cfg(target_os = "windows")] mod windows;      // pub fn switch(event_sender, window, cx), for rust_targets = ["windows"]
pub use generated::*;
```

- The Rust goes through the `rustfmt` on `PATH`. Without one it is written unformatted, with a warning, and `--check`
  elsewhere will call it stale.
- A spec that can't generate code that compiles is refused, naming the file and the key.

## Extending it

| To add | Change |
|---|---|
| a value type | [types.rs](../crates/inlay-code-generator/src/types.rs): its variant, name and row; then [value.rs](../plugins/inlay/src/value.rs) and the `WireReader` and `WireWriter` of both runtimes |
| a spec key | [spec.rs](../crates/inlay-code-generator/src/spec.rs): the file's struct and the model; then the emitters that use it |
| a `rust_targets = […]` target | `RustTarget` in spec.rs and its row in `TARGETS`, [rust.rs](../crates/inlay-code-generator/src/rust.rs) |
| a method to a runtime base class | its name in `TAKEN_COMMANDS`, [names.rs](../crates/inlay-code-generator/src/names.rs), so no command overrides it |
| generated code | the templates (`const … = r#"…"#`) in rust.rs, [swift.rs](../crates/inlay-code-generator/src/swift.rs) and [kotlin.rs](../crates/inlay-code-generator/src/kotlin.rs); run the command in every plugin again |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
