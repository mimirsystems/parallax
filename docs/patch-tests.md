# Patch tests

Every core patch ships table-driven tests inside GPUI's own sources ([core-patches.md](core-patches.md#tests),
0006's in `window.rs`). They run as part of GPUI's lib tests on the patched fork crate `parallax-gpui`, which
`cargo test --workspace` never builds: Parallax's workspace only depends on it. They run on the host, so the iOS
and web parts of a patch are only compile-checked, by those targets' builds in [ci.yml](../.github/workflows/ci.yml).

## Run them

```sh
scripts/apply-patches.sh
scripts/patch-test.sh                  # all of parallax-gpui's lib tests, then the host backends' and pure modules'
scripts/patch-test.sh pointer_source   # libtest filters and flags pass through
```

It needs GNU sed (`sed -i`; on macOS, `gsed` as `sed`).

[`patch-test.sh`](../scripts/patch-test.sh) copies [`build/parallax-gpui/`](gpui-fork-crates.md#generate) to
`build/patch-tests/` (generated, git-ignored, rebuilt every run) and runs
`cargo test -p parallax-gpui --features test-support --lib` there, compiled into `target/patch-tests/`, then the
lib tests of each backend crate in its `host_backends` list (on Linux, `parallax-gpui-linux`: patches 0022, 0023 and
0053–0055's tables, [desktop-touch-linux.md](desktop-touch-linux.md#tests), [native-view-wayland.md](native-view-wayland.md#tests);
`parallax-gpui-wgpu`: patch 0047's hole, drawn by its headless renderer on the host's Vulkan, [native-view-hole.md](native-view-hole.md#tests)).
Each row names its features: the wgpu one adds `bench-support`, which upstream's text tests read the scene through, and
`gpui/image`, the PNG codec the [golden rows](material-goldens.md) read and write with. It never
changes `build/parallax-gpui/`, so what it tests is what [`publish-fork.sh`](../scripts/publish-fork.sh) packages,
plus the test-only changes the crates need because they can't run their own tests as shipped:

| Shipped crate lacks | The scratch copy gets |
|---|---|
| `assets/fonts/…` and `gpui_visual_tests/fonts/…` that `svg_renderer.rs` and gpui_renderer_wgpu's `cosmic_text_system.rs` tests `include_bytes!` from GPUI's repo | the first four `.ttf` files under `/usr/share/fonts`, as stand-ins (Ubuntu: `fonts-dejavu-core`) |
| the dev-dependencies the backends' tests use (the sync drops them) | the `dev_deps` table's rows: `naga` 31 with `wgsl-in` for parallax-gpui-wgpu's shader tests (wgpu 31's), `async-io` for parallax-gpui-linux's logind test; the script fails if a crate ships dev-dependencies of its own |
| `gpui/test_fonts/` at the path gpui_renderer_wgpu's `cosmic_text_system.rs` tests include it from (`../../gpui/`) | a `crates/gpui` link to `parallax-gpui` |
| the backdrop golden set gpui_renderer_wgpu's golden rows read from `../../goldens/` ([material-goldens.md](material-goldens.md)) | a `goldens` link to the repository's `goldens/`, so a new row's image lands there |

## Skipped tests

The `skips` array in the script lists tests by full name, each with its reason: today the `svg_renderer`
test that measures text in IBM Plex Sans, found by family name, which the stand-ins don't have. Every other test must
pass. Add a row only for a test this setup can't run, never for one a patch broke; fix the patch instead.
libtest's `--skip` matches substrings, so the script lists the tests first (`--list`) and fails unless each row
names exactly one test; your own filters still pass straight to libtest. `backend_skips` does the same for the backend
crates, where a row may name a whole module: today gpui_renderer_wgpu's `cosmic_text_system::tests::`, which shape text in
GPUI's fonts by family name.

## Backends' pure modules

gpui_platform_windows, gpui_renderer_d3d11, gpui_platform_ios and gpui_platform_apple compile only on their own OS and gpui_platform_web only on wasm32, and CI never builds a dependency's
tests on those rows. Their pure decision modules (plain values, no `windows`, objc2 or `web_sys` crate) therefore run
here: after GPUI's tests, the script adds one scratch crate per `pure_crates` row (`windows-pure`, `d3d11-pure`, `web-pure`,
`ios-pure`, `apple-pure`) to the scratch workspace, with each module of the row included by `#[path]` on `parallax-gpui`, and runs
its lib tests, in the backend's own edition (read from its fork manifest). Today: gpui_platform_windows's `pointer.rs`
([desktop-touch-windows.md](desktop-touch-windows.md)) and `accessibility_display.rs` ([os-settings.md](os-settings.md));
gpui_renderer_d3d11's `native_views.rs` ([native-view-windows.md](native-view-windows.md)), `directx_renderer/backdrop_plan.rs`
([material-directx.md](material-directx.md)) and `directx_renderer/hdr_plan.rs`; gpui_platform_web's `text_editing.rs`, `ime_edit_range.rs` and `key_char.rs`
([web-text-input.md](web-text-input.md)), `page_lifecycle.rs`, `window_sight.rs`, `window_focus.rs`, `keyboard_inset.rs` and `browser_history.rs` ([web-history.md](web-history.md))
([web-lifecycle.md](web-lifecycle.md)), `native_view_layout.rs` ([native-view-web.md](native-view-web.md)), `finger_shared_with_page.rs` ([web-islands-input.md](web-islands-input.md)); gpui_platform_ios's `ios/keyboard.rs`, `ios/keyboard_inset.rs` and `ios/spring_animation.rs`
([ios-keyboard.md](ios-keyboard.md)) and `ios/native_view_state.rs` ([native-view-apple.md](native-view-apple.md)), `ios/alert.rs`, `ios/document_picker.rs` and `ios/app_menu.rs` ([os-dialogs.md](os-dialogs.md)); gpui_platform_apple's `native_view_placement.rs` ([native-view-apple.md](native-view-apple.md)) and `path_filter_types.rs` ([os-dialogs.md](os-dialogs.md)). A listed module must use only `gpui` and `std`.

## CI

The `patch-tests` job in [ci.yml](../.github/workflows/ci.yml) ([ci.md](ci.md)) runs the script on Linux, separate
from the per-target build matrix.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
