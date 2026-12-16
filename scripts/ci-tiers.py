#!/usr/bin/env python3
"""Which CI tiers a change runs (docs/ci-tiers.md): the changed paths on stdin, one per line; prints GitHub step
outputs (`core=true`, `essentials=…`, `docs=…`, `plugins=<JSON list of plugin rows>`, `devices=<JSON list of the
device jobs to run>`).

Usage: git diff --name-only --no-renames BASE HEAD | scripts/ci-tiers.py --event EVENT --ref REF
       scripts/ci-tiers.py --all --event EVENT --ref REF    every tier (no usable base to diff against)
       scripts/ci-tiers.py --packages ROW                   the cargo `-p` flags of a PLUGINS row
       scripts/ci-tiers.py --test                           run the rows of TESTS below and check ci.yml's device jobs
`--no-renames`: a moved file is both its old and its new path, so both sides are classed.
"""

import argparse
import fnmatch
import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github/workflows/ci.yml"

# Plugin crates in this repository: row name → its directories (globs), each a Cargo package of the workspace. A row's
# own job runs when one of them changes, and every row's when core or essentials change. Its first directory may hold
# `ci.sh` for native checks (docs/ci-tiers.md#plugins). To add a plugin, add one row, or a directory to the row of the
# family it belongs to: a row is a runner and a cache.
PLUGINS = {
    "3d": ["plugins/3d"],
    "system": ["plugins/system"],
    "looks": ["plugins/looks"],
    # passkeys shares the row: it has no checks of its own beyond the cargo steps and its Kotlin.
    "inlays-and-passkeys": ["plugins/inlay", "plugins/inlay/example", "plugins/inlay-*", "plugins/passkeys"],
    # The 0.10 service crates (docs/services-desktop.md, docs/services-every-app.md): cargo steps and their Java, no checks
    # of their own. A new service crate adds its directory here.
    "services": [
        "plugins/tray-icon", "plugins/desktop-app-lifecycle", "plugins/desktop-app-updater",
        "plugins/global-keyboard-shortcuts", "plugins/media-keys", "plugins/app-storage",
        "plugins/device-and-network-info", "plugins/web-sign-in", "plugins/device-account-sign-in", "plugins/in-app-purchases", "plugins/print", "plugins/screen-control", "plugins/biometric-unlock", "plugins/store-review", "plugins/permissions", "plugins/receive-shared-content", "plugins/voice-assistant-actions", "plugins/system-search", "plugins/push-sender",
    ],
}

# Path → tier, first match wins (fnmatch globs, `*` crosses `/`). Pristine third-party copies come before the docs
# rows: their Markdown changes only at a sync. Anything no row names is core, so an unknown path runs everything.
# To move a path between tiers, add or move a row here and in docs/ci-tiers.md.
# A plugin's directory comes first (`tier_of`). cargo-parallax's templates are core, Markdown included: new.rs embeds
# them and its tests check them.
PATHS = [
    ("upstream/*", "core"),
    ("third_party/accesskit/*", "core"),
    ("crates/cli/templates/*", "core"),
    ("docs/*", "docs"),
    ("*.md", "docs"),
    ("scripts/ci-docs-check.py", "docs"),
    # The user guide and the docs site: its demos crate, generator and build script (docs/docs-site.md).
    ("guide/*", "docs"),
    ("skills/*", "docs"),
    ("site/docs-gen/*", "docs"),
    ("scripts/docs-site.sh", "docs"),
    # The homepage and the local looks page (docs/site.md), and the preview script that serves them with the gallery.
    ("site/web/*", "docs"),
    ("site/home/*", "docs"),
    ("scripts/gallery-preview.sh", "docs"),
    ("api/*", "essentials"),
    ("crates/motion/*", "essentials"),
    ("crates/widgets/*", "essentials"),
    ("examples/motion/*", "essentials"),
    ("examples/widgets/*", "essentials"),
    ("scripts/widgets-*", "essentials"),
    ("scripts/widgets_checks*", "essentials"),
    # Gate 10's metrics: the goldens test (examples/widgets) uses them.
    ("crates/shot-diff/*", "essentials"),
    # Gate 10's device parity: the reference apps and their driver (docs/looks-checks.md).
    ("refapps/*", "looks"),
    ("scripts/looks-checks*", "looks"),
    ("scripts/gtk-ref*", "looks"),
    ("scripts/motion-idle-check*", "essentials"),
    ("scripts/web-back-check.mjs", "essentials"),
    ("scripts/semver-check.sh", "essentials"),
    ("scripts/api-snapshot.sh", "essentials"),
    ("*", "core"),
]

