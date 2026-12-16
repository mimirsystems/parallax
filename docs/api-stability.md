# API stability

What apps and plugins can rely on from 0.4.0, the first line under the API rule (owner decision 2026-12-02;
[GPUI and release decisions](rules/decisions-gpui.md)).
Versions per line: [compatibility.md](compatibility.md). Plugins: [plugins.md](plugins.md).

## One crate, two tiers

Apps and plugins depend on `parallax` only. It re-exports everything they need, so one version pins a tested set.

| Tier | What | Promise within a line |
|---|---|---|
| **A**, Parallax's own | Widgets and their builders, theme tokens and style builders, motion, the behaviour table, entry points (`run`, `android_main!`), gesture tuning, plugin extension points, `cargo parallax` commands and `parallax.toml` / `[package.metadata.parallax]` keys | Source-compatible: code that builds on 0.N.0 builds on every 0.N.x. Checked by `cargo-semver-checks` in CI |
| **B**, GPUI | `parallax::gpui`: `App`, `Window`, `Context`, `Entity`, elements, the style DSL, events, geometry, backends | Re-exported, not wrapped. Unchanged within a line (one exact fork pin); a GPUI sync that breaks it waits for the next line |

**Outside both**, however public: `#[doc(hidden)]` items. In `parallax-inlay` ([inlay.md](inlay.md)) those are the
modules `windows`, `linux` and `web`, which Parallax's own media kinds share and which follow the engines they wrap, and
`InlayEventSender::send_event`, for generated code. Any of them may change in a patch release.

## Semver rules

- Every release is `0.N.x`. **Any breaking change opens the next line** (`0.N+1.0`), whatever its source: our crates,
  a fork patch, a GPUI sync, a toolchain bump, a minimum OS raise. Patch releases (`0.N.x+1`) only add or fix.
- A breaking line opens at most every 6–8 weeks, so breaks are batched; it ships a migration guide
  (`docs/migrations/0.N.md`, from [migration-template.md](migration-template.md)).
- The crates move in lockstep: one version for the facade, the inner crates and `cargo-parallax`.
- 1.0 waits for a stable upstream `gpui`; a 1.0 facade over a pre-release cannot keep its promise.

## What counts as breaking

| Change | Breaking? |
|---|---|
| Removing or renaming a public item, changing a signature or trait bound, adding a required trait method | yes |
| Adding a field to a struct without `#[non_exhaustive]` or private fields; adding a variant to an exhaustive enum | yes |
| Adding items, defaulted trait methods, fields of a `#[non_exhaustive]` struct, variants of a `#[non_exhaustive]` enum | no |
| A GPUI sync that changes any re-exported item (`cargo-semver-checks` on the fork crates decides) | yes; else no |
| A prop, event, command, variant or record field with a default in an inlay's spec: what it generates is `#[non_exhaustive]` | no |
| A record field without one (`new` takes it), a spec name changed or gone | yes |
| A fork patch that grows a GPUI type that is not `#[non_exhaustive]` | yes |
| A new required Rust toolchain, a raised minimum iOS or Android, a new required `parallax.toml` key | yes |
| Different defaults in the behaviour table that keep every API | no, but a CHANGELOG line |
| A `cargo parallax` flag or key removed, or its meaning changed | yes |

## Deprecation

A Tier A item is deprecated in line N with `#[deprecated(since = "0.N.0", note = "use …")]` and removed no earlier
than line N+2, so a plugin always has one whole line that builds with warnings only. Tier B renames get an alias as a
fork patch that lives one line. `pub use` cannot be deprecated: moved re-export paths stay as `#[doc(hidden)]` aliases
for one line. Every deprecation is a CHANGELOG line naming its replacement.

## Branches

`main` holds the next line. Fixes for the current line land on `release/0.N` (cut at `0.N.0`) and ship as
`0.N.x`; a fix that applies to both is merged to `main` too. Only the newest line gets fixes.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
