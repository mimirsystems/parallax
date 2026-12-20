#!/usr/bin/env bash
# Turn build/gpui-patched/ (upstream + patches) into the publishable parallax-gpui* fork crates in build/parallax-gpui/,
# and build/accesskit-patched/ (third_party/accesskit/upstream + its patches) into the parallax-accesskit-* fork crates
# beside them, plus a workspace manifest there so publish-fork.sh can package them together. apply-patches.sh runs this
# last; run it alone after editing build/gpui-patched/ while making a patch (docs/patches.md). build/ is generated:
# never edit it. Each crate keeps upstream's code, [lib] name, licence and metadata; only its name, version,
# inter-crate deps, description, repository and README change, plus the licence of a crate patches port code into
# (`ported` below). Version: scripts/fork-version.sh. See docs/gpui-fork-crates.md and docs/accesskit-fork-crates.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
in="build/gpui-patched"
accesskit_in="build/accesskit-patched"
out="build/parallax-gpui"
cd "$root"
source scripts/fork-version.sh

die() { echo "fork-crates: $*" >&2; exit 1; }

# Upstream package (its upstream/ dir) → its fork crate. The fork names predate GPUI's renames of its platform,
# renderer and scheduler crates and are kept, so a sync never renames a published crate. To extend: one row per new
# upstream/ crate (sync-upstream.sh lists crates added). AccessKit: accesskit_<x> → parallax-accesskit-<x>.
forks="
gpui                    parallax-gpui
gpui-macros             parallax-gpui-macros
gpui_bench_metrics      parallax-gpui-bench-metrics
gpui_derive_refineable  parallax-gpui-derive-refineable
gpui_http_client        parallax-gpui-http-client
gpui_platform           parallax-gpui-platform
gpui_platform_apple     parallax-gpui-apple
gpui_platform_ios       parallax-gpui-ios
gpui_platform_linux     parallax-gpui-linux
gpui_platform_macos     parallax-gpui-macos
gpui_platform_web       parallax-gpui-web
gpui_platform_windows   parallax-gpui-windows
gpui_refineable         parallax-gpui-refineable
gpui_renderer_d3d11     parallax-gpui-d3d11
gpui_renderer_metal     parallax-gpui-metal
gpui_renderer_wgpu      parallax-gpui-wgpu
gpui_scheduler          parallax-gpui-scheduler
gpui_shared_string      parallax-gpui-shared-string
gpui_sum_tree           parallax-gpui-sum-tree
gpui_util               parallax-gpui-util
"
fork_name() {
    local fork
    fork="$(awk -v crate="$1" '$1 == crate { print $2 }' <<<"$forks")"
    [[ -n $fork ]] || die "$1 has no fork crate: add its row to \`forks\` in fork-crates.sh"
    echo "$fork"
}
accesskit_fork_name() { local x="${1#accesskit_}"; echo "parallax-accesskit-${x//_/-}"; }