# Tier → the tiers it runs: what depends on it is tested with it. `plugins` stands for every plugin's row. The docs
# check runs on every change (`tiers`): docs link code by path, so a moved or deleted file breaks them. `plugin-builds`:
# the Windows and Apple compile jobs the 3d and inlay rows share.
CASCADE = {
    "core": {"core", "essentials", "plugins", "plugin-builds"},
    "essentials": {"essentials", "plugins", "plugin-builds"},
    "plugin:3d": {"plugin:3d", "plugin-builds"},
    "plugin:inlays-and-passkeys": {"plugin:inlays-and-passkeys", "plugin-builds"},
    "plugin:services": {"plugin:services", "plugin-builds"},
    "docs": {"docs"},
    "looks": {"looks"},
}

# Device job (ci.yml) → the tier that runs it; each job's `if:` reads
# `contains(fromJSON(needs.changes.outputs.devices), '<job>')`. Jobs that run examples/hello or examples/native-view
# are essentials: both draw parallax-widgets' text field and bind parallax-motion's navigator (the facade's entry
# points), so a widgets or motion change runs them, and a core change runs them through the cascade. To add a device
# job, add a row here and that `if:` to the job; `--test` checks the two agree.
DEVICE_JOBS = {
    "linux-touch": "essentials",  # hello's traces and accessibility tree, native-view on Wayland
    "windows-touch": "essentials",  # the same on Windows
    "android-smoke": "essentials",  # hello's text field, IME and back
    "gate5-linux": "essentials",  # hello and native-view through cargo-parallax, per target
    "gate5-windows": "essentials",
    "gate5-macos": "essentials",
    "gate5-ios": "essentials",  # with hello's accessibility tree
    "gate5-web": "essentials",  # with hello's text input and semantics
    "gate5-android": "essentials",
    "gate5-release-signing": "core",  # signs a release build: cargo-parallax and the Android glue only
    "essentials-linux": "essentials",  # the motion idle and widget checks per target
    "essentials-windows": "essentials",
    "essentials-macos": "essentials",
    "essentials-ios": "essentials",
    "essentials-web-chromium": "essentials",  # the web in two parallel jobs: Chromium, then Firefox (mouse, then touch)
    "essentials-web-firefox": "essentials",
    "essentials-android": "essentials",
    # parallax-system's checks per target (plugins/system/example/checks/expected.json, docs/system-checks.md).
    "system-linux": "plugin:system",
    "system-windows": "plugin:system",
    "system-macos": "plugin:system",
    "system-ios": "plugin:system",
    "system-android": "plugin:system",
    "system-web": "plugin:system",
    # parallax-3d's runtime checks (scripts/3d-checks.sh, docs/plugin-3d.md): Wayland in a headless GNOME Shell, the
    # web in Chromium on WebGL2 and WebGPU.
    "parallax-3d-linux": "plugin:3d",
    "parallax-3d-web": "plugin:3d",
    # The 3d, inlay and passkeys plugins' Windows and Apple sides compiled where nothing runs them, Swift included.
    "plugins-windows-build": "plugin-builds",
    "plugins-apple-build": "plugin-builds",
    # Gate 10's reference apps (refapps/, docs/refapps.md), each built on its own OS: their own paths, and every full
    # run (nightly, main, tags), never through the cascade: a reference app's build is slow.
    "looks-winui": "looks",
    "looks-swiftui": "looks",
    "looks-gtk": "looks",
}

# Refs and events that always run every tier: where merges and releases are decided.
FULL_REFS = ["refs/heads/main", "refs/heads/release/*", "refs/tags/*"]
FULL_EVENTS = {"workflow_dispatch", "schedule"}
# The device, desktop and Gate 5 jobs (emulators, compositors, clean builds) skip plain branch pushes; they run on
# pull requests and on the full refs above (`gh workflow run ci.yml --ref <branch>` starts them on a branch).
DEVICE_EVENTS = {"pull_request", "workflow_dispatch"}


