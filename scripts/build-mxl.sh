#!/usr/bin/env bash
# Build libmxl at a pinned commit and install it to a prefix.
# Usage: scripts/build-mxl.sh [PREFIX]   (default /opt/mxl)
#
# What it does (checked on Ubuntu 24.04, x86_64):
#  1. fetches exactly the pinned MXL commit;
#  2. installs the C++ dependencies of libmxl itself (stduuid, spdlog, fmt, picojson) with vcpkg, at the versions of the
#     `vcpkg.json` of that MXL commit. Not installed: catch2, cli11, ada-url, pcapplusplus (tests and tools, not built here);
#  3. builds only the shared library (no tests, no tools, no docs) and installs it to PREFIX/lib and PREFIX/include.
# The stock vcpkg port of libuuid downloads from sourceforge.net, which is often not reachable. The overlay port in
# scripts/vcpkg-overlay uses the system libuuid instead (apt package uuid-dev).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MXL_REPO="${MXL_REPO:-https://github.com/dmf-mxl/mxl.git}"
MXL_REVISION="${MXL_REVISION:-218ddaa0a08c12ffe75fc475ae65aa3d9eef16d7}"
VCPKG_REPO="${VCPKG_REPO:-https://github.com/microsoft/vcpkg.git}"
# Only the version database of vcpkg is taken from here; the versions of the packages come from the MXL manifest.
VCPKG_REVISION="${VCPKG_REVISION:-8e3f3fc6a0705eb7777a9cad1260ca1daf317370}"
case "$(uname -m)" in
  aarch64|arm64) TRIPLET="${VCPKG_TRIPLET:-arm64-linux}" ;;
  *) TRIPLET="${VCPKG_TRIPLET:-x64-linux}" ;;
esac
PREFIX="${1:-/opt/mxl}"
WORK="${MXL_WORKDIR:-$(mktemp -d)}"
JOBS="${JOBS:-$(nproc)}"

SUDO=""
if [ "$(id -u)" != 0 ] && command -v sudo >/dev/null 2>&1; then SUDO="sudo"; fi
if command -v apt-get >/dev/null 2>&1; then
  $SUDO apt-get update
  $SUDO apt-get install -y --no-install-recommends \
    build-essential cmake ninja-build git pkg-config curl zip unzip tar ca-certificates python3 uuid-dev
fi

mkdir -p "$WORK"

# 1. Fetch exactly the pinned commit, never a branch.
if [ ! -d "$WORK/mxl/.git" ]; then
  git init "$WORK/mxl"
  git -C "$WORK/mxl" remote add origin "$MXL_REPO"
fi
git -C "$WORK/mxl" fetch --depth 1 origin "$MXL_REVISION"
git -C "$WORK/mxl" checkout --detach FETCH_HEAD
test "$(git -C "$WORK/mxl" rev-parse HEAD)" = "$MXL_REVISION"

# 2. vcpkg (full clone: the baseline of the manifest is looked up in the git history).
if [ ! -d "$WORK/vcpkg/.git" ]; then
  git clone --quiet "$VCPKG_REPO" "$WORK/vcpkg"
fi
git -C "$WORK/vcpkg" checkout --quiet "$VCPKG_REVISION"
"$WORK/vcpkg/bootstrap-vcpkg.sh" -disableMetrics

# The manifest of MXL without the packages that only tests and tools need.
mkdir -p "$WORK/manifest"
python3 - "$WORK/mxl/vcpkg.json" "$WORK/manifest/vcpkg.json" <<'PY'
import json, sys
src, dst = sys.argv[1:3]
m = json.load(open(src))
keep = {"stduuid", "spdlog", "fmt", "picojson"}
m["dependencies"] = [d for d in m["dependencies"] if (d["name"] if isinstance(d, dict) else d) in keep]
json.dump(m, open(dst, "w"), indent=2)
PY
VCPKG_ROOT="$WORK/vcpkg" "$WORK/vcpkg/vcpkg" install \
  --x-manifest-root="$WORK/manifest" \
  --x-install-root="$WORK/vcpkg_installed" \
  --triplet="$TRIPLET" \
  --overlay-ports="$SCRIPT_DIR/vcpkg-overlay"

# 3. Configure, build, install the shared library only.
cmake -S "$WORK/mxl" -B "$WORK/build" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_INSTALL_LIBDIR=lib \
  -DCMAKE_PREFIX_PATH="$WORK/vcpkg_installed/$TRIPLET" \
  -DBUILD_TESTS=OFF -DBUILD_TOOLS=OFF -DBUILD_UTILS=OFF -DBUILD_DOCS=OFF
cmake --build "$WORK/build" --parallel "$JOBS"
$SUDO cmake --install "$WORK/build"

test -e "$PREFIX/lib/libmxl.so"
echo "libmxl $MXL_REVISION installed to $PREFIX (lib/libmxl.so, include/mxl/)"