# Code our patches port into vendored crates, one row per source, fields split by "|": the crates it lands in, the
# term their licence gains (none when it is Apache-2.0, as GPUI's), the licence file each ships (source:name, none if
# none) and the credit each README gets. A patch that ports a listed source into another crate adds the crate to its
# row; one that ports a new source adds a row (and a NOTICE credit, AGENTS.md porting rule 5).
ported=(
    "gpui gpui_platform_apple gpui_platform_ios gpui_platform_web gpui_platform_windows gpui_platform_macos|BSD-3-Clause|third_party/flutter/LICENSE:LICENSE-FLUTTER|Some patches port code from [Flutter](https://github.com/flutter/flutter) (Copyright 2014 The Flutter Authors), under the BSD 3-Clause License (see LICENSE-FLUTTER); each ported file names its source. Parallax is not affiliated with or endorsed by Google or the Flutter project."
    "gpui_platform_ios|MIT|third_party/react-native/LICENSE:LICENSE-REACT-NATIVE|Some patches port code from [React Native](https://github.com/facebook/react-native) (Copyright Meta Platforms, Inc. and affiliates), under the MIT License (see LICENSE-REACT-NATIVE); each ported file names its source."
    "gpui_platform_windows gpui_platform_linux|||Some patches port code from [winit](https://github.com/rust-windowing/winit) (Copyright the winit contributors), under the Apache License 2.0; each ported file names its source."
    "gpui gpui_platform_linux gpui_renderer_d3d11|BSD-3-Clause|third_party/chromium/LICENSE:LICENSE-CHROMIUM|Some patches port or adapt code from [Chromium](https://chromium.googlesource.com/chromium/src) (Copyright The Chromium Authors), under the BSD 3-Clause License (see LICENSE-CHROMIUM); each such file names its source."
    "gpui gpui_platform_linux|||Some patches port code from [AccessKit](https://github.com/AccessKit/accesskit) (Copyright The AccessKit Authors), under the Apache License 2.0 (AccessKit is MIT OR Apache-2.0); each ported file names its source."
    "gpui_platform_apple gpui_platform_ios|MIT|third_party/expo/LICENSE:LICENSE-EXPO|Some patches port code from [Expo](https://github.com/expo/expo) (Copyright (c) 2015-present 650 Industries, Inc. (aka Expo)), under the MIT License (see LICENSE-EXPO); each ported file names its source."
    "gpui_platform_ios|||Some patches port code from [Tauri](https://github.com/tauri-apps/plugins-workspace) (Copyright the Tauri Programme within The Commons Conservancy), under the Apache License 2.0 (Tauri is Apache-2.0 OR MIT); each ported file names its source."
    "gpui_renderer_d3d11|MIT|third_party/winui/LICENSE:LICENSE-WINUI|Some patches take values from [microsoft-ui-xaml](https://github.com/microsoft/microsoft-ui-xaml) (Copyright (c) Microsoft Corporation), under the MIT License (see LICENSE-WINUI); each such file names its source."
    "gpui_renderer_d3d11|||Some patches port code from [wgpu](https://github.com/gfx-rs/wgpu) (Copyright The gfx-rs developers), under the Apache License 2.0 (wgpu is MIT OR Apache-2.0); each ported file names its source."
    "gpui-macros|||Some patches port code from [GPUI Kit](https://github.com/longbridge/gpui-kit) (Copyright 2024 - 2026 Longbridge), under the Apache License 2.0; each ported file names its source."
    "gpui_platform_web|||Some patches port code from [page-lifecycle](https://github.com/GoogleChromeLabs/page-lifecycle) (Copyright 2018 Google Inc.), under the Apache License 2.0; each ported file names its source."
)

# The licence files every AccessKit fork crate ships (source:name): AccessKit's own, Chromium's for the code
# AccessKit derived from Chromium (its node.rs files say so).
accesskit_licences=(
    third_party/accesskit/LICENSE-MIT:LICENSE-MIT
    third_party/accesskit/LICENSE-APACHE:LICENSE-APACHE
    third_party/accesskit/LICENSE.chromium:LICENSE.chromium
)

fork_check
upstream_version="$(fork_upstream_version)"
version="$(fork_version)"
gpui_rev="$(sed -n 's/^GPUI commit: *\([0-9a-f]\{40\}\).*/\1/p' upstream/UPSTREAM)"
[[ -n $gpui_rev ]] || die "no GPUI commit in upstream/UPSTREAM"
# Upstream package → fork crate, as "package=fork;" pairs for rewrite_manifest.
gpui_pins="$(awk 'NF == 2 { printf "%s=%s;", $1, $2 }' <<<"$forks")"
[[ -d $in && -d $accesskit_in ]] || die "no $in or $accesskit_in; run scripts/apply-patches.sh"

