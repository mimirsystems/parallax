# Migration guide template

Every breaking line ships `docs/migrations/0.N.md`, copied from the block below ([api-stability.md](api-stability.md)).
Its source is the CHANGELOG's "Migration" subsections of that line; `cargo-semver-checks` (our crates) and the
fork's verdict at the sync (GPUI) list every break, so none is missed. One section per break, grouped by tier.

````markdown
# Migrating to 0.N

From 0.(N-1).x. Toolchain, fork and minimum OS for 0.N: [compatibility.md](../compatibility.md).

## Before you start

1. Update `parallax = "0.N"` (and `cargo install cargo-parallax --version "^0.N"`).
2. Update `rust-toolchain.toml` if the Rust column changed.
3. Build once; the compiler's errors and deprecation warnings map to the sections below.

## Parallax API (Tier A)

### `old::path::Item` → `new::path::Item`

Why: one sentence.

```rust
// Before (0.(N-1))
// After (0.N)
```

Deprecated in 0.(N-1) with a shim? Say so; removed here or in 0.(N+1)?

## GPUI (Tier B, `parallax::gpui`)

### `Item`: what changed upstream

GPUI commit range (zed-industries/gpui) and why, as above with before/after code.

## Tooling

`cargo parallax` flags, `parallax.toml` and `[package.metadata.parallax]` keys.

## Plugins

What plugin authors change beyond the above (extension points, native metadata), and the README compatibility row.
````

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
