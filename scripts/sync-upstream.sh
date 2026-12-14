#!/usr/bin/env bash
# Move upstream/ to a commit of the official GPUI repository (zed-industries/gpui): vendor its crates, rewrite
# upstream/UPSTREAM, reset the fork revision to 1 on a new version (fork-version.sh, which repins Cargo.toml), check
# every patch (listing all that no longer apply), rebuild build/ with apply-patches.sh, regenerate the
# [patch.crates-io] rows from the fork crates it built, then `cargo check --workspace`, then print the sync's verdict:
# `patch` (the fork's API broke nothing: ships in the current line) or `line` (it waits for the next 0.N line), from
# semver-check.sh --fork.
# Usage: scripts/sync-upstream.sh [REV [VERSION]]   REV: a commit, branch or tag of zed-industries/gpui (default main)
#   VERSION defaults to GPUI's own version when REV is its release tag (vX.Y.Z), else to a snapshot after it:
#   <next patch>-gpui.<YYYYMMDD>.g<short REV>, e.g. 0.3.1-gpui.20261209.g322df1c (docs/gpui-fork-versions.md).
# Needs network (github.com, crates.io index). Replaces upstream/ wholesale; review the result with git diff.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

die() { echo "error: $*" >&2; exit 1; }

repo="https://github.com/zed-industries/gpui.git"
ref="${1:-main}"

# A shallow checkout of the one commit, kept in build/ (generated, git-ignored) for reuse.
checkout="build/gpui-vendor"
[[ -d $checkout/.git ]] || { git init -q "$checkout" && git -C "$checkout" remote add origin "$repo"; }
git -C "$checkout" fetch -q --depth 1 --no-tags origin "$ref" || die "cannot fetch $ref from $repo"
git -C "$checkout" checkout -q --detach --force FETCH_HEAD
rev="$(git -C "$checkout" rev-parse HEAD)"
rev_date="$(git -C "$checkout" log -1 --format=%cI HEAD)"

