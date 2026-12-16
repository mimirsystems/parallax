# Patch translation

How a patch written against the vendored layout becomes one for the GPUI repository's tree, and back
([patch rules](rules/patches.md), patch rule 10). Writing patches: [patches.md](patches.md).

## Translating

`upstream/` lays crates out by package name (`a/gpui_platform_ios/src/ios.rs`);
[zed-industries/gpui](https://github.com/zed-industries/gpui), at the commit in [`upstream/UPSTREAM`](../upstream/UPSTREAM),
keeps the same crates under `crates/` (`a/crates/gpui_platform_ios/src/ios.rs`). Our fork branch is built from the
translation ([zed-fork.md](zed-fork.md)), and so would an upstream PR be (filing is paused, patch rule 14).
[`patch-paths.sh`](../scripts/patch-paths.sh) rewrites only the path lines of each file header; hunks are untouched:

```sh
scripts/patch-paths.sh to-gpui patches/0004-my-concern.patch > /tmp/0004-gpui.patch
git -C ~/src/gpui apply --check /tmp/0004-gpui.patch      # gpui checked out at the UPSTREAM commit
scripts/patch-paths.sh to-vendored /tmp/0004-gpui.patch  # back again, e.g. for a fix made in GPUI's tree
```

It fails loudly (exit 1, nothing usable on stdout) on any path outside the crate table and on files with no faithful
counterpart in GPUI's tree:

- **`Cargo.toml`: refused, or dropped.** `cargo package` rewrites manifests (workspace inheritance resolved, paths
  dropped, dev-dependencies gone, every member at the snapshot version). A vendored manifest hunk has no mechanical
  GPUI equivalent, and a silently wrong translation is worse than none. `to-gpui --fork` leaves every
  `*/Cargo.toml` section out instead; GPUI's manifest change is hand-written once, as
  [`patches/gpui/<name>.manifest.patch`](../patches/gpui/) (only the diff of zed-industries/gpui's manifests: its root
  `[workspace.dependencies]` and the crate manifests, e.g. 0018's UIKit features in `crates/gpui_platform_ios/Cargo.toml`).
  [`sync-fork.sh`](../scripts/sync-fork.sh) translates every patch with `--fork` and appends that file; it
  stops when a patch changes a `Cargo.toml` and has none. Change it only when the patch's manifest hunk changes.
  When GPUI's manifest already has the change (0065: dev-dependencies the vendored package drops), the file holds
  only its header and the patch's fork commit is empty.
- **Packaging artifacts: refused.** `Cargo.toml.orig`, `Cargo.lock`, `.cargo-checksum.json` exist only in the vendored copy.

Every other file is byte-identical to GPUI's at the commit: the vendored tree is exactly what `cargo package` takes
from it, with no snapshot-maker edits in between. GPUI's tree also has files the package leaves out; patches touching
them translate but will not apply to `upstream/`.

## The crate table

One row per vendored crate in the `crates` table at the top of [`patch-paths.sh`](../scripts/patch-paths.sh):
`upstream/` dir (the package name) → directory in zed-industries/gpui, as `UPSTREAM`'s crate list records it. Most
are `x` → `crates/x`; some differ: `gpui-macros` → `crates/gpui_macros`, `gpui_sum_tree` → `crates/sum_tree`,
`gpui_bench_metrics` → `crates/bench_metrics`, and one is nested: `gpui_derive_refineable` →
`crates/refineable/derive_refineable` (the longest matching prefix wins in `to-vendored`).

To extend it, at a sync that vendors a new crate (`sync-upstream.sh` prints crates added): copy its directory from
the new `UPSTREAM` crate list into a row here, and give it a fork crate in `fork-crates.sh`'s `forks` table
([gpui-fork-crates.md](gpui-fork-crates.md)). Add a row to the `untranslatable` table when a sync finds a new
packaging-only file.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
