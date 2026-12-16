# Upstream GPUI

How Parallax gets GPUI, changes it, and moves to newer commits. The rules behind this are in
[AGENTS.md](../AGENTS.md) ("Decisions" and "Upstream and patch rules").

## upstream/: the pristine copy

[`upstream/`](../upstream/) holds the crates of the official GPUI repository,
[zed-industries/gpui](https://github.com/zed-industries/gpui), at one pinned commit, packaged exactly as `cargo
package` would publish them: one directory per package (`upstream/gpui_platform_ios/`), no file changed.
[`upstream/UPSTREAM`](../upstream/UPSTREAM) records `GPUI version:`, `GPUI commit:`, `GPUI toolchain:`, `Vendored on:`
and the crate list (package, version, directory in zed-industries/gpui).

It is never hand-edited. Every crate keeps the `.cargo-checksum.json` the sync wrote, and `apply-patches.sh` refuses
to run when a file differs from it or a file was added; every change we make is a patch. Only GPUI's own crates are
vendored; third-party deps come from crates.io.

## build/: what the workspace builds

[`scripts/apply-patches.sh`](../scripts/apply-patches.sh) checks `upstream/` is pristine, copies it to
`build/gpui-patched/` and applies `patches/*.patch` in sorted order, stopping at the first patch that fails. Patch
paths are relative to `upstream/` (`a/gpui/src/app.rs`). It then runs [`fork-crates.sh`](../scripts/fork-crates.sh),
which turns that into our `parallax-gpui*` fork crates in `build/parallax-gpui/` ([gpui-fork-crates.md](gpui-fork-crates.md)).
`build/` is generated and git-ignored: never edit it, rerun the script.

Parallax crates depend on the fork crates (`gpui = { package = "parallax-gpui", version = "=…" }` in
[`Cargo.toml`](../Cargo.toml)), and its `[patch.crates-io]` block points every one at `build/parallax-gpui/<crate>`,
one row per fork crate. On a fresh clone:

```sh
scripts/apply-patches.sh && cargo check --workspace
```

## Syncing to a newer commit

Cadence: see the "Sync cadence" decision in [AGENTS.md](../AGENTS.md): the latest GPUI `main` commit or release.

```sh
scripts/sync-upstream.sh                  # zed-industries/gpui main
scripts/sync-upstream.sh dbda355          # a commit, branch or tag (v0.3.1: a release)
scripts/sync-upstream.sh dbda355 0.3.1-gpui.20261214.gdbda355   # with an explicit version
```

[`scripts/sync-upstream.sh`](../scripts/sync-upstream.sh):

1. Shallow-fetches the commit into `build/gpui-vendor/` (reused). The version is GPUI's own when its `vX.Y.Z` tag is
   that commit, else a snapshot after it, `X.Y.(Z+1)-gpui.<YYYYMMDD>.g<short rev>` ([gpui-fork-versions.md](gpui-fork-versions.md)).
2. Sets every workspace member to that version (unique, so the members link to each other, never to published GPUI),
   drops their dev-dependencies (they form cycles `cargo package` refuses; published crates have none), runs
   `cargo package --workspace`, unpacks each crate into `upstream/<package>/` with a `.cargo-checksum.json`, rewrites
   `UPSTREAM` and prints crates added or removed (map a new one in `fork-crates.sh` and `patch-paths.sh`).
3. On a new version resets [`patches/FORK_REVISION`](../patches/FORK_REVISION) to 1 and repins the `parallax-gpui*`
   rows in `Cargo.toml`; warns if GPUI's toolchain differs from [`rust-toolchain.toml`](../rust-toolchain.toml)
   (bumping it is a manual step).
4. Checks every patch in order and lists **all** that no longer apply, then exits non-zero.
5. Otherwise runs `apply-patches.sh`, regenerates the `[patch.crates-io]` rows from `build/parallax-gpui/`, runs
   `cargo check --workspace`, and prints the sync's verdict, `patch` or `line` ([api-checks.md](api-checks.md)).

Review the result with `git diff`, then commit the sync as one concern (`upstream/`, `UPSTREAM`, `FORK_REVISION`,
`Cargo.toml`, `Cargo.lock`). Publish the new fork crates before releasing Parallax on them
([gpui-fork-crates.md](gpui-fork-crates.md#publishing)). Once it is committed, run
[`scripts/sync-fork.sh`](../scripts/sync-fork.sh) to rebuild our GPUI fork's `parallax` branch on the new commit
([zed-fork.md](zed-fork.md)).

## When a patch stops applying

The sync leaves `upstream/` and `Cargo.toml` on the new version and lists the failing patches. For each one:

1. **Merged upstream?** If GPUI took the change, delete the patch (AGENTS.md: patches are deleted once upstream
   merges them).
2. **Code moved?** [`scripts/rebase-patches.sh`](../scripts/rebase-patches.sh) applies them in order in
   `build/rebase/`, regenerates fuzzed ones and stops at a conflict for you to fix (header and number kept).
3. **No longer needed or wrong now?** Fix or drop it, and note why in [upstream-notes-2.md](upstream-notes-2.md).

Patches that apply can still drift: [`scripts/patch-drift.sh`](../scripts/patch-drift.sh) `OLD NEW` (two GPUI
commits) lists, per patch, the files GPUI changed under it; read those diffs. Rerun `scripts/sync-upstream.sh <rev>`
until it ends with `synced to GPUI <version>`. A weekly CI job runs these against GPUI main
([upstream-drift.md](upstream-drift.md)).
Upstream behaviour that surprised you goes in [upstream-notes-2.md](upstream-notes-2.md) with the GPUI commit.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
