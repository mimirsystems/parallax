# Compatibility

What each release line is built on. A line is one tested set: `parallax` and its inner crates (one version), one
exact `parallax-gpui*` pin and one Rust toolchain. Rules: [api-stability.md](api-stability.md). Plugins put a
"plugin ↔ parallax line" table in their README ([plugins.md](plugins.md)).

| Line | Fork `parallax-gpui*` | Upstream commit | Rust | Min iOS | Min Android |
|---|---|---|---|---|---|
| 0.10.0 | `0.3.1-parallax.0.gpui.20261214.2.gdbda355` | zed-industries/gpui `dbda355` (2026-12-14) | 1.100.0 | 17 | API 28 |
| 0.9.0 | `0.3.1-parallax.0.gpui.20261209.6.g322df1c` | zed-industries/gpui `322df1c` (2026-12-09) | 1.100.0 | 17 | API 28 |
| 0.8.0 | `0.3.1-parallax.0.gpui.20261209.4.g322df1c` | zed-industries/gpui `322df1c` (2026-12-09) | 1.100.0 | 17 | API 28 |
| 0.7.1 | `0.3.1-parallax.0.gpui.20261209.2.g322df1c` | zed-industries/gpui `322df1c` (2026-12-09) | 1.100.0 | 17 | API 28 |
| 0.7.0 | `0.3.16-parallax.8` | Zed `344bcda` (2026-12-06, gpui-pre 0.3.16) | 1.100.0 | 17 | API 28 |
| 0.6.x | `0.3.16-parallax.0.zed.20261203.12.g0ad6d70` (0.6.2: `.7`) | `0ad6d70` (2026-12-03) | 1.100.0 | 17 | API 28 |
| 0.4.x | `0.3.16-parallax.0.zed.20261203.3.g0ad6d70` (0.4.0: `.1`) | `0ad6d70` (2026-12-03) | 1.100.0 | 17 | API 28 |
| 0.3.x | `0.3.15-parallax.0.zed.20261128.5.gec7624f` | `ec7624f` (2026-11-28) | 1.100.0 | 17 | API 28 |
| 0.2.x | `0.3.15-parallax.0.zed.20261128.3.gec7624f` | `ec7624f` (2026-11-28) | 1.100.0 | 17 | API 28 |
| 0.1.12 | `0.3.15-parallax.0.zed.20261128.1.gec7624f` | `ec7624f` (2026-11-28) | 1.100.0 | 17 | API 28 |
| 0.1.4–0.1.11 | `0.3.14-parallax.7` to `.12` | `f126950` (gpui-pre 0.3.14) | 1.98.1 | 17 | API 28 |

Lines before 0.4 broke inside the line (0.1.12 needed a new toolchain); the API rule ends that. Earlier 0.1.x
releases are in [CHANGELOG.md](../CHANGELOG.md).

## Where the values come from

| Column | Source |
|---|---|
| Fork | the `=` pins in [Cargo.toml](../Cargo.toml), revision in [patches/FORK_REVISION](../patches/FORK_REVISION) ([gpui-fork-versions.md](gpui-fork-versions.md)) |
| Upstream commit | [upstream/UPSTREAM](../upstream/UPSTREAM): zed-industries/gpui from 0.7.1; before, Zed's monorepo through the gpui-pre snapshots |
| Rust | [rust-toolchain.toml](../rust-toolchain.toml), upstream's toolchain at that commit |
| Min iOS, Android | AGENTS.md "Minimum OS"; `ios.min_ios` and `android.min_sdk` floors in [config.rs](../crates/cli/src/config.rs) |

Every release adds or updates its line's row in the same commit as the version bump. `cargo parallax new --plugin`
writes the newest line and its toolchain into a new plugin ([new.rs](../crates/cli/src/new.rs) `LINE`, `TOOLCHAIN`; a
test keeps `TOOLCHAIN` equal to rust-toolchain.toml).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
