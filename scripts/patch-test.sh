#!/usr/bin/env bash
# Run GPUI's own lib tests, every patch's tests among them, on the patched fork crate parallax-gpui.
# On Linux it also runs parallax-gpui-linux's lib tests (host_backends below).
# The crate can't run them as shipped, so this tests a scratch copy of build/parallax-gpui/ in build/patch-tests/
# (generated, git-ignored, rebuilt every run) with three test-only changes, and never touches build/parallax-gpui/:
#   - stand-in fonts at the paths svg_renderer.rs and gpui_renderer_wgpu's cosmic_text_system.rs include from
#     GPUI's assets/ and gpui_visual_tests, which are not vendored;
#   - the dev-dependencies upstream tests use (naga, async-io; `dev_deps` below), which vendoring drops;
#   - a crates/gpui link to parallax-gpui, the path gpui_renderer_wgpu's tests include gpui's test_fonts/ by.
# Then it tests the pure modules of gpui_platform_windows, gpui_renderer_d3d11, gpui_platform_ios and others
# (pure_crates below) on the host as scratch crates.
# Usage: scripts/patch-test.sh [libtest args...]   e.g. scripts/patch-test.sh pointer_source
# Needs GNU sed (sed -i). Run scripts/apply-patches.sh first. See docs/patch-tests.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
in="build/parallax-gpui"
out="build/patch-tests"
cd "$root"

die() { echo "patch-test: $*" >&2; exit 1; }

[[ -d $in ]] || die "no $in; run scripts/apply-patches.sh"
rm -rf "$out"
mkdir -p "$out"
cp -a "$in" "$out/crates"

# svg_renderer.rs and cosmic_text_system.rs include "../../../assets/fonts/<path>" from crates/<crate>/src/, so
# assets/ sits in $out. Any fonts do, except that font_face_info.rs reads Lilex-Regular as a fixed-pitch one; the tests
# that need GPUI's own are in `skips` and `backend_skips`.
included=(lilex/Lilex-Regular.ttf ibm-plex-sans/IBMPlexSans-Regular.ttf lilex/Lilex-Bold.ttf
    ibm-plex-sans/IBMPlexSans-Italic.ttf)
