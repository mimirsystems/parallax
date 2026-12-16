#!/usr/bin/env bash
# Builds the GitHub Pages site into <site dir> (docs/site.md, docs/docs-site.md): docs-gen writes the static
# homepage, docs/, llms.txt, llms-full.txt and skill.md; guide-demos is built for the web (`cargo parallax build web`)
# and its pkg/ copied to docs/pkg/, where the pages load it.
# --gallery adds the local-only pages (never deployed, docs/site.md): the bundle gets the gallery feature (the 3D
# viewport), and "Meet the looks" (site/web/looks.*) and its looks.json join the site. scripts/gallery-preview.sh
# builds and serves that.
# Usage: scripts/docs-site.sh <site dir> [--release] [--site-url <url>] [--gallery]
# Needs: build/ (scripts/apply-patches.sh), cargo-parallax and wasm-bindgen-cli on PATH (docs/cli-web.md).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
site="${1:?usage: scripts/docs-site.sh <site dir> [--release] [--site-url <url>] [--gallery]}"
shift
release=()
site_url="https://parallaxrs.dev/"
gallery=0
while (($#)); do
  case "$1" in
    --release) release=(--release) ;;
    --site-url) site_url="${2:?--site-url takes a URL}"; shift ;;
    --gallery) gallery=1 ;;
    *) echo "docs-site.sh: unknown argument $1" >&2; exit 2 ;;
  esac
  shift
done
mkdir -p "$site"
site="$(cd "$site" && pwd)"

cd "$root"
rm -rf "$site/docs"
cargo run -p docs-gen -- --guide guide --skill skills/parallax/SKILL.md --out "$site" --site-url "$site_url"
target="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
if ((gallery)); then
  # cargo parallax build web takes no features, so its two steps (cargo build --lib, wasm-bindgen) run here.
  cargo build -p guide-demos --lib --features gallery --target wasm32-unknown-unknown "${release[@]}"
  profile=debug
  ((${#release[@]})) && profile=release
  wasm-bindgen --target web --no-typescript --out-name guide_demos --out-dir "$site/docs/pkg" \
    "$target/wasm32-unknown-unknown/$profile/guide_demos.wasm"
  cp site/web/looks.html site/web/looks.js site/web/looks.css "$site/"
  cargo run -q -p guide-demos --example look_tokens > "$site/looks.json"
else
  (cd guide/demos && cargo parallax build web "${release[@]}")
  cp -r "$target/parallax/web/guide-demos/pkg" "$site/docs/pkg"
fi
# The homepage: the owner's design (site/home, Vite + Preact), built as is over docs-gen's files.
(cd site/home && { [ -d node_modules ] || npm ci --no-audit --no-fund; } && npm run build)
cp -r site/home/dist/. "$site/"
echo "docs-site: $site/docs"
