# Releasing

How a release goes out, in order. The rules it follows (when to release, what breaks a line, `release/0.N`):
[api-stability.md](api-stability.md). Every crate moves in lockstep: one version for the facade, the inner crates
and `cargo-parallax`.

## Patch or line?

| The release holds | Version | Branch |
|---|---|---|
| Fixes and additions only (`scripts/semver-check.sh` passes, a sync's verdict is `patch`) | `0.N.x+1` | `release/0.N`; a fix for both is merged to `main` too |
| Any break: an API change, a fork patch or sync with verdict `line`, a toolchain or minimum OS bump | `0.N+1.0` | `main`, then cut `release/0.N+1` from it |

Checks and verdicts: [api-checks.md](api-checks.md).

## Steps

1. **CI green** on the release commit, every tier (main, `release/*` and manual runs run everything,
   [ci-tiers.md](ci-tiers.md)). A failure on runner or emulator trouble is recorded in
   [known-flaky.md](known-flaky.md), with its run, not waved through silently.
2. **Version**: `[workspace.package] version` and the inner crates' `version = "…"` in the root
   [Cargo.toml](../Cargo.toml), and each plugin's `parallax = { …, version = "…" }` (plugins/*/Cargo.toml) to the
   release's version: a plugin needs the APIs the release adds, and `^0.N.x` keeps an app on an older patch
   otherwise; `api/*.txt` rewritten if the API moved (`scripts/api-snapshot.sh`). A new line also goes into the
   docs' header (`LINE` in [page.rs](../site/docs-gen/src/page.rs)) and the guide's and skill's `"0.N"` snippets.
3. **Docs**: a `CHANGELOG.md` entry (Added, Changed, Fixed; a breaking line adds Migration); for a new line, a
   migration guide `docs/migrations/0.N.md` from [migration-template.md](migration-template.md) and a row in
   [compatibility.md](compatibility.md); `NOTICE` and every `third_party/*/PORTED.md` current.
   Every doc's footer: audit `docs/` and `skills/` against the code, then
   `scripts/docs-stamp.sh <version>` (it sets the audited version and stamps any doc without a footer).
4. **Fork crates first**, when the fork version changed: `scripts/publish-fork.sh --dry-run`, then
   `scripts/publish-fork.sh` ([gpui-fork-crates.md](gpui-fork-crates.md)); `--published` exits 0 once all are up.
   The dry run packages on Linux and compiles no Windows or Apple code, so publish only after CI's windows, macos
   and ios rows passed on the new pin (on a branch, the package step only warns that the fork is unpublished): 0.7.1's
   first fork revision went out without that and never compiled on Windows ([gpui-fork-versions.md](gpui-fork-versions.md)).
   A published version never changes: a broken one is fixed by `fork-version.sh bump` and a new publish.
5. **Parallax crates**, in dependency order: `parallax-web`, `parallax-ios`, `parallax-android`, `parallax-motion`,
   `parallax-platform`, `parallax-ext`, `parallax-icons`, `parallax-widgets`, `parallax`, the plugins (`parallax-system`,
   `parallax-looks`, `parallax-3d`, `parallax-style`, `parallax-passkeys`, `parallax-inlay`, then the `parallax-inlay-*`
   kinds), the old names `parallax-native-ui` and `parallax-presets`, `parallax-inlay-code-generator`, then
   `cargo-parallax`. crates.io takes about five new names at once, then one every 10 minutes: wait and go on
   (`cargo publish -p <crate>`; a `cargo package` of each first, as [ci-local.md](ci-local.md) does).
6. **Tag, release and branch**: tag `v0.N.x` on the commit crates.io published from (`.cargo_vcs_info.json` in the
   `.crate` names it) and push it; then `gh release create v0.N.x --verify-tag --title "Parallax 0.N.x" --notes-file`
   with the version's CHANGELOG section, so the GitHub page's Latest matches crates.io. A new line also pushes
   `release/0.N`. The README's version badge reads crates.io and needs no edit.
7. **Fresh install**, headless, outside the repo: `cargo install cargo-parallax --version 0.N.x`, then make
   [new-app.md](new-app.md)'s app and a `cargo parallax new --plugin` crate, build each for the host and
   `cargo check --target wasm32-unknown-unknown`, and check the lock file has no path dependency. Record it in the
   CHANGELOG entry.

Never publish from a dirty tree, and never put session links in tags, release notes or commits.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