installed=$(find /usr/share/fonts -name '*.ttf' | LC_ALL=C sort)
mono=$(grep -m1 'Mono' <<< "$installed") || die "need a *Mono*.ttf under /usr/share/fonts as a stand-in font (Ubuntu: fonts-dejavu-core)"
mapfile -t fonts < <(echo "$mono"; grep -vxF "$mono" <<< "$installed" | head -n 3)
(( ${#fonts[@]} == ${#included[@]} )) \
    || die "need ${#included[@]} .ttf files under /usr/share/fonts as stand-in fonts (Ubuntu: fonts-dejavu-core)"
for i in "${!included[@]}"; do
    mkdir -p "$(dirname "$out/assets/fonts/${included[$i]}")"
    cp "${fonts[$i]}" "$out/assets/fonts/${included[$i]}"
done
# Its tests also include fonts of gpui_visual_tests, which is not vendored.
mkdir -p "$out/crates/gpui_visual_tests/fonts/noto"
for noto in NotoSansArabic-Regular NotoSansHebrew-Regular; do
    cp "${fonts[0]}" "$out/crates/gpui_visual_tests/fonts/noto/$noto.ttf"
done
# gpui_renderer_wgpu's cosmic_text_system.rs tests include "../../gpui/test_fonts/GpuiTestColor.ttf"; in the fork workspace
# the crate directory is parallax-gpui/.
ln -s parallax-gpui "$out/crates/gpui"
# The renderers' backdrop golden rows read goldens/ from "../../goldens/" of their crate (patch 0151); a link, so a
# new row's golden is written into the repository for review.
ln -s ../../goldens "$out/goldens"

# Dev-dependencies the crates' own tests use, which vendoring drops (sync-upstream.sh); the scratch copies get them
# back. One row per crate: "fork crate|dependency line", as GPUI's manifest has it. Add a row when an upstream test
# needs another.
dev_deps=(
    'parallax-gpui|static_assertions = "1.1"'                                # executor.rs's Send and Sync checks
    'parallax-gpui-wgpu|naga = { version = "31", features = ["wgsl-in"] }'   # shader tests (wgpu 31's Naga)
    'parallax-gpui-linux|async-io = "2.6"'                                   # power.rs's logind test
)
for row in "${dev_deps[@]}"; do
    IFS='|' read -r crate dep <<<"$row"
    manifest="$out/crates/$crate/Cargo.toml"
    grep -q '^\[dev-dependencies\]' "$manifest" && die "$crate has dev-dependencies now: update this script"
    printf '\n[dev-dependencies]\n%s\n' "$dep" >> "$manifest"
done

# Tests skipped by full name, one row each with the reason. Add a row only for a test this setup can't run, never
# for a test a patch broke.
skips=(
    # It looks the bundled fonts up by family name ("IBM Plex Sans", "Lilex"); stand-ins have other names.
    svg_renderer::tests::measured_text_width_matches_rasterized_advance
)
test_cmd=(cargo test --manifest-path "$out/crates/Cargo.toml" -p parallax-gpui --features test-support --lib
    --target-dir target/patch-tests --)

# libtest's --skip matches substrings, so each row must name exactly one test: then it skips that test and no other,
# and user filters ("$@") still work as libtest filters. A renamed or removed test fails here too.
mapfile -t tests < <("${test_cmd[@]}" --list --format terse | sed -n 's/: test$//p')
skip_args=()
for test in "${skips[@]}"; do
    matches="$(printf '%s\n' "${tests[@]}" | grep -cF -- "$test" || true)"
    # Not grep -q: quitting at the first match can kill printf mid-write, which pipefail reads as no match.
    printf '%s\n' "${tests[@]}" | grep -xF -- "$test" >/dev/null && [[ $matches == 1 ]] \
        || die "skip '$test' must name exactly one test; it matches $matches"
    skip_args+=(--skip "$test")
done

"${test_cmd[@]}" "${skip_args[@]}" "$@"

# gpui_platform_windows, gpui_renderer_d3d11, gpui_platform_ios and gpui_platform_apple build only on their own OS and
# gpui_platform_web only on wasm32, so their pure decision modules
# (plain values, no `windows`, objc2 or `web_sys` crate) are tested here as one host crate per backend on
# parallax-gpui, members of the scratch workspace.
# One row per backend: "scratch crate:fork crate:modules", each module its path under the crate's src/ without
# ".rs", space-separated. To add a module, add its path to its backend's row. A module listed must use only `gpui`
# and `std`.
pure_crates=(
    "windows-pure:parallax-gpui-windows:pointer accessibility_display"
    "d3d11-pure:parallax-gpui-d3d11:native_views directx_renderer/backdrop_plan directx_renderer/hdr_plan"
    "web-pure:parallax-gpui-web:text_editing ime_edit_range page_lifecycle window_sight window_focus keyboard_inset native_view_layout browser_history key_char finger_shared_with_page"
    "ios-pure:parallax-gpui-ios:ios/keyboard ios/keyboard_inset ios/spring_animation ios/native_view_state ios/alert ios/document_picker ios/app_menu"
    "apple-pure:parallax-gpui-apple:native_view_placement path_filter_types"
)
for row in "${pure_crates[@]}"; do
    IFS=: read -r name backend modules <<<"$row"
    pure="$out/crates/$name"
    mkdir -p "$pure/src"
    # The modules' edition is their backend's own.
    edition="$(sed -n 's/^edition = "\(.*\)"$/\1/p' "$out/crates/$backend/Cargo.toml")"
    [[ -n $edition ]] || die "no edition in $backend's Cargo.toml"
    cat > "$pure/Cargo.toml" <<EOF
[package]
name = "$name"
version = "0.0.0"
edition = "$edition"
publish = false

[dependencies]
gpui = { package = "parallax-gpui", path = "../parallax-gpui", features = ["test-support"] }
EOF
    {
        echo "#![allow(dead_code)] // their callers are $backend's target-only glue"
        for module in $modules; do
            printf '#[path = "../../%s/src/%s.rs"]\nmod %s;\n' "$backend" "$module" "${module##*/}"
        done
    } > "$pure/src/lib.rs"
    sed -i "s/^members = \[\$/members = [\n    \"$name\",/" "$out/crates/Cargo.toml"
    grep -qx "    \"$name\"," "$out/crates/Cargo.toml" || die "could not add $name to the scratch workspace"
    cargo test --manifest-path "$out/crates/Cargo.toml" -p "$name" --lib --target-dir target/patch-tests -- "$@"
done

# Backend crates whose lib tests also run here, where their patches put table tests; one row per crate this host
# builds. Add a row when a backend patch ships tests the host can run.
# One row per crate: "crate|features".
host_backends=()
[[ $(uname -s) == Linux ]] && host_backends+=('parallax-gpui-linux|test-support')   # 0022's Wayland and 0023's X11 touch tables
# 0047's native view hole (headless renderer); upstream's text tests read the scene through bench-support, and the
# backdrop golden rows read and write PNGs through gpui's image codecs.
[[ $(uname -s) == Linux ]] && host_backends+=('parallax-gpui-wgpu|test-support,bench-support,gpui/image')

# Backend tests skipped, one row each with the reason, as `skips` above. A row may name a whole test module.
backend_skips=(
    # Every one shapes text in GPUI's IBM Plex Sans or Lilex, found by family name; the stand-ins have other names.
    cosmic_text_system::tests::
)
for row in "${host_backends[@]}"; do
    IFS='|' read -r crate features <<<"$row"
    skip_args=()
    for test in "${backend_skips[@]}"; do skip_args+=(--skip "$test"); done
    cargo test --manifest-path "$out/crates/Cargo.toml" -p "$crate" --features "$features" --lib \
        --target-dir target/patch-tests -- "${skip_args[@]}" "$@"
done
