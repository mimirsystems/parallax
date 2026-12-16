# Our GPUI fork's `parallax` branch

`xuckless/gpui`, a fork of [zed-industries/gpui](https://github.com/zed-industries/gpui), carries
Parallax's patches in GPUI's own layout while upstreaming is paused ([patch rules](rules/patches.md),
patch rule 14); the owner created it on 2026-12-09. Its `parallax` branch is the GPUI commit in [`upstream/UPSTREAM`](../upstream/UPSTREAM)
plus one commit per patch in [`patches/`](../patches/), translated with [`patch-paths.sh`](../scripts/patch-paths.sh)
`to-gpui --fork` ([patch-translation.md](patch-translation.md)); a patch with a manifest hunk gets its hand-written
GPUI manifest change from `patches/gpui/<name>.manifest.patch` appended. Upstream PRs would be cut from it; drafts of
them live in `drafts/upstream/` (git-ignored, owner-only). Filing is paused pending an owner discussion: GPUI's
CONTRIBUTING wants PRs written and opened by a person (CLA signed, a Discussion first for features), never by an
autonomous agent. This file keeps its old name (it described `xuckless/zed`
until 2026-12-09) so links stay valid.

## Rebuilding the branch: sync-fork.sh

Run [`scripts/sync-fork.sh`](../scripts/sync-fork.sh) after every upstream sync ([upstream.md](upstream.md#syncing-to-a-newer-commit))
and after adding or changing a patch:

```sh
scripts/sync-fork.sh              # scratch checkout in build/gpui-fork/ (git-ignored, reused)
scripts/sync-fork.sh /path/to/dir # or anywhere else
scripts/sync-fork.sh --no-push    # build the branch, push nothing: checks every patch against GPUI's tree
```

It fetches only the base commit (shallow, blobless) into the scratch checkout, sparse-checks-out `crates/` and
the other files the patches touch (the root `Cargo.toml`), recreates `parallax` at the base, then per patch runs `git apply --check`, applies it
and commits it: subject = the patch's first header line, body = the rest of its header. Last, it force-pushes
**only** `refs/heads/parallax` to `https://github.com/xuckless/gpui.git`. Commit dates are pinned to the base
commit's, so rerunning on the same inputs rebuilds the same SHAs and the push is a no-op. At `322df1c` every patch
applied (`--no-push`, 2026-12-09).

It stops (exit 1) on a patch that does not translate or apply, a patch changing a `Cargo.toml` with no
`patches/gpui/<name>.manifest.patch`, or a failed fetch or push. Fix the patch in
`patches/` (see [upstream.md](upstream.md#when-a-patch-stops-applying)) and rerun; never commit to the fork by hand,
since the next run throws hand-made commits away. Pushing needs `gh auth login` as the fork's owner.

## The fork crates vs this branch

Two things carry the same patches. This branch is GPUI's repository layout and crate names (`gpui_platform_ios`,
`workspace = true` manifests): it exists so upstream PRs can be cut from it, and apps can't `[patch]` onto it. Apps
get the patches from the published [`parallax-gpui*` fork crates](gpui-fork-crates.md) instead, built from
`upstream/` + `patches/` in the packaged layout and renamed (rule 11). Both are rebuilt at every sync and whenever a
patch changes.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
