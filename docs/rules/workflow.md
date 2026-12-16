# Workflow: changes, releases, machines

Up: [AGENTS.md](../../AGENTS.md) · See also: [CI](../ci.md), [releasing](../releasing.md), [known gaps](../known-gaps.md), [code style](code-style.md)

- **The plan** is the owner's, in `drafts/ROADMAP.md` (git-ignored, like every plan and draft). Tick a box only when its work
  is merged and checked. Agree the scope before building; new ideas on the way wait for the next round.
- **Before finishing a change:** `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `scripts/ci-docs-check.py`. Say
  what you did not run. Tests: [code style](code-style.md#tests).
- **Commits:** one concern each, imperative subject. Work on a branch. Push, merge, publish and tag only when the owner says so.
- **New targets** get a CI row ([ci.md](../ci.md)) in the same change.
- **Agents.** Small work is done in the main session. Anything handed off goes to the cheapest model and effort that can do
  it, with a narrow brief, in its own git worktree. At most two agents compile at once.
- **Releases** ([releasing.md](../releasing.md) has the steps) happen when the owner asks: a patch on the current line if it
  only adds or fixes, the next 0.N line if it breaks anything ([api-stability.md](../api-stability.md) says what breaks). A
  change that breaks our API deprecates first where it can, and writes its CHANGELOG "Migration" lines in the same commit;
  a new line also ships `docs/migrations/0.N.md` ([migration-template.md](../migration-template.md)) and its row in
  [compatibility.md](../compatibility.md). Patch releases ship from `release/0.N`.
- **Memory budget** (the owner's machine has 31 GB). Cargo with `CARGO_BUILD_JOBS=6`, Gradle with
  `-Dorg.gradle.workers.max=4 -Dorg.gradle.jvmargs=-Xmx2g`. At most two emulators (check `adb devices` first), each with
  `-memory 2048 -cores 2 -no-snapshot-save -gpu host`. Shut an emulator down as soon as its check is done and stop the
  Gradle daemon (`./gradlew --stop`). Over budget, wait.
- **The owner's Mac.** All files on `pixl-mac` live under `/Users/Shared/parallax/`. Changes to iOS or macOS code are
  compiled there; `cargo parallax run ios` starts an example on the simulator.
- **When GPUI surprises you,** add a row to [upstream-notes-2.md](../upstream-notes-2.md) with the commit.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
