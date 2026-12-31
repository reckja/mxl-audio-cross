#!/usr/bin/env bash
# Build libmxl at a pinned commit and install it to a prefix.
# Usage: scripts/build-mxl.sh [PREFIX]   (default /opt/mxl)
# Written after the aPlay script as far as it can be inferred. Anything not
# known is marked TODO_ and must be checked against the MXL repository.
set -euo pipefail

MXL_REPO="${MXL_REPO:-https://github.com/dmf-mxl/mxl.git}"
MXL_REVISION="${MXL_REVISION:-218ddaa0a08c12ffe75fc475ae65aa3d9eef16d7}"
PREFIX="${1:-/opt/mxl}"
WORK="${MXL_WORKDIR:-$(mktemp -d)}"
JOBS="${JOBS:-$(nproc)}"

# Build tools. TODO_: exact package list (MXL may need more, for example
# for its dependency manager).
if command -v apt-get >/dev/null 2>&1 && [ "$(id -u)" = 0 ]; then
  apt-get update
  apt-get install -y --no-install-recommends \
    build-essential cmake ninja-build git pkg-config curl zip unzip tar ca-certificates
fi

# Fetch exactly the pinned commit, never a branch.
git init "$WORK/mxl"
git -C "$WORK/mxl" remote add origin "$MXL_REPO"
git -C "$WORK/mxl" fetch --depth 1 origin "$MXL_REVISION"
git -C "$WORK/mxl" checkout --detach FETCH_HEAD
test "$(git -C "$WORK/mxl" rev-parse HEAD)" = "$MXL_REVISION"

# Configure, build, install.
# TODO_: toolchain or preset (MXL may use vcpkg; set VCPKG_ROOT or the preset
# name here), and the option that builds only the shared library.
cmake -S "$WORK/mxl" -B "$WORK/build" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$PREFIX"
cmake --build "$WORK/build" --parallel "$JOBS"
cmake --install "$WORK/build"

# TODO_: confirm the installed layout (expected: $PREFIX/lib/libmxl*.so and
# $PREFIX/include/mxl/*.h).
echo "libmxl $MXL_REVISION installed to $PREFIX"
