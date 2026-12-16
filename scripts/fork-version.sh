#!/usr/bin/env bash
# The one fork-version rule (fork_forms below): parallax-gpui* crates are <GPUI release>-parallax.<revision>, or
# <next GPUI patch>-parallax.0.gpui.<YYYYMMDD>.<revision>.g<short rev> for a snapshot of GPUI's main, so a snapshot
# sorts below the fork of the release after it. The GPUI version comes from upstream/UPSTREAM, the revision from
# patches/FORK_REVISION; scripts/fork-version-order.py checks the order. See docs/gpui-fork-versions.md.
# Usage: scripts/fork-version.sh          print the fork version
#        scripts/fork-version.sh bump     revision + 1 (patches changed between syncs)
#        scripts/fork-version.sh reset    revision 1 (new upstream version; sync-upstream.sh runs it)
# bump and reset rewrite the revision, the content hash (both in patches/FORK_REVISION) and the parallax-gpui* =pins
# in Cargo.toml together.
# Sourced (fork-crates.sh, sync-upstream.sh), it only defines the functions below.
set -euo pipefail

fork_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

fork_die() { echo "fork-version: $*" >&2; exit 1; }

fork_upstream_version() {
    local version
    version="$(sed -n 's/^GPUI version: *\([^ ]*\)$/\1/p' "$fork_root/upstream/UPSTREAM")"
    [[ -n $version ]] || fork_die "no GPUI version in upstream/UPSTREAM"
    echo "$version"
}

fork_revision() {
    local revision
    revision="$(sed -n 's/^revision = \([0-9]*\)$/\1/p' "$fork_root/patches/FORK_REVISION")"
    [[ $revision =~ ^[1-9][0-9]*$ ]] || fork_die "patches/FORK_REVISION needs a line 'revision = <positive integer>'"
    echo "$revision"
}

# Upstream version form -> fork version, one sed row each (REV: the revision). To add a form, add a row here and a
# row to fork-version-order.py's table; an upstream version no row matches fails.
fork_forms=(
    's/^([0-9]+\.[0-9]+\.[0-9]+)$/\1-parallax.REV/p'                                             # GPUI release
    's/^([0-9]+\.[0-9]+\.[0-9]+)-gpui\.([0-9]{8})\.(g[0-9a-f]{7,})$/\1-parallax.0.gpui.\2.REV.\3/p' # main snapshot
)

fork_version() {
    local upstream revision row version
    upstream="$(fork_upstream_version)"
    revision="$(fork_revision)"
    for row in "${fork_forms[@]}"; do
        version="$(sed -n -E "${row//REV/$revision}" <<< "$upstream")"
        [[ -z $version ]] || { echo "$version"; return; }
    done
    fork_die "upstream/UPSTREAM's GPUI version '$upstream' matches no form in fork_forms"
}

# The AccessKit fork crates (parallax-accesskit-*, docs/accesskit-fork-crates.md) are published with the GPUI fork
# and share its revision: <AccessKit version>-parallax.gpui.<the parallax-gpui version, "-parallax." made ".">, e.g.
# 0.26.3-parallax.gpui.0.3.15.2 for parallax-gpui 0.3.15-parallax.2. Unique because the GPUI fork version is.
fork_accesskit_version() {
    local gpui
    gpui="$(fork_version)"
    echo "$1-parallax.gpui.${gpui/-parallax./.}"
}

# What a fork version is built from: upstream/UPSTREAM, then every patch in sorted order, then the same for the
# AccessKit fork (third_party/accesskit/upstream/UPSTREAM and its patches). A published version must never change
# content, so FORK_REVISION records this hash next to the revision.
fork_content_hash() {
    local patches accesskit_patches
    # patches/gpui/*.manifest.patch (the GPUI twins sync-fork.sh appends) are part of the content too.
    patches="$(cd "$fork_root" && find patches -maxdepth 2 -name '*.patch' | LC_ALL=C sort)"
    accesskit_patches="$(cd "$fork_root" && find third_party/accesskit/patches -maxdepth 1 -name '*.patch' 2> /dev/null \
        | LC_ALL=C sort)"
    (cd "$fork_root" && cat upstream/UPSTREAM $patches third_party/accesskit/upstream/UPSTREAM $accesskit_patches) \
        | sha256sum | cut -d' ' -f1
}

fork_recorded_hash() { sed -n 's/^content = \([0-9a-f]\{64\}\)$/\1/p' "$fork_root/patches/FORK_REVISION"; }

# Fails when an UPSTREAM file or a patch changed since the revision was set.
fork_check() {
    [[ $(fork_recorded_hash) == "$(fork_content_hash)" ]] || fork_die "an UPSTREAM file or a patch changed since \
revision $(fork_revision) was recorded; a published version must not change: run scripts/fork-version.sh bump"
}

# Writes revision $1 and the content hash, and repins every parallax-gpui* row in Cargo.toml to the resulting version.
fork_set_revision() {
    sed -i -E "s/^revision = [0-9]*$/revision = $1/; s/^content = .*$/content = $(fork_content_hash)/" \
        "$fork_root/patches/FORK_REVISION"
    local version
    version="$(fork_version)"
    sed -i -E "/package = \"parallax-gpui/ s/version = \"=[^\"]*\"/version = \"=$version\"/" "$fork_root/Cargo.toml"
    echo "fork version $version (patches/FORK_REVISION, Cargo.toml pins)"
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    case "${1:-}" in
        "") fork_version ;;
        bump) fork_set_revision $(( $(fork_revision) + 1 )) ;;
        reset) fork_set_revision 1 ;;
        *) fork_die "unknown command '$1' (see the usage at the top)" ;;
    esac
fi
