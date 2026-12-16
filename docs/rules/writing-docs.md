# Writing docs

Up: [AGENTS.md](../../AGENTS.md) · See also: [docs index](../README.md), [how a guide page is written](../../guide/README.md#how-a-page-is-written), [docs site](../docs-site.md)

`docs/` explains how Parallax's code works. `AGENTS.md` and `docs/rules/` hold the rules; docs link to them, never
repeat them.

- **One topic per file, lean.** Aim under 80 lines. Split a file before it grows past that.
- **Only what is true now.** Plans, research, audits, spikes and check results go into `drafts/` (git-ignored), not the
  repo: they go stale and mislead. What is still open goes in [known-gaps.md](../known-gaps.md), what shipped in the
  [changelog](../../CHANGELOG.md).
- **What agents load stays small.** `AGENTS.md` and [SKILL.md](../../skills/parallax/SKILL.md) hold only what every task
  needs and link to notes; each note links up to its parent and across to its neighbours. New detail goes into a note.
  [ci-docs-check.py](../../scripts/ci-docs-check.py) holds their length limits (`LEAN`).
- **Hyperlink everything.** Link the code it describes (`[apply-patches.sh](../scripts/apply-patches.sh)`), the other
  docs it relies on, and upstream sources. Every doc is listed in [`docs/README.md`](../README.md).
- **Say why and how to use it.** What a script or table does, how to run or extend it, what it must never do.
  Don't narrate the code line by line.
- **Docs change with the code.** A change that alters behaviour, a script, a table or a command updates its doc in the same commit.
- **Every doc keeps its footer** (last-updated date, audited version, issue link). A change to a doc updates its date; the release audit updates the version with [`scripts/docs-stamp.sh`](../../scripts/docs-stamp.sh) `<version>`, which also stamps a doc that has none.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
