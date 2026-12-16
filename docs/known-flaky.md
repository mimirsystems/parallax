# Known flaky CI jobs

CI failures that were runner, emulator or timing trouble rather than a product or check bug, kept so a rerun is a
decision with evidence, not a habit. Owner rule (2026-12-03): an obviously flaky
test does not hold a release; it is fixed or taken out in a later pass. Add a row per new flake (job, symptom, the runs
it failed and passed in, follow-up); delete it once its follow-up lands.

| Job | Symptom | Failed in | Passed in (same code) | Follow-up |
|---|---|---|---|---|
| `gate5 ios` | cancelled by its own 18-minute job timeout while every check so far passed (`hello`'s build 9.6 min against 7.4 before, iPad boot 4 min) | 47054526547 (2587ab2) | 47048259285 (13.7 min), 47053521004 | timeout 30 min (essentials-ios 60), set from the slowest run plus margin: GitHub's macOS runners vary by about 50% |
| `essentials ios` | idb's companion never answered after a 9-minute first simulator boot: `Could not connect to localhost:10883` | 47053521004 (018d461, without the iOS lane's boot-first fix) | 47048259285 | none while the boot-first single-iPad design holds; reopen if it recurs on `wave-20-ios` or later |
| `essentials ios` | `motion-idle-check.sh ios`: no `motion: idle frames` line within 900 s | 49861244183 (875eb694) | its rerun | none; a row of its own if it recurs |
| `java-tests`, `plugin system`, `system android`, `essentials android`, `plugin inlays-and-passkeys`, `gate5 release-signing` | Gradle downloads fail: Maven Central `429` on Robolectric's jars, `nativeruntime-dist-compat`, the foojay plugin | 14 runs to 2026-12-16, 49757626128 | reruns | rust-cache saves from main only since 0.8.0, so caches stop evicting Robolectric's; `plugins/system/ci.sh` retries its Gradle run 3 times (0.10.0); if it recurs elsewhere, prefetch with retries |
| `system linux` | every Wayland row `no system-status after launch` (an empty tree), X11 all passed | 48701457057 | 48717741606 | none yet; a row if it recurs |
| `gate5 android` | `dump the accessibility screen`: hello's Accessibility list is not `scrollable` in two dumps a second apart | 48753221558 (ffa4813b), 48918957483 | 48853815001 (ffa4813b) | a real race in the app, not the runner's: 0.8.0's known issue ([CHANGELOG](../CHANGELOG.md)), to find and fix |
| `system ios` | the first launched row, `alert/os`: `no system-status after launch`, every later row passed | 48922449263 | 48853815001, 48918957483 | the symptom of `system linux` above; a longer first wait if it recurs |
| `windows-touch` | WebView2 `no click in the page`; a fling's momentum off one row (−962 against −1070; −794 under MacOs against −1193) | 48918957483 (the same −962.63); the 2026-12-11 audit; 49861244183 (875eb694) | same commit 3 times; 49861244183's rerun | timing suspected; unconfirmed |
| `android-smoke` | the emulator runner's `adb` never reached it: `could not connect to TCP port 5554: Connection refused` | 49861244183 (875eb694) | its rerun | none: the runner's emulator |
| `patch tests` | Mesa lavapipe `SIGSEGV` in a headless renderer test | once | rerun | none: the runner's driver |
| `tier <name>` | fails when any job in its tier failed or was cancelled, so it repeats one of the rows above | 47054526547, 47053521004 | | none: it is the summary |

## Known issues (product)

Rows that fail every run because of a product bug found by the check, released over by owner decision (2026-12-03).

| Since | Check | Bug | Runs | Follow-up |
|---|---|---|---|---|
| 2026-12-05 | `essentials android`: `sheet/touch/detents: the close button closes`, `combobox/touch/tap the field, type, tap an option` | with the soft keyboard up inside a sheet, the app's main thread stalls 20–25 s on the CI emulator's software GPU, so the check sees no node; both pass on a GPU emulator | 48343002962 (0.7.0), 48424994225 (0.7.1) | skipped under `--ci` since 0.8.0 ([widgets_checks.py](../scripts/widgets_checks.py) `CI_ROWS`, red in 13 of 18 runs); find the stall, then delete both |

The Windows accent row (2026-12-09) was the check counting ClearType's blue text fringe as the old accent;
[system-colors-windows-check.sh](../scripts/system-colors-windows-check.sh) now ignores it.

## Removed checks

Checks taken out as unreliable on CI runners (owner decision, 2026-12-09). The feature stays; only
the check went. Each row keeps the evidence that led to it.

| Removed | Check | Why | Evidence |
|---|---|---|---|
| 2026-12-09 | `parallax-3d web`: the "20 or more a second" floor of `3D frames keep pace with GPUI's frames` ([3d-web-check.mjs](../scripts/3d-web-check.mjs)); the pacing half (3D within 2 of GPUI's count) stays | on SwiftShader's CPU WebGPU GPUI and the 3D both draw 11–21 frames a second, equal every second, so the floor measured the runner's CPU; the WebGL2 leg of the same job holds 30–35 | failed 47313239660 (cafba7c9), 47314678555 (90cd2a7f), 47324167347 (0.6.1), 48231165081 (WebGPU 11–16 frames a second, 3D equal to GPUI's each second); passed 47308963683 |
| 2026-12-09 | `presets android`: the whole CI job, examples/widgets' Gallery on the emulator against the Compose reference app, light and dark ([looks-checks.py](../scripts/looks-checks.py) `android --runs 3 --ref compose`); the job held nothing else, so it and its `tier looks` entry went. The script's Android and Compose rows stay for local runs ([looks-checks.md](looks-checks.md)) | it failed before measuring anything: our Gallery's first tab did not settle within 30 s of a fresh launch on the CI emulator | 48231165081 (`RuntimeError: ours: no tab-gallery after launch`, looks-checks.py `shoot`) |
| 2026-12-09 | `system windows`: `share/os/the share window closed without a target answers dismissed (ShareCanceled)` ([expected.json](../plugins/system/example/checks/expected.json)), and its `share` window locator in [widgets_checks.py](../scripts/widgets_checks.py). The other OSes' share rows stay | the status stays `system: ready`, expected `system: share dismissed`: the runner sends no `ShareCanceled` and the window-activated fallback never fires ([system-windows.md](system-windows.md)). Closing the share window stays an owner check | 47222251838, 47272891848 (v0.6.0), 47298457287, 47314678555, 47324167347 (0.6.1), 48231165081 |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
