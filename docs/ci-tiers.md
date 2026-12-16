# CI tiers

[ci.yml](../.github/workflows/ci.yml) runs only what a change can break. Its first job, `changes`, pipes the changed
paths into [ci-tiers.py](../scripts/ci-tiers.py), which maps them to tiers through its tables, and every other job
runs when its tier is on. Jobs per tier: [ci.md](ci.md).

| Tier | Paths (first row wins) | Runs |
|---|---|---|
| core | `upstream/`, `third_party/accesskit/`, `crates/cli/templates/` (Markdown too: new.rs embeds it), and anything no other row names: `patches/`, the fork and sync scripts, `crates/{parallax, platform, android, ios, web, ext, cli, touch-inject, a11y-table}`, `examples/{hello, native-view}`, `.github/`, `Cargo.*`, the toolchain | the full matrix: builds with their core rows, java-tests, patch tests, release signing |
| essentials | `crates/{motion, widgets, shot-diff}`, `examples/{motion, widgets}`, `api/`, the widget, motion-idle, back-button, semver and snapshot scripts | the six builds (host tests, clippy per target), `api`, `essentials-*` (motion idle and widget checks per target), and every device job that runs hello or native-view (touch, android-smoke, `gate5-*`) |
| plugin:`<name>` | the plugin's directories (a `PLUGINS` row) | that plugin's `plugin` row and device jobs; 3d's and the inlays' also `plugin-builds` |
| plugin-builds | none of its own: the cascade | `plugins-windows-build`, `plugins-apple-build`: the compile jobs those two rows share |
| looks | `refapps/`, `scripts/looks-checks*` | the `looks-*` device jobs (the reference apps' builds, [refapps.md](refapps.md)), judged by `tier looks`; every full run adds them, no cascade does |
| docs | `docs/`, every other `*.md` (AGENTS, CHANGELOG, READMEs, ledgers), `scripts/ci-docs-check.py`, `guide/`, `skills/`, `site/docs-gen/`, `site/web/`, `scripts/docs-site.sh`, `scripts/gallery-preview.sh` | only `docs`: links, index, lean limit, and the docs site job (which every change runs) |

**Cascade** (`CASCADE`): a core change runs core, essentials and every plugin; an essentials change runs essentials and
every plugin; a plugin change runs that plugin; a docs-only change runs docs alone. Every change runs the docs check:
docs link code by path, so a moved or deleted file breaks them. A change touching two tiers runs both.
Unknown paths are core, so a new directory runs everything until a row moves it.

**Everything runs** on `main`, `release/*`, tags, `workflow_dispatch` and the nightly `schedule` (03:00 UTC), and
when there is no diff to read.

**Devices.** The jobs that drive emulators, simulators, compositors and browsers, or build from nothing (touch,
android-smoke, `gate5-*`, `essentials-*`), are rows of `DEVICE_JOBS` (job → tier), listed in the `devices` output
that each job's `if:` reads. hello and native-view draw the widgets' text field and bind the motion navigator, so
the jobs that run them are essentials (a core change reaches them through the cascade); only release signing is core.
They run on pull requests and on the refs above, never on plain branch pushes; start them on a branch with `gh workflow run ci.yml --ref <branch>`. This keeps the slow widget checks
(Windows about an hour, iOS, the web about 25 minutes in two parallel jobs) to core and essentials changes and to main and tags.

**The diff.** `git diff --name-only --no-renames`, so a moved file counts at both its old and its new path. Pull
requests: from where the branch left its base (`base...HEAD`). Pushes: from the commit the branch
moved from; a new branch or a force push without that commit diffs from where it left `main`. A push run cancelled by a
newer push is not made up: the newer run tests only its own commits, so a pull request (which diffs the whole
branch) is where merges are decided.

## Required checks

One job per tier, `tier core`, `tier essentials`, `tier plugins`, `tier looks` and `tier docs`, needs every job of its tier and
passes when each passed or was skipped (tier off), failing when one failed or was cancelled, or when `changes` failed.
Branch protection, when `main` has it (2026-12-11: it has none), should name these five; adding a job means adding it to its tier's `needs`.

## Plugins

A plugin crate in this repository is in one row of `PLUGINS` (`name → directories`, workspace members): today
`system` ([system.md](system.md)), `looks` ([looks.md](looks.md), no device jobs), `3d`
([plugin-3d.md](plugin-3d.md)) and `inlays-and-passkeys`, one runner and cache for every `plugins/inlay*` and
`plugins/passkeys`, so a new inlay plugin needs no row ([inlay.md](inlay.md)). Its device jobs are `DEVICE_JOBS` rows of tier `plugin:<name>`
(`system-{linux,windows,macos,ios,android,web}`, `parallax-3d-{linux,web}`, in `tier plugins`' needs); they run with the plugin's row, so a
core or essentials change starts them through the cascade too. Its matrix row
runs check-facade-deps.sh, clippy and tests on the host, clippy for Android, `cargo check` for wasm, then the
plugin's own `ci.sh` when it has one (Java or Swift checks, cargo-semver-checks). Plugins outside this repository use
the CI the plugin template makes (`docs/plugins.md`).

## Docs

[ci-docs-check.py](../scripts/ci-docs-check.py): every relative link and `#anchor` in the repository's own Markdown
resolves (pristine copies under `upstream/` and `third_party/accesskit/upstream/`, and the templates under
`crates/cli/templates/`, which link inside the repository they are written to, excepted), every `docs/*.md` is
listed in [README.md](README.md), and none is over 80 lines (the index excepted). `--test` runs its slug rows. The
publish hook: on `main`, `scripts/ci-docs-publish.sh` runs once it exists (a site or wiki build).

## Change the tables

- Move a path: add a row to `PATHS` above the catch-all, and a row to the table above.
- Add a job: give it `needs: changes` and its tier's `if:` (a device job: a `DEVICE_JOBS` row and
  `if: contains(fromJSON(needs.changes.outputs.devices), '<job>')`), and add it to a `tier-*` job's `needs`. A
  job split to run in parallel (essentials-web-chromium, -firefox) is one row per job.
- `scripts/ci-tiers.py --test` runs the rows of `TESTS` (one per path class and full ref, with a `demo` plugin) and
  checks ci.yml's device jobs against `DEVICE_JOBS`; the `changes` job runs it first. Add a row with every new path row.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
