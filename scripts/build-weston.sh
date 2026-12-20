#!/usr/bin/env bash
# Builds Weston with its headless backend, kiosk shell, Xwayland module, screenshooter and the test plugin
# (`test-plugin.so`, the `weston_test` global Weston's own test suite injects input with), for record-traces.sh's
# wayland and x11 harnesses (docs/traces-desktop.md). Distributions never package the test plugin ("weston-test.so
# should never be installed", weston-test.xml), so it is built from Weston's source, pinned below, into
# target/weston/ (nothing is installed). Prints the build directory, which `meson devenv -C` runs Weston from.
#
# Usage: scripts/build-weston.sh
# Needs: git, meson, ninja and Weston's build dependencies (CI's linux-touch job lists them: .github/workflows/ci.yml).
# Checks them first and names what is missing, with its Fedora and Debian package.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
# Weston 14.0.2: needs wayland 1.22 (Ubuntu 24.04) or later. Bump both lines together.
tag=14.0.2
commit=015b3b4d4c05da44a22349ea6e651d1a8f678c59
# Applied in order to the plugin (each patch's header says why). The checkout and build are named after them, so a
# changed or added patch builds afresh rather than reusing a cached plugin. To add one, add it here.
patches=(weston-test-standalone.patch weston-test-pointer-frame.patch)
stamp=$(cd "$repo/scripts" && cat "${patches[@]}" | sha256sum | cut -c1-12)
dir=$repo/target/weston
src=$dir/src-$tag-$stamp
out=$dir/build-$tag-$stamp

# Build dependencies: pkg-config name, Fedora package, Debian package. To need another: a row.
libraries=(
  "wayland-server wayland-devel libwayland-dev"
  "wayland-protocols wayland-protocols-devel wayland-protocols"
  "pixman-1 pixman-devel libpixman-1-dev"
  "libinput libinput-devel libinput-dev"
  "libevdev libevdev-devel libevdev-dev"
  "libdrm libdrm-devel libdrm-dev"
  "libudev systemd-devel libudev-dev"
  "xkbcommon libxkbcommon-devel libxkbcommon-dev"
  "cairo cairo-devel libcairo2-dev"
  "libpng libpng-devel libpng-dev"
  "xcb libxcb-devel libxcb1-dev"
  "xcb-composite libxcb-devel libxcb-composite0-dev"
  "xcb-shape libxcb-devel libxcb-shape0-dev"
  "xcb-xfixes libxcb-devel libxcb-xfixes0-dev"
  "xcb-cursor xcb-util-cursor-devel libxcb-cursor-dev"
  "xcursor libXcursor-devel libxcursor-dev"
)
# Programs: command, Fedora package, Debian package.
programs=("git git git" "meson meson meson" "ninja ninja-build ninja-build" "pkg-config pkgconf-pkg-config pkg-config")
missing=()
for row in "${programs[@]}"; do
  read -r name fedora debian <<<"$row"
  command -v "$name" >/dev/null || missing+=("$name: dnf install $fedora / apt install $debian")
done
if command -v pkg-config >/dev/null; then
  for row in "${libraries[@]}"; do
    read -r name fedora debian <<<"$row"
    pkg-config --exists "$name" || missing+=("$name: dnf install $fedora / apt install $debian")
  done
fi
if ((${#missing[@]})); then
  echo "build-weston: missing build dependencies (pkg-config or program name: Fedora / Debian package):" >&2
  printf '  %s\n' "${missing[@]}" >&2
  exit 1
fi

# Clone unless $src is already that commit's own checkout. A cache (CI's rust-cache keeps target/) can restore part
# of it, or none of its .git, so git would answer for the enclosing repository: start again then.
if [[ $(git -C "$src" rev-parse --show-toplevel HEAD 2>/dev/null) != "$src"$'\n'"$commit" ]]; then
  rm -rf "$src" "$out"
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" https://gitlab.freedesktop.org/wayland/weston.git "$src"
  for patch in "${patches[@]}"; do git -C "$src" apply "$repo/scripts/$patch"; done
fi
[[ $(git -C "$src" rev-parse HEAD) == "$commit" ]] || { echo "build-weston: $tag is not $commit" >&2; exit 1; }

# Everything off but what the harness runs: headless backend, pixman renderer, kiosk shell (toplevels fill the
# output, so window px are output px), Xwayland, the screenshooter and the tests (for the plugin).
if [[ ! -f $out/build.ninja ]]; then
  meson setup "$out" "$src" --buildtype=release -Dbackend-default=headless \
    -Dbackend-drm=false -Dbackend-drm-screencast-vaapi=false -Dbackend-pipewire=false -Dbackend-rdp=false \
    -Dscreenshare=false -Dbackend-vnc=false -Dbackend-wayland=false -Dbackend-x11=false -Drenderer-gl=false \
    -Dsystemd=false -Dremoting=false -Dpipewire=false -Dshell-desktop=false -Dshell-fullscreen=false \
    -Dshell-ivi=false -Dshell-kiosk=true -Dxwayland=true -Dcolor-management-lcms=false -Dimage-jpeg=false \
    -Dimage-webp=false -Dtools=[] -Ddemo-clients=false -Dsimple-clients=[] -Dwcap-decode=false -Dtests=true \
    -Dtest-junit-xml=false -Ddoc=false >/dev/null
fi
ninja -C "$out" frontend/weston kiosk-shell/kiosk-shell.so libweston/backend-headless/headless-backend.so \
  xwayland/xwayland.so tests/test-plugin.so clients/weston-screenshooter >/dev/null
echo "$out"
