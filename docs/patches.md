# Patches

Parallax changes upstream GPUI only through numbered patches in [`patches/`](../patches/). The rules (when a patch
is allowed, size, `cfg` gating, header, filing upstream) are in [patch rules](rules/patches.md).
This page is the how-to.

## Writing a patch

- **Format:** a git-format diff (`git diff` or `git format-patch`), paths relative to `upstream/`:
  `a/gpui_platform_ios/src/ios.rs`. That is what [`apply-patches.sh`](../scripts/apply-patches.sh) feeds to
  `git apply --directory=build/gpui-patched`.
- **Name:** `NNNN-short-concern.patch`, four digits from `0001`, applied in sorted order. Never renumber a filed patch.
  `0000-*` patches hold a dependency on the line Parallax ships, so they apply first (none now: 0.10.0 dropped
  `0000-wgpu-30` and is on GPUI's wgpu 31).
- **Header:** the free text above the first `diff --git` line (`git apply` ignores it). Contents per AGENTS.md patch rule 5.

## Making one from a change in `build/gpui-patched/`

`build/` is regenerated on every run, so edit it only to produce a diff, then move the diff into `patches/`:

```sh
scripts/apply-patches.sh                    # fresh build/gpui-patched/ with all current patches
cd build/gpui-patched && git init -q && git add -A && git commit -qm base
# ...edit files, then from the repo root: scripts/fork-crates.sh && cargo check (the workspace builds build/parallax-gpui/)...
git diff > ../../patches/0004-my-concern.patch   # paths come out as a/<package>/..., as required
cd ../.. && rm -rf build/gpui-patched/.git
scripts/apply-patches.sh                    # must apply cleanly on top of the earlier patches
```

Add the header to the top of the file before committing it.

Agents in a worktree: the worktree guard refuses shell commands that contain `diff --git` or `source`, so put
steps like these (and `. scripts/fork-version.sh; fork_set_revision N`) in a script file and run that.

## Our GPUI fork's branch

[`scripts/sync-fork.sh`](../scripts/sync-fork.sh) rebuilds the `parallax` branch of our fork of zed-industries/gpui:
the UPSTREAM commit plus every patch, translated as in [patch-translation.md](patch-translation.md) (GPUI's `crates/`
layout, [`patch-paths.sh`](../scripts/patch-paths.sh)), one commit each; a patch with a `Cargo.toml` hunk also needs
its GPUI manifest change in `patches/gpui/<name>.manifest.patch`. Run it whenever a patch is added or changed.
Apps don't use that branch; they get every patch through the published `parallax-gpui*` crates. Both are in [zed-fork.md](zed-fork.md).

## Published crates

Every patch reaches crates.io through our fork crates ([patch rules](rules/patches.md), patch rule 11):
[`apply-patches.sh`](../scripts/apply-patches.sh) ends by running [`fork-crates.sh`](../scripts/fork-crates.sh), which
renames the patched crates to `parallax-gpui*` in `build/parallax-gpui/` (its `forks` table), and every Parallax crate depends
on those. Changing a patch between syncs means bumping [`patches/FORK_REVISION`](../patches/FORK_REVISION) and
publishing a new fork version: [gpui-fork-crates.md](gpui-fork-crates.md).

One row per patch: [patch-list.md](patch-list.md) (0001–0046), [patch-list-native-a11y.md](patch-list-native-a11y.md) (0047–0095)
and [patch-list-motion.md](patch-list-motion.md) (0096–0179), [patch-list-native-views.md](patch-list-native-views.md) (0180 on).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
