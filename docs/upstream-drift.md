# Weekly upstream drift report

[upstream-drift.yml](../.github/workflows/upstream-drift.yml) applies every patch to
[zed-industries/gpui](https://github.com/zed-industries/gpui) `main` once a week (Monday 06:17 UTC) and on any push
that changes its scripts, so drift shows while it is small instead of at the two-weekly sync ([upstream.md](upstream.md)).
It came out of a rehearsed sync (2026-11-27), where five days of upstream cost nine regenerated patches.

**Report only.** It pushes, publishes and commits nothing; the workspace it changes is the runner's checkout. Its
concurrency group is its own, so it never cancels a `ci.yml` run or is cancelled by one.

## What it runs

1. [`sync-upstream.sh "$GPUI_REF"`](../scripts/sync-upstream.sh) ([upstream.md](upstream.md)): vendors GPUI main (or
   the `gpui_ref` input) into `upstream/`, after reading the old `GPUI commit:` from `upstream/UPSTREAM`. This step
   fails only when vendoring fails; its own patch check is recorded, not enforced.
2. [`rebase-patches.sh report`](../scripts/rebase-patches.sh): every patch in order, classified clean / offset /
   fuzz (regenerated) / conflict. In `report` mode a conflict is skipped and the run goes on, so one run lists every
   conflict; later patches that need a skipped one may conflict too. **Fails** when any patch conflicts.
3. [`sync-fork.sh --no-push`](zed-fork.md): builds the GPUI fork branch on GPUI main from the rebased patches, manifest
   changes included. Fails at the first patch that does not apply.
4. [`patch-drift.sh OLD NEW --diff`](../scripts/patch-drift.sh): per patch, the files GPUI changed under it since our
   `upstream/UPSTREAM` commit, and GPUI's diff of each.

The job summary shows each step's output; the `drift-report` artifact holds the full logs, GPUI's diffs and the
rebased `patches/`.

## Reading it

- **Red job, conflicts listed**: the intended signal. Nothing is broken on `main`; the next sync has that work to do.
  Fix it at the sync (or earlier on a branch) with `rebase-patches.sh` and `regen`, as in [upstream.md](upstream.md).
- **Green but drift listed**: patches still apply; read GPUI's diff of the files under each before the sync (an upstream
  message id taking the one a patch used, as happened to 0042, is of this kind: patch rule 4).
- **Vendoring failed**: the fetch failed, GPUI's `Cargo.toml` has no `[workspace.package]` version, or `cargo package`
  refused GPUI's workspace; the `sync-upstream` log says which.

Run it by hand, or against another GPUI commit:

```sh
gh workflow run upstream-drift.yml --ref <branch>                  # GPUI main
gh workflow run upstream-drift.yml --ref <branch> -f gpui_ref=<sha>
```

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
