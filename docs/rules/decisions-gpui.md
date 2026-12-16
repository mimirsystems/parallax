# Decisions: GPUI, upstream, rendering, releases

Up: [AGENTS.md](../../AGENTS.md) · See also: [patch rules](patches.md), [releasing](../releasing.md), [API stability](../api-stability.md)

Settled: do not reopen without the owner.

| Topic | Decision |
|---|---|
| Published GPUI | Our patched GPUI fork, published as `parallax-gpui*` crates; all Parallax crates depend on it (patch rule 11). Rebuilt from upstream + patches at each sync; patches upstream fixed are dropped. |
| Upstream source | Official [`zed-industries/gpui`](https://github.com/zed-industries/gpui), pinned to one commit (`upstream/UPSTREAM`): Zed's GPUI with its history, standalone-buildable, iOS and web included (from 2026-12-09; before that the `gpui-pre-*` snapshot crates). Not `gpui-ce`: it has no iOS and is diverging from Zed. |
| Upstream handling | `upstream/` is a pristine copy (the pinned commit's crates, packaged by `scripts/sync-upstream.sh`), never hand-edited. `patches/*.patch` are applied by script into `build/gpui-patched/`, which `scripts/fork-crates.sh` turns into the `parallax-gpui*` fork crates in `build/parallax-gpui/` (both generated, git-ignored). Parallax crates depend on the fork crates, published to crates.io as `parallax-gpui*`; for local builds the workspace points at `build/parallax-gpui/` via `[patch]`. Upstream filing (against `zed-industries/gpui`) is paused (patch rule 14). |
| Sync cadence | Every two weeks: move to the latest `zed-industries/gpui` main commit (or release). |
| Toolchain | Same `rust-toolchain.toml` channel and edition as upstream. Bump only when upstream bumps. |
| Renderer | iOS: upstream Metal (`gpui_platform_apple`). Android: `gpui_renderer_wgpu` on Vulkan, GL fallback; GL first on emulators. Web: upstream `gpui_platform_web`. Desktop: upstream renderers. No hand-written Vulkan or Metal backends. |
| Web threading | Single-threaded on stable: `gpui_platform` without its `multithreaded` feature on wasm32. Revisit when upstream threads work on stable. |
| Text | Upstream per platform: CoreText on Apple (macOS needs `gpui_platform`'s `font-kit` feature, set in the workspace), cosmic-text on Android, Linux and web. |
| Flutter | Second source of truth: port its platform glue and behaviour, use its tests as the oracle for upstream ([porting](porting.md)). Pinned commit in `third_party/flutter/PORTED.md`. |
| Gesture oracle tests | Drive GPUI through its test platform (events in, gestures and scroll offsets out). Pure maths (velocity, simulations) is tested in-crate inside its port patch; `scripts/patch-test.sh` runs them. |
| Releases | The API rule (owner decision, 2026-12-02; from 0.4.0): apps and plugin crates depend on the facade `parallax` only; Parallax's own API (Tier A) is source-compatible within a line (`cargo-semver-checks` in CI, `#[deprecated]` shims living at least two lines); GPUI is re-exported as `parallax::gpui`, not wrapped; any breaking change opens the next 0.N line, patch releases only add or fix; a breaking line opens at most every 6–8 weeks; fixes for the current line ship from `release/0.N`. Details: what counts as breaking, tiers and deprecation: [api-stability.md](../api-stability.md); line → fork, upstream commit, toolchain, minimum OS: [compatibility.md](../compatibility.md); plugins: [plugins.md](../plugins.md). |

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
