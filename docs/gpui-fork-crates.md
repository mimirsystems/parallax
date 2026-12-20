# GPUI fork crates

Parallax publishes its patched GPUI to crates.io as `parallax-gpui*` crates, and every Parallax crate depends on them,
so every patch in [`patches/`](../patches/) reaches apps ([patch rules](rules/patches.md), patch
rule 11). They are built from [`upstream/`](../upstream/) + patches at each sync ([upstream.md](upstream.md)).

## What they are

One fork crate per vendored crate of [zed-industries/gpui](https://github.com/zed-industries/gpui) (20 at
`b3503fc`, `parallax-gpui-d3d11` and `parallax-gpui-metal` among them), named by the `forks` table in [`fork-crates.sh`](../scripts/fork-crates.sh):
`gpui` → `parallax-gpui`, `gpui_platform_ios` → `parallax-gpui-ios`, `gpui_renderer_wgpu` → `parallax-gpui-wgpu`, ….
The names predate GPUI's renames of its platform, renderer and scheduler crates and are kept, so a sync never renames
a published crate; a crate a sync adds needs a row. That is the one product-name exception to patch rule 9: the name
says these are Parallax's build of GPUI.
Each keeps upstream's code, `[lib] name` (code still says `gpui`, `gpui_platform`, …), Apache-2.0 licence, licence
file and metadata. Changed: name, version, deps on each other, description, repository, and a README naming
`zed-industries/gpui@<rev>`, the crate's directory there and the applied patches, crediting Zed Industries.
[`NOTICE`](../NOTICE) credits them too. The other
sources our patches port code into the crates are one table, `ported` in the script (one row per source: its crates,
the licence term it adds, the licence file each ships, the README credit), read by one loop:

| Source | Crates | Licence | Ships |
|---|---|---|---|
| Flutter | `parallax-gpui`, `-apple`, `-ios`, `-web`, `-windows`, `-macos` | `AND BSD-3-Clause` | `LICENSE-FLUTTER` |
| React Native | `parallax-gpui-ios` (the keyboard spring of patch 0032) | `AND MIT` | `LICENSE-REACT-NATIVE` ([source](../third_party/react-native/LICENSE)) |
| winit | `parallax-gpui-windows`, `-linux` | stays Apache-2.0 | none |
| page-lifecycle | `parallax-gpui-web` | stays Apache-2.0 | none |

Each crate credits its sources in its README. Beside them the script builds the AccessKit fork crates
(`parallax-accesskit-macos`, `-windows`) from `build/accesskit-patched/`, published with them: [accesskit-fork-crates.md](accesskit-fork-crates.md).

## Versioning

`<GPUI release>-parallax.<revision>`, or `<next patch>-parallax.0.gpui.<YYYYMMDD>.<revision>.g<rev>` for a snapshot
of GPUI main, pinned exactly; how they sort (and why today's sort below the 0.7.0 fork's `0.3.16-parallax.8`), and
how the revision and its content hash move: [gpui-fork-versions.md](gpui-fork-versions.md).

## Generate

[`apply-patches.sh`](../scripts/apply-patches.sh) runs `fork-crates.sh` last, so a fresh clone stays one command. It
is a separate script because a patch session edits `build/gpui-patched/` and regenerates only the fork crates
([patches.md](patches.md#making-one-from-a-change-in-buildgpui-patched)). Output: `build/parallax-gpui/<crate>/` and a
workspace manifest of all of them. Deps between fork crates carry the exact version and a sibling `path` (cargo drops
the path on publish); every exact pin is rewritten, so a patch's manifest hunk may name the upstream version it was
written on. It fails loudly on a stale pin, a dep still pinned to the vendored version, a crate with no `forks` row,
a missing licence file, or a fork crate some manifest names that is not built (optional deps included).

## Publishing

[`publish-fork.sh`](../scripts/publish-fork.sh); compiled output goes to `target/parallax-gpui/`.

```sh
scripts/apply-patches.sh && scripts/publish-fork.sh --dry-run   # package and verify all, publish nothing
scripts/apply-patches.sh && scripts/publish-fork.sh             # real publish; needs `cargo login`
scripts/publish-fork.sh --published                             # 0 all on crates.io, 1 not yet, 2 error
```

- `--dry-run` is `cargo package --workspace`: each crate is verified against its just-packaged siblings.
- The real publish goes in topological order computed from `cargo metadata` (`tsort`), skips any version already
  on the [sparse index](https://index.crates.io), and on HTTP 429 sleeps until crates.io's "try again after" time,
  then retries. crates.io lets few **new** crate names through at once, then about one per 10 minutes: the first
  publish of all 23 names (19 GPUI, 4 AccessKit) took hours. Later versions of existing names go fast.

## CI

[ci.yml](../.github/workflows/ci.yml) ([ci.md](ci.md)) checks both halves:

- **Fork crates package:** `publish-fork.sh --dry-run` on Linux. Every job also builds the Parallax workspace on the
  same crates through the `[patch.crates-io]` rows.
- **Parallax crates package:** `cargo package` builds each tarball without the workspace `[patch]`, so it resolves
  `parallax-gpui*` from crates.io. It runs when `--published` exits 0; exit 1 (not yet) warns on pull requests and
  fails on `main` and `v*` tags; exit 2 (error) always fails. The list is `PUBLISHED_LIBS` in `ci.yml`.

So publish the fork crates first, then land the pin bump or Parallax release that needs them.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
