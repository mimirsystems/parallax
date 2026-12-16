# GPUI fork crate versions

How the [`parallax-gpui*` fork crates](gpui-fork-crates.md) are versioned, so every published version sorts where it
should on crates.io and never changes content.

One rule, `fork_forms` in [`fork-version.sh`](../scripts/fork-version.sh) (`scripts/fork-version.sh` prints it), one
row per upstream version form; the revision is in [`patches/FORK_REVISION`](../patches/FORK_REVISION):

| Upstream (`GPUI version:` in `upstream/UPSTREAM`) | Fork crates | Example |
|---|---|---|
| GPUI release `X.Y.Z` (its `vX.Y.Z` tag is the commit) | `X.Y.Z-parallax.<revision>` | `0.3.1-parallax.1` |
| GPUI main snapshot `X.Y.Z-gpui.<YYYYMMDD>.g<rev>` | `X.Y.Z-parallax.0.gpui.<YYYYMMDD>.<revision>.g<rev>` | `0.3.1-parallax.0.gpui.20261209.2.g322df1c` |

[`sync-upstream.sh`](../scripts/sync-upstream.sh) picks the form ([upstream.md](upstream.md)): a snapshot's `X.Y.Z`
is the next patch after GPUI's own version, its date the commit's. Cargo and crates.io order versions by
[SemVer §11](https://semver.org/#spec-item-11): numeric identifiers numerically, below alphanumeric ones. So the `0`
puts every snapshot below the fork of the GPUI release on its base, snapshots sort by date then revision, and the `g`
keeps the rev alphanumeric (a rev of only digits would otherwise compare as a number, or have a leading zero, which
SemVer rejects). Lowest first, as [`fork-version-order.py`](../scripts/fork-version-order.py) checks (CI's
patch-tests job runs it on the computed version):

| # | Version | Why it sorts here |
|---|---|---|
| 1 | `0.3.0-parallax.1` | GPUI release 0.3.0, revision 1 |
| 2 | `0.3.0-parallax.12` | same base, revision 12 (numeric: 12 > 1) |
| 3 | `0.3.1-parallax.0.gpui.20261209.1.g322df1c` | snapshot of main after 0.3.0 |
| 4 | `0.3.1-parallax.0.gpui.20261209.2.g322df1c` | same snapshot, revision 2 |
| 5 | `0.3.1-parallax.0.gpui.20261223.1.g0a1b2c3` | later snapshot: date before revision and rev |
| 6 | `0.3.1-parallax.1` | the GPUI 0.3.1 release's fork, above every snapshot on its base (0 < 1) |
| 7 | `0.3.1-parallax.2` | its revision 2 |
| 8 | `0.3.2-parallax.0.gpui.20270106.1.gfedcba9` | snapshot after 0.3.1 |
| 9 | `0.3.2` | a release, above its pre-releases (Parallax never publishes one) |

Two snapshots of one day at the same revision fall back to comparing revs (ASCII): sync at most one GPUI commit a day.

**Sort-order caveat (owner kept the scheme, 2026-12-09).** Parallax 0.7.0 shipped on fork versions built from the gpui-pre
snapshot crates, up to `0.3.16-parallax.8`. Official GPUI's own version restarted lower (0.3.0), so today's
`0.3.1-parallax.0.gpui.20261209.N.g322df1c` sorts **below** `0.3.16-parallax.8` (0.3.1 < 0.3.16): crates.io's
"newest" stays the old fork until GPUI's version passes 0.3.16. Resolution is unaffected, as Parallax pins exactly.

**Never pin `0.3.1-parallax.0.gpui.20261209.1.g322df1c`.** It was published before the fork was built for Windows and
does not compile there (upstream's D3D11 renderer had moved under patches 0057, 0058 and 0153); revision 2 fixed it
and is what 0.7.1 ships ([compatibility.md](compatibility.md)).

Parallax pins it exactly (`version = "=0.3.1-parallax.0.gpui.20261209.2.g322df1c"`): an `=` requirement matches a
pre-release, which a `^` one would not. crates.io lists these as pre-releases; build metadata (`+gpui.322df1c`) can't
carry the rev, crates.io rejects versions that differ only in it.

- **New upstream version:** [`sync-upstream.sh`](../scripts/sync-upstream.sh) runs `fork-version.sh reset` (revision 1).
  Rerunning the sync after rebasing patches bumps the revision; reset it to 1 if that version was never published.
- **Patches changed between syncs:** `scripts/fork-version.sh bump` raises the revision and rewrites the
  `parallax-gpui*` pins in [`Cargo.toml`](../Cargo.toml). `fork-crates.sh` refuses to run while pins and revision disagree.
- **Content drift:** `FORK_REVISION` also records a sha256 of `upstream/UPSTREAM` + the sorted patches (and the
  AccessKit fork's). Change either without a bump and `fork-crates.sh` fails, so a published version never gets new
  content. `bump` records the hash.
- **A patch upstream fixed:** delete it at the next sync ([upstream.md](upstream.md#when-a-patch-stops-applying)).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