# The AccessKit fork crates, one "crate vendored-version" line each (from its UPSTREAM file; lines, not an associative
# array: macOS ships bash 3.2), and the "fork name=fork version;" pins rewrite_manifest gives GPUI's deps on them.
accesskit_crates="$(sed -n -E 's/^(accesskit_[a-z_]+) +([^ ]+) .*$/\1 \2/p' third_party/accesskit/upstream/UPSTREAM)"
[[ -n $accesskit_crates ]] || die "no crates in third_party/accesskit/upstream/UPSTREAM"
accesskit_pins=""
while read -r crate crate_version; do
    accesskit_pins+="$(accesskit_fork_name "$crate")=$(fork_accesskit_version "$crate_version");"
done <<<"$accesskit_crates"

# The workspace pins the fork exactly; a stale pin would build one version and publish another.
stale="$(grep 'package = "parallax-gpui' Cargo.toml | grep -v "version = \"=$version\"" || true)"
[[ -z $stale ]] || die "Cargo.toml must pin every parallax-gpui* crate to =$version (scripts/fork-version.sh bump
rewrites both):
$stale"

# Writes manifest $1 as fork crate $3's manifest $2: version $4, licence $5 (empty: unchanged), description $6.
# Manifests are crates.io-normalized: one key per line, every dep its own table, `package` in it only when the dep is
# renamed. Per table: in [package] set name, version, description, repository, readme; in a dep table on an upstream
# crate (its `package`, else its key, is in `forks`), or one naming a parallax-accesskit-* crate (patch 0090), set the
# package to the fork crate, the exact fork version and a path to the sibling fork crate (cargo drops the path on
# publish; it is what links the crates locally and orders `cargo package --workspace`). Every other line passes through.
rewrite_manifest() {
    local src=$1 dest=$2 fork=$3 crate_version=$4 license=$5 description=$6
    awk -v fork="$fork" -v version="$crate_version" -v gpui_version="$version" -v license="$license" \
        -v description="$description" -v accesskit_pins="$accesskit_pins" -v gpui_pins="$gpui_pins" '
        BEGIN {
            # Fork name → version of each AccessKit fork crate; upstream package → its fork crate.
            n_pins = split(accesskit_pins, pins, ";")
            for (i = 1; i <= n_pins; i++) if (split(pins[i], pin, "=") == 2) accesskit[pin[1]] = pin[2]
            n_pins = split(gpui_pins, pins, ";")
            for (i = 1; i <= n_pins; i++) if (split(pins[i], pin, "=") == 2) gpui_fork[pin[1]] = pin[2]
            # [package] keys we set (key → value); to change another key, add a row.
            package["name"] = fork
            package["version"] = version
            package["description"] = description
            package["repository"] = "https://github.com/xuckless/parallax"
            package["readme"] = "README.md"
            if (license != "") package["license"] = license
        }
        function flush(   i, line, key, dep, pin, name) {
            # The package this table depends on: its `package`, else the last key of a dep table header.
            dep = ""
            if (lines[1] ~ /dependencies\.[A-Za-z0-9_-]+\]$/) {
                dep = lines[1]
                sub(/.*dependencies\./, "", dep)
                sub(/\]$/, "", dep)
            }
            for (i = 2; i <= n; i++) if (lines[i] ~ /^package = "/) {
                dep = lines[i]
                gsub(/^package = "|"$/, "", dep)
            }
            # The fork crate and version this table pins its dep to; none when it is no dep on a fork crate.
            pin = ""
            name = ""
            if (dep in gpui_fork) { pin = gpui_version; name = gpui_fork[dep] }
            else if (dep ~ /^parallax-accesskit-[a-z-]+$/) {
                if (!(dep in accesskit)) { print "no AccessKit fork crate " dep > "/dev/stderr"; exit 1 }
                pin = accesskit[dep]
                name = dep
            }
            for (i = 1; i <= n; i++) {
                line = lines[i]
                key = line
                sub(/ = .*/, "", key)
                # The pin and package lines of a fork dep table are rewritten, whatever a patch hunk names there.
                if (pin != "" && line ~ /^package = /) continue
                if (table == "[package]" && key in package) line = key " = \"" package[key] "\""
                else if (pin != "" && line ~ /^version = "=[^"]*"$/) line = "version = \"=" pin "\""
                print line
                if (i == 1 && pin != "") print "package = \"" name "\"\npath = \"../" name "\""
            }
            n = 0
        }
        /^\[/ { flush(); table = $0 }
        { lines[++n] = $0 }
        END { flush() }
    ' "$src" > "$dest"
    [[ $(grep -c "^version = \"$crate_version\"$" "$dest") == 1 ]] || die "$fork/Cargo.toml: package version not set"
    [[ -z $license || $(grep -c "^license = \"$license\"$" "$dest") == 1 ]] || die "$fork/Cargo.toml: licence not set"
}