def tier_of(path, plugins):
    rows = [(f"{glob}/*", f"plugin:{name}") for name, globs in plugins.items() for glob in globs] + PATHS
    return next(tier for pattern, tier in rows if fnmatch.fnmatchcase(path, pattern))


def packages(globs):
    """`-p <name>` for the Cargo package in each directory of a PLUGINS row."""
    manifests = [m for glob in globs for m in sorted(ROOT.glob(f"{glob}/Cargo.toml"))]
    return " ".join(f"-p {tomllib.loads(m.read_text())['package']['name']}" for m in manifests)


def tiers(paths, event, ref, everything=False, plugins=PLUGINS):
    full_ref = event in FULL_EVENTS or any(fnmatch.fnmatchcase(ref, r) for r in FULL_REFS)
    full = everything or full_ref or not paths
    hit = {"core"} if full else {tier_of(p, plugins) for p in paths}
    # A full run (nightly, main, tags) adds the tiers no cascade reaches.
    hit |= {"looks"} if full_ref else set()
    run = set()
    for tier in hit:
        run |= CASCADE.get(tier, {tier})
    names = sorted(plugins) if "plugins" in run else sorted(t[len("plugin:"):] for t in run if t.startswith("plugin:"))
    # A plugin's device jobs run with its row: on its own change and through the cascade (`plugins`).
    run |= {f"plugin:{name}" for name in names}
    # Devices run with their tier only off plain branch pushes.
    devices = full_ref or event in DEVICE_EVENTS
    return {
        "core": "core" in run,
        "essentials": "essentials" in run,
        "docs": True,
        "plugins": [{"name": n, "path": plugins[n][0], "packages": packages(plugins[n])} for n in names],
        "devices": sorted(job for job, tier in DEVICE_JOBS.items() if devices and tier in run),
    }


def workflow_device_jobs(text):
    """(job, the job its `if:` names) for every ci.yml job whose `if:` reads the devices output."""
    job, found = None, []
    for line in text.splitlines():
        if header := re.match(r"^  ([a-z0-9-]+):$", line):
            job = header[1]
        elif named := re.search(r"needs\.changes\.outputs\.devices\b.*?'([a-z0-9-]+)'", line):
            found.append((job, named[1]))
    return found


def workflow_tier_needs(text):
    """The jobs named in the `needs: [...]` of every `tier-*` verdict job of ci.yml."""
    job, found = None, set()
    for line in text.splitlines():
        if header := re.match(r"^  ([a-z0-9-]+):$", line):
            job = header[1]
        elif job and job.startswith("tier-") and (needs := re.match(r"^    needs: \[(.*)\]$", line)):
            found |= {name.strip() for name in needs[1].split(",")}
    return found


def outputs(result):
    return "\n".join(f"{k}={json.dumps(v) if isinstance(v, list) else str(v).lower()}" for k, v in result.items())


