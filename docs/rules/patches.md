# Upstream and patch rules

Up: [AGENTS.md](../../AGENTS.md) · See also: [writing a patch](../patches.md), [patch list](../patch-list.md), [syncing upstream](../upstream.md), [fork crates](../gpui-fork-crates.md), [GPUI decisions](decisions-gpui.md)

1. **Upstream is read-only.** Never edit `upstream/` or `build/`. Change upstream only by adding a patch.
2. **Dependencies point one way.** Parallax depends on GPUI. GPUI never depends on Parallax.
3. **Add, don't modify.** New behaviour goes in a Parallax crate or an extension trait first. A patch needs a written reason why neither works.
4. **Patches are small and gated.** One concern each, about 200 lines max, behind a target `cfg` when the code is platform-specific. No feature flags for behaviour.
   Near-verbatim ports of proven code (Flutter, winit, other mature crates) are exempt from the size limit: one patch per port, whatever its size (owner decisions, 2026-11-26 and 2026-11-27).
   **Survive upstream syncs** (owner decision, 2026-11-27, from the upstream rehearsal): put new code in new files and keep
   the hooks into upstream files small; keep our own ids out of ranges upstream uses (Windows messages in `WM_APP + n`,
   never `WM_USER + n`; likewise for other id spaces). A weekly CI job applies every patch to GPUI's `main` and reports drift
   ([upstream.md](../upstream.md)).
5. **Each patch has a header:** what it changes, why, and the upstream PR link once filed.
6. **Upstream what you can.** Every patch is written so it could be filed upstream (filing is paused, see rule 14). When upstream merges it, delete it at the next sync.
7. **No editor code.** Never copy Zed's editor or text stack crates (GPL). Only Apache-licensed GPUI crates.
8. **Licenses.** Every vendored dependency keeps its license file. Flag anything not Apache-compatible before it lands. Keep `NOTICE` current.
9. **Naming.** "Parallax, built on GPUI". Never "Zed" or "GPUI" in a product name. One exception: our published
   GPUI fork crates are named `parallax-gpui*` (rule 11), so it is clear they are Parallax's build of GPUI.
10. **One patch, two layouts.** Patches are written against the vendored layout (one directory per package); `scripts/patch-paths.sh` translates them to `zed-industries/gpui`'s `crates/` layout for filing upstream.
11. **We publish our own GPUI fork.** Published Parallax crates depend on our patched GPUI, published to crates.io as
    `parallax-gpui*` crates (one per upstream GPUI crate), built from `upstream/` + `patches/` at each sync. Every patch
    therefore reaches crates.io users. When upstream fixes something a patch did, the patch is dropped at the next sync.
    The fork crates keep upstream's code and licence (Apache-2.0) and credit Zed and `zed-industries/gpui` in their README and `NOTICE`; a fork crate
    that carries Flutter-ported code is `Apache-2.0 AND BSD-3-Clause` and ships `LICENSE-FLUTTER` (porting rule 5).
12. **Core-type changes are patches.** Changes to GPUI's own types (pointer device tags, touch opt-out, keyboard type)
    go in as patches to the fork like any other; no side-channel API is needed.
13. **Drafts before anything public.** Upstream issues, PRs and discussions are drafted in `drafts/upstream/` (git-ignored, owner-only)
    and shown to the owner before they are opened.
14. **Our GPUI fork carries the patches; upstreaming is paused.** [`xuckless/gpui`](https://github.com/xuckless/gpui),
    a GitHub fork of `zed-industries/gpui` (owner decision, 2026-12-09), keeps a `parallax` branch: the commit from `upstream/UPSTREAM` plus every patch, rebuilt by `scripts/sync-fork.sh` at each sync. The owner has
    paused contacting Zed (2026-11-26): Zed's AI policy and GPUI's CONTRIBUTING want PRs and posts written and opened
    by a person (GPUI bans PRs from autonomous agents), so agents
    only keep patches, the fork branch and notes in `drafts/upstream/` (git-ignored, owner-only) ready. Apps get every patch through our published
    `parallax-gpui*` crates (rule 11).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