# Patch list for a README: file name and first header line of each patch in directory $1.
shopt -s nullglob
patch_list() {
    local list patch
    list="$(for patch in "$1"/*.patch; do printf -- '- `%s`: %s\n' "$(basename "$patch")" "$(head -n1 "$patch")"; done)"
    echo "${list:-(none)}"
}
gpui_patches="$(patch_list patches)"
accesskit_patches="$(patch_list third_party/accesskit/patches)"

rm -rf "$out"
mkdir -p "$out"
members=()
for dir in "$in"/*/; do
    crate="$(basename "$dir")"
    fork="$(fork_name "$crate")"
    dest="$out/$fork"
    cp -a "$dir" "$dest"
    # Packaging leftovers of the vendored package (and the .git a patch session leaves); cargo regenerates them.
    rm -rf "$dest/.cargo-checksum.json" "$dest/Cargo.toml.orig" "$dest/Cargo.lock" "$dest/.git"
    [[ -f $dest/LICENSE-APACHE ]] || die "$crate has no LICENSE-APACHE"
    # Its directory in zed-industries/gpui, from UPSTREAM's crate list.
    gpui_dir="$(awk -v crate="$crate" '$1 == crate && $3 ~ /^crates\// { print $3 }' upstream/UPSTREAM)"
    [[ -n $gpui_dir ]] || die "$crate is not in upstream/UPSTREAM's crate list"
    # The rows of `ported` this crate is in: its licence terms, licence files and README credits.
    terms="" credits=""
    for row in "${ported[@]}"; do
        IFS='|' read -r crates term licence_file credit <<<"$row"
        [[ " $crates " == *" $crate "* ]] || continue
        # A term two sources share (Flutter's and Chromium's BSD-3-Clause) is named once.
        [[ -z $term || $terms == *" AND $term"* ]] || terms+=" AND $term"
        [[ -z $licence_file ]] || cp "${licence_file%%:*}" "$dest/${licence_file##*:}"
        credits+=$'\n'"$credit"
    done
    license="${terms:+Apache-2.0$terms}"

    rewrite_manifest "$dir/Cargo.toml" "$dest/Cargo.toml" "$fork" "$version" "$license" \
        "Parallax's build of GPUI's $crate: zed-industries/gpui $upstream_version (${gpui_rev:0:7}) + Parallax patches"

    # A pin still naming the vendored version is a dep on an upstream crate the rewrite missed.
    leftover="$(grep -nF "\"=$upstream_version\"" "$dest/Cargo.toml" || true)"
    [[ -z $leftover ]] || die "$fork/Cargo.toml still pins upstream's $upstream_version:
$leftover"

    cat > "$dest/README.md" <<README
# $fork

Parallax's build of GPUI's \`$crate\` crate, published so [Parallax](https://github.com/xuckless/parallax) crates
can ship its patches. The code is upstream \`$crate\` ($upstream_version) from \`$gpui_dir\` of
[zed-industries/gpui@${gpui_rev:0:7}](https://github.com/zed-industries/gpui/tree/$gpui_rev), plus these Parallax
patches:

$gpui_patches

The library name is upstream's, so code uses it unchanged. Version $version: the upstream version, then the patch
revision ([version scheme](https://github.com/xuckless/parallax/blob/main/docs/gpui-fork-versions.md)). Generated by [fork-crates.sh](https://github.com/xuckless/parallax/blob/main/scripts/fork-crates.sh).

GPUI is by Zed Industries, Apache-2.0 (see LICENSE-APACHE). Parallax is not affiliated with or endorsed by Zed Industries.$credits
README
    members+=("$fork")
done
[[ ${#members[@]} -gt 0 ]] || die "no crates in $in"

# The AccessKit adapters GPUI's desktop backends use, with our hooks (docs/accesskit-fork-crates.md). They
# keep AccessKit's licence (MIT OR Apache-2.0) and ship its licence files.
while read -r crate vendored; do
    dir="$accesskit_in/$crate"
    [[ -d $dir ]] || die "$crate is in third_party/accesskit/upstream/UPSTREAM but not vendored"
    fork="$(accesskit_fork_name "$crate")"
    crate_version="$(fork_accesskit_version "$vendored")"
    dest="$out/$fork"
    cp -a "$dir" "$dest"
    # Packaging leftovers of the crates.io tarball (and the .git a patch session leaves); cargo regenerates them.
    rm -rf "$dest/.cargo_vcs_info.json" "$dest/Cargo.toml.orig" "$dest/Cargo.lock" "$dest/.git"
    for licence_file in "${accesskit_licences[@]}"; do cp "${licence_file%%:*}" "$dest/${licence_file##*:}"; done
    grep -q '^license = "MIT OR Apache-2.0"$' "$dir/Cargo.toml" || die "$crate's licence is no longer MIT OR Apache-2.0"
    rewrite_manifest "$dir/Cargo.toml" "$dest/Cargo.toml" "$fork" "$crate_version" "" \
        "Parallax's build of AccessKit's $crate $vendored, with Parallax's hooks for GPUI"

    cat > "$dest/README.md" <<README
# $fork

Parallax's build of [AccessKit](https://github.com/AccessKit/accesskit)'s \`$crate\` crate, published so
[Parallax](https://github.com/xuckless/parallax)'s GPUI fork (\`parallax-gpui*\`) can use the hooks it needs (native
views in the accessibility tree, and fixes AccessKit does not have yet). The code is \`$crate\`
$vendored from crates.io, plus these Parallax patches:

$accesskit_patches

The library name is upstream's, so code uses it unchanged. Version $crate_version: AccessKit's version, then the
\`parallax-gpui\` version it is built with ([AccessKit fork crates](https://github.com/xuckless/parallax/blob/main/docs/accesskit-fork-crates.md)).
Generated by [fork-crates.sh](https://github.com/xuckless/parallax/blob/main/scripts/fork-crates.sh).

AccessKit is by The AccessKit Authors, under the MIT License or the Apache License 2.0, at your option (see
LICENSE-MIT, LICENSE-APACHE); Parallax's patches are under the same terms. Parts are derived from Chromium (Copyright
The Chromium Authors), under the BSD 3-Clause License (see LICENSE.chromium). Parallax is not affiliated with or
endorsed by the AccessKit project.
README
    members+=("$fork")
done <<<"$accesskit_crates"

# Every fork crate a manifest depends on (optional ones too) must be one we build, or its publish cannot resolve.
missing="$(sed -n -E 's/^package = "(parallax-(gpui|accesskit)[a-z0-9-]*)"$/\1/p' "$out"/*/Cargo.toml | sort -u \
    | comm -23 - <(printf '%s\n' "${members[@]}" | sort))"
[[ -z $missing ]] || die "these are depended on but not vendored (add a 'forks' row for its upstream crate, or a crate to
third_party/accesskit/upstream/):
$missing"

# The fork crates as one workspace, so `cargo package --workspace` verifies each crate against the just-packaged
# others before any is on crates.io. resolver 2, as upstream's manifests.
{
    printf '# Generated by scripts/fork-crates.sh. Never edit.\n[workspace]\nresolver = "2"\nmembers = [\n'
    printf '    "%s",\n' "${members[@]}"
    printf ']\n'
} > "$out/Cargo.toml"
echo "built $out: ${#members[@]} crates at $version"