PR = ("pull_request", "refs/pull/1/merge")
PUSH = ("push", "refs/heads/wave-20-ci")
# The rows run with the real plugin table plus a plugin without device jobs, so both kinds are exercised.
DEMO = {"demo": ["plugins/demo"], **PLUGINS}
EVERY_PLUGIN = sorted(DEMO)
# Expected device jobs: every one, the ones an essentials change runs (with every plugin's, by the cascade),
# system's own, none.
ALL = sorted(DEVICE_JOBS)
# What a core change runs on a pull request: every device job but the full-run-only looks job.
CORE = sorted(job for job, tier in DEVICE_JOBS.items() if tier != "looks")
LOOKS = sorted(job for job, tier in DEVICE_JOBS.items() if tier == "looks")
SYSTEM_UI = sorted(job for job, tier in DEVICE_JOBS.items() if tier == "plugin:system")
BUILDS = sorted(job for job, tier in DEVICE_JOBS.items() if tier == "plugin-builds")
THREE_D = sorted(BUILDS + [job for job, tier in DEVICE_JOBS.items() if tier == "plugin:3d"])
ESSENTIAL = sorted(job for job, tier in DEVICE_JOBS.items() if tier == "essentials" or tier.startswith("plugin"))
NONE = []
# (name, paths, (event, ref), expected outputs; `plugins` as names). One row per path class and per full ref.
TESTS = [
    ("docs only", ["docs/ci.md", "CHANGELOG.md"], PR, dict(core=False, essentials=False, docs=True, devices=NONE, plugins=[])),
    ("guide demos and docs-gen are docs", ["guide/demos/src/lib.rs", "site/docs-gen/src/main.rs"], PR, dict(core=False, essentials=False, docs=True, devices=NONE, plugins=[])),
    ("site pages and the gallery preview are docs", ["site/home/src/parallax/site.tsx", "scripts/gallery-preview.sh"], PR, dict(core=False, essentials=False, docs=True, devices=NONE, plugins=[])),
    ("crate readme is docs", ["crates/widgets/README.md"], PR, dict(core=False, essentials=False, docs=True, devices=NONE)),
    ("upstream markdown is core", ["upstream/gpui_util/README.md"], PR, dict(core=True, essentials=True, devices=CORE)),
    ("accesskit copy is core", ["third_party/accesskit/upstream/accesskit_unix/CHANGELOG.md"], PR, dict(core=True, essentials=True, devices=CORE)),
    ("cli template markdown is core", ["crates/cli/templates/plugin/README.md"], PR, dict(core=True, essentials=True, docs=True, devices=CORE)),
    ("flutter ledger is docs", ["third_party/flutter/PORTED.md"], PR, dict(core=False, essentials=False, docs=True, devices=NONE)),
    ("widgets crate runs the app devices", ["crates/widgets/src/list.rs"], PR, dict(core=False, essentials=True, docs=True, devices=ESSENTIAL, plugins=EVERY_PLUGIN)),
    ("motion example", ["examples/motion/src/main.rs"], PR, dict(core=False, essentials=True, docs=True, devices=ESSENTIAL)),
    ("api snapshot", ["api/parallax.txt"], PR, dict(core=False, essentials=True, devices=ESSENTIAL)),
    ("widget check script", ["scripts/widgets-checks.py"], PR, dict(core=False, essentials=True, devices=ESSENTIAL)),
    ("widget check engine", ["scripts/widgets_checks.py"], PR, dict(core=False, essentials=True, devices=ESSENTIAL)),
    ("essentials push skips devices", ["crates/motion/src/lib.rs"], PUSH, dict(core=False, essentials=True, docs=True, devices=NONE)),
    ("patch is core", ["patches/0001-x.patch"], PR, dict(core=True, essentials=True, docs=True, devices=CORE, plugins=EVERY_PLUGIN)),
    ("facade is core", ["crates/parallax/src/lib.rs"], PR, dict(core=True, essentials=True, devices=CORE)),
    ("hello is core", ["examples/hello/src/main.rs"], PR, dict(core=True, essentials=True, devices=CORE)),
    ("workflow is core", [".github/workflows/ci.yml"], PR, dict(core=True, essentials=True, devices=CORE)),
    ("lock file is core", ["Cargo.lock"], PR, dict(core=True, essentials=True, devices=CORE)),
    ("core push skips devices", ["patches/0001-x.patch"], PUSH, dict(core=True, essentials=True, docs=True, devices=NONE)),
    ("docs and essentials", ["docs/ci.md", "crates/widgets/src/a.rs"], PUSH, dict(core=False, essentials=True, docs=True, devices=NONE)),
    ("a moved file is classed by both paths", ["scripts/foo.sh", "docs/foo.sh"], PR, dict(core=True, docs=True, devices=CORE)),
    ("plugin's own change", ["plugins/demo/src/lib.rs"], PR, dict(core=False, essentials=False, docs=True, devices=NONE, plugins=["demo"])),
    ("system's change runs its devices", ["plugins/system/src/lib.rs"], PR, dict(core=False, essentials=False, docs=True, devices=SYSTEM_UI, plugins=["system"])),
    ("3d's change runs its devices", ["plugins/3d/src/gpu.rs"], PR, dict(core=False, essentials=False, docs=True, devices=THREE_D, plugins=["3d"])),
    ("an inlay plugin's change compiles it everywhere", ["plugins/inlay-map/apple/MapView.swift"], PR, dict(core=False, essentials=False, docs=True, devices=BUILDS, plugins=["inlays-and-passkeys"])),
    ("the inlay engine's push skips devices", ["plugins/inlay/src/engine.rs"], PUSH, dict(core=False, essentials=False, devices=NONE, plugins=["inlays-and-passkeys"])),
    ("a service crate compiles on every target", ["plugins/tray-icon/src/lib.rs"], PR, dict(core=False, essentials=False, docs=True, devices=BUILDS, plugins=["services"])),
    ("passkeys shares the inlays' row", ["plugins/passkeys/src/lib.rs"], PR, dict(core=False, essentials=False, devices=BUILDS, plugins=["inlays-and-passkeys"])),
    ("system's push skips devices", ["plugins/system/example/checks/expected.json"], PUSH, dict(core=False, essentials=False, devices=NONE, plugins=["system"])),
    ("main runs all", ["docs/ci.md"], ("push", "refs/heads/main"), dict(core=True, essentials=True, docs=True, devices=ALL, plugins=EVERY_PLUGIN)),
    ("release branch runs all", ["docs/ci.md"], ("push", "refs/heads/release/0.4"), dict(core=True, essentials=True, docs=True, devices=ALL)),
    ("tag runs all", [], ("push", "refs/tags/v0.4.0"), dict(core=True, essentials=True, docs=True, devices=ALL)),
    ("shot-diff is essentials", ["crates/shot-diff/src/lib.rs"], PR, dict(core=False, essentials=True, devices=ESSENTIAL)),
    ("a reference app runs looks", ["refapps/compose/build.gradle"], PR, dict(core=False, essentials=False, docs=True, devices=LOOKS, plugins=[])),
    ("the GTK measuring scripts run looks", ["scripts/gtk-ref.sh"], PR, dict(core=False, essentials=False, docs=True, devices=LOOKS, plugins=[])),
    ("the looks driver runs looks", ["scripts/looks-checks.py"], PR, dict(core=False, essentials=False, devices=LOOKS)),
    ("a looks push skips devices", ["refapps/compose/build.gradle"], PUSH, dict(core=False, essentials=False, devices=NONE)),
    ("nightly runs all", [], ("schedule", "refs/heads/main"), dict(core=True, essentials=True, docs=True, devices=ALL)),
    ("manual run runs all", ["docs/ci.md"], ("workflow_dispatch", "refs/heads/x"), dict(core=True, essentials=True, docs=True, devices=ALL)),
    ("no diff runs all", [], PUSH, dict(core=True, essentials=True, docs=True, devices=NONE)),
]