# GPUI's own version at the commit; its release tag points at the commit for a release, else this is a snapshot.
base="$(sed -n '/^\[workspace.package\]/,/^\[/ s/^version = "\(.*\)"$/\1/p' "$checkout/Cargo.toml")"
[[ $base =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "no X.Y.Z [workspace.package] version in GPUI's Cargo.toml"
tagged="$(git ls-remote --tags "$repo" "v$base" "v$base^{}" | awk '{ print $1 }')"
if grep -qx "$rev" <<< "$tagged"; then
    default="$base"
else
    # After the release, before the next; snapshots sort by commit date, `g` keeps the rev from ever being numeric.
    IFS=. read -r major minor patch <<< "$base"
    default="$major.$minor.$((patch + 1))-gpui.$(cut -c1-10 <<< "$rev_date" | tr -d -).g${rev:0:7}"
fi
version="${2:-$default}"
echo "syncing upstream/ to zed-industries/gpui ${rev:0:7} as $version"

# Scratch space lives under build/ (generated, git-ignored) so `git apply --directory` can reach it.
scratch="build/sync-upstream"
trap 'rm -rf "$scratch"' EXIT
rm -rf "$scratch"
mkdir -p "$scratch/stage" "$scratch/upstream"

# Vendoring: GPUI's workspace at the commit, every member at $version (a version crates.io doesn't have, so `cargo
# package` links the members to each other, not to published GPUI), dev-dependencies dropped (their cycles, e.g.
# gpui-macros' dev-dependency on gpui, can't be packaged; the published crates have none either), then packaged:
# each crate's manifest comes out crates.io-normalized, as published GPUI's. README.md: the crates' READMEs link it.
git -C "$checkout" archive HEAD Cargo.toml Cargo.lock LICENSE-APACHE README.md crates | tar -x -C "$scratch/stage"
sed -i -E "/^\[workspace.package\]/,/^\[/ { s/^version = \".*\"$/version = \"$version\"/; s/^publish = false$/publish = true/; }
    /^[a-z0-9_]+ = \{ path = \"crates\// s/version = \"=[^\"]*\"/version = \"=$version\"/" "$scratch/stage/Cargo.toml"
# A git dependency GPUI gives no version can't be packaged: ours is the version crates.io has (`unversioned`: name
# version). Crates GPUI never publishes are left out (`unpublished`).
unversioned=(
    "wasm_thread 0.3.3" # GPUI #397: its fork only silences a start-up warning of the `multithreaded` web feature
)
unpublished=(gpui_visual_tests)
for row in "${unversioned[@]}"; do
    read -r name dep_version <<< "$row"
    sed -i -E "/^$name = \{ git = / { /version = /! s/^$name = \{ /&version = \"$dep_version\", / }" "$scratch/stage/Cargo.toml"
done
for name in "${unpublished[@]}"; do
    rm -rf "$scratch/stage/crates/$name"
    sed -i "/^    \"crates\/$name\",$/d" "$scratch/stage/Cargo.toml"
done
mapfile -t manifests < <(find "$scratch/stage/crates" -name Cargo.toml | LC_ALL=C sort)
for manifest in "${manifests[@]}"; do
    awk '/^\[/ { skip = ($0 ~ /dev-dependencies\]$/) } !skip' "$manifest" > "$manifest.new"
    mv "$manifest.new" "$manifest"
done
echo "packaging (cargo package --workspace)"
(cd "$scratch/stage" && CARGO_TARGET_DIR=target cargo package --workspace --no-verify --allow-dirty --quiet) \
    || die "cargo package failed for GPUI ${rev:0:7}"

# Each .crate unpacked as cargo vendor lays it out (a directory per package name), with a .cargo-checksum.json that
# apply-patches.sh checks, so a hand edit of upstream/ is caught. One entry per line, so a shell can read it.
crate_rows=()
for crate_file in "$scratch"/stage/target/package/*.crate; do
    tar -xzf "$crate_file" -C "$scratch/upstream"
    name="$(basename "$crate_file" ".crate")"
    name="${name%-"$version"}"
    dir="$scratch/upstream/$name"
    mv "$scratch/upstream/$name-$version" "$dir"
    {
        printf '{\n"files": {\n'
        (cd "$dir" && find . -type f ! -name .cargo-checksum.json | sed 's|^\./||' | LC_ALL=C sort | xargs -d '\n' sha256sum) \
            | awk '{ printf "%s\"%s\": \"%s\"", (NR > 1 ? ",\n" : ""), $2, $1 }'
        printf '\n},\n"package": "%s"\n}\n' "$(sha256sum "$crate_file" | cut -d' ' -f1)"
    } > "$dir/.cargo-checksum.json"
    source_dir="$(dirname "$(grep -lx "name = \"$name\"" "${manifests[@]}")")"
    crate_rows+=("$(printf '  %-24s%s  %s' "$name" "$version" "${source_dir#"$scratch/stage/"}")")
done
[[ ${#crate_rows[@]} -gt 0 ]] || die "no crates packaged"

toolchain="$(sed -n 's/^channel = "\(.*\)"$/\1/p' <(git -C "$checkout" show HEAD:rust-toolchain.toml))"

# Crate set changes between versions are printed; the [patch.crates-io] rows are regenerated below to match.
mapfile -t old_crates < <(find upstream -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)
mapfile -t new_crates < <(find "$scratch/upstream" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)
added="$(comm -13 <(printf '%s\n' "${old_crates[@]}") <(printf '%s\n' "${new_crates[@]}"))"
removed="$(comm -23 <(printf '%s\n' "${old_crates[@]}") <(printf '%s\n' "${new_crates[@]}"))"
[[ -z "$added" ]] || printf 'crates added (map each to a fork crate in fork-crates.sh and patch-paths.sh):\n%s\n' "$added"
[[ -z "$removed" ]] || printf 'crates removed:\n%s\n' "$removed"

cat > "$scratch/upstream/UPSTREAM" <<EOF
# Pristine GPUI snapshot. Never hand-edit anything in upstream/; change it only through patches/.

GPUI version:     $version
GPUI commit:      $rev (zed-industries/gpui, ${rev_date%%T*})
GPUI toolchain:   $toolchain (rust-toolchain.toml at that commit)
Vendored on:      $(date +%F)

How: scripts/sync-upstream.sh: GPUI's workspace at the commit above, every member versioned $version and its
dev-dependencies dropped, packaged with \`cargo package --workspace\` and unpacked here unmodified, one directory per
crate as \`cargo vendor\` lays them out (.cargo-checksum.json: the pristine check apply-patches.sh runs). Third-party
deps resolve from crates.io.

Crates (package, version, directory in zed-industries/gpui):
$(printf '%s\n' "${crate_rows[@]}")
EOF

source scripts/fork-version.sh
# An UPSTREAM it cannot read (another format) counts as another version.
old_version="$(fork_upstream_version 2> /dev/null)" || old_version=""
rm -rf upstream
mv "$scratch/upstream" upstream
echo "replaced upstream/"

# A new upstream version starts the fork's patch revision over; re-vendoring the same version keeps it unless the
# content (UPSTREAM, patches) changed, which needs a new revision.
if [[ "$old_version" != "$version" ]]; then
    fork_set_revision 1
elif [[ $(fork_recorded_hash) != "$(fork_content_hash)" ]]; then
    fork_set_revision $(( $(fork_revision) + 1 ))
else
    fork_set_revision "$(fork_revision)"
fi

rustup_channel="$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)"
[[ "$rustup_channel" == "$toolchain" ]] \
    || echo "warning: GPUI uses toolchain $toolchain, rust-toolchain.toml has $rustup_channel (see AGENTS.md)" >&2

# Check every patch in order on a scratch copy, skipping failures so all of them are reported, not just the first.
check="$scratch/check"
mkdir -p "$check"
cp -a upstream/. "$check/"
failed=()
shopt -s nullglob
for patch in patches/*.patch; do
    git apply --directory="$check" "$patch" 2> /dev/null || failed+=("$patch")
done
if [[ ${#failed[@]} -gt 0 ]]; then
    echo "error: these patches no longer apply to GPUI $version (see docs/upstream.md):" >&2
    printf '  %s\n' "${failed[@]}" >&2
    exit 1
fi

scripts/apply-patches.sh

# Regenerate the [patch.crates-io] rows from the fork crates apply-patches.sh just built (fork-crates.sh's naming rule).
mapfile -t forks < <(find build/parallax-gpui -mindepth 1 -maxdepth 1 -type d -name "parallax-gpui*" -printf '%f\n' | sort)
width=0
for fork in "${forks[@]}"; do if (( ${#fork} > width )); then width=${#fork}; fi; done
rows="$(for fork in "${forks[@]}"; do
    printf '%-*s = { path = "build/parallax-gpui/%s" }\n' "$width" "$fork" "$fork"
done)"
awk -v rows="$rows" '
    /^parallax-gpui[a-z0-9-]* *= \{ path = "build\/parallax-gpui\// { next }
    { print }
    /^\[patch\.crates-io\]$/ { print rows }
' Cargo.toml > "$scratch/Cargo.toml"
mv "$scratch/Cargo.toml" Cargo.toml
echo "regenerated the [patch.crates-io] rows"

cargo check --workspace
echo "synced to GPUI $version (zed-industries/gpui $rev)"

# The verdict never fails the sync: without the tools it says how to get one (docs/api-checks.md).
verdict=0
scripts/semver-check.sh --fork || verdict=$?
((verdict < 2)) || echo "warning: no sync verdict: rerun scripts/semver-check.sh --fork once it can run (above)" >&2
