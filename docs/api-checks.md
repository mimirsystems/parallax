# API checks: snapshots and semver

Tier A, Parallax's own API, stays source-compatible within a 0.N line; a break opens the next line (the API
stability policy, `docs/api-stability.md`). Two tools check it, both reading rustdoc
JSON from one pinned nightly, and CI's `api` job runs them in the essentials tier ([ci-tiers.md](ci-tiers.md)).

The pins and the crate list live in [api/tools.env](../api/tools.env): `API_CRATES` (every Tier A crate the facade
re-exports: the facade, widgets, icons, motion, platform, ext and android; the system and looks plugins), `API_NIGHTLY`, `CARGO_PUBLIC_API`,
`CARGO_SEMVER_CHECKS`. Add a crate there to check it; bump the nightly together
with the tools (cargo-public-api's README lists which nightlies each version reads) and rewrite the snapshots.
Why a nightly: cargo-public-api asks for one, and a pin keeps the JSON format fixed (stable with `RUSTC_BOOTSTRAP=1`
also writes rustdoc JSON, but its format moves with every toolchain bump).

## Snapshots: api/\<crate\>.txt

[api-snapshot.sh](../scripts/api-snapshot.sh) writes `cargo public-api -ss` for each crate (blanket and auto-trait
impls left out) to `api/<crate>.txt`, checked in. A change that moves a Tier A API rewrites its snapshot in the same
commit, so every review shows the API diff. `--check` (CI) fails with the diff when a snapshot is stale.

- On the host (Linux), except a row written `crate@target`: `parallax-android@aarch64-linux-android` is documented
  for Android, since all its API is `cfg(target_os = "android")` (the nightly needs that target: `rustup target add
  --toolchain "$API_NIGHTLY" aarch64-linux-android`). Other `cfg`-gated items of other targets are not snapshotted.
- The facade's `pub use` of a crate shows as one line (cargo-public-api does not expand other crates), so each crate
  behind the facade has its own row. GPUI (Tier B) is not snapshotted.

## Semver: cargo-semver-checks

[semver-check.sh](../scripts/semver-check.sh) checks each crate against its newest published version at or below the
workspace version (the sparse crates.io index; yanked versions skipped, a crate never published skipped with a line).
The current crate's JSON is built in the workspace, so its `[patch]` to `build/` applies; the baseline's in a scratch
crate under `target/api/baseline/` that depends on exactly the published version. A break while the workspace still
has the published line's version fails: bump `[workspace.package] version` to the next 0.N line in the same change
(then breaks pass), or keep the old API with a `#[deprecated]` shim.

`--fork` checks `parallax-gpui` in `build/` against the newest published fork and prints the sync's verdict:
`patch` (exit 0, nothing broke: the sync ships as the current line's next 0.N.x) or `line` (exit 1, the broken items
listed: it waits for the next line and seeds its migration guide). [sync-upstream.sh](../scripts/sync-upstream.sh)
runs it last and never fails on it ([upstream.md](upstream.md)).

Exit 2 from either script: it could not check (a tool or the nightly missing, a build failed).

## Run locally

```sh
. api/tools.env
rustup toolchain install "$API_NIGHTLY" --profile minimal --target aarch64-linux-android
cargo install --locked cargo-public-api --version "$CARGO_PUBLIC_API"
cargo install --locked cargo-semver-checks --version "$CARGO_SEMVER_CHECKS"
scripts/apply-patches.sh
scripts/api-snapshot.sh          # rewrite api/*.txt; --check to compare
scripts/semver-check.sh          # Tier A crates; --fork for the sync verdict
```

Both work in `target/api/` (one rustdoc build each, seconds when warm). CI installs cargo-semver-checks from its
release binary and builds cargo-public-api (cached).

## Facade-only dependencies

Apps and plugins depend on `parallax` only. [check-facade-deps.sh](../scripts/check-facade-deps.sh) reads `cargo
metadata` and fails when a workspace member (outside this repository's `crates/`) depends on `parallax-gpui*` or a
crate behind the facade (`--manifest-path` for a plugin outside the workspace: every member, its example app too;
[facade.md](facade.md#the-check)). CI runs it, after its `--test` rows, in the `api` job (essentials) and in each
`plugin` row.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