def run_tests():
    failed = 0
    for name, paths, (event, ref), want in TESTS:
        got = tiers(paths, event, ref, plugins=DEMO)
        got["plugins"] = [row["name"] for row in got["plugins"]]
        got = {k: got[k] for k in want}
        if got != want:
            failed += 1
            print(f"FAIL {name}: got {got}, want {want}")
    # Every plugin row has packages to check, so a renamed directory doesn't turn its job into a workspace run.
    if empty := sorted(name for name, globs in PLUGINS.items() if any(not packages([glob]) for glob in globs)):
        failed += 1
        print(f"FAIL plugin rows with a directory that holds no package: {empty}")
    # ci.yml's device jobs and DEVICE_JOBS name the same jobs, each `if:` naming its own job.
    found = workflow_device_jobs(WORKFLOW.read_text())
    if sorted(named for _, named in found) != ALL or any(job != named for job, named in found):
        failed += 1
        print(f"FAIL ci.yml device jobs {found} do not match DEVICE_JOBS {ALL}")
    # Every device job is in some tier verdict, or its failure gates no merge.
    unjudged = sorted(set(ALL) - workflow_tier_needs(WORKFLOW.read_text()))
    if unjudged:
        failed += 1
        print(f"FAIL device jobs in no tier-* job's needs: {unjudged}")
    print(f"{len(TESTS) + 3 - failed}/{len(TESTS) + 3} rows pass")
    return 1 if failed else 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--event")
    parser.add_argument("--ref")
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--packages", metavar="ROW")
    args = parser.parse_args()
    if args.test:
        return run_tests()
    if args.packages:
        print(packages(PLUGINS[args.packages]))
        return 0
    paths = [] if args.all else [line.strip() for line in sys.stdin if line.strip()]
    print(outputs(tiers(paths, args.event, args.ref, everything=args.all)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
