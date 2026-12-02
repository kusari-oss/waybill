#!/usr/bin/env bash
# Spec 1680 (T002): capture real CMake build trees for the US1 fixtures.
# Copied from spec 1673's probe (specs/1673-cmake-compile-edge-findings/measurements/probe/run.sh).
# Usage: run.sh <output-dir>
# Needs Docker. The container fetches apt and PyPI packages; the builds use
# only local sources (see inner.sh). Same pinned image as spec 1653's probe.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?output dir}
mkdir -p "$out"
image=debian@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
docker pull -q "$image" >/dev/null
echo "$image" > "$out/image.txt"
docker run --rm -e CONFIGS="${CONFIGS:-}" -v "$here:/probe:ro" -v "$(cd "$out" && pwd):/out" "$image" bash -c '
  set -euo pipefail
  apt-get update -qq >/dev/null
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
    ninja-build gcc libc6-dev git ca-certificates python3-venv >/dev/null
  python3 -m venv /opt/cm331 && /opt/cm331/bin/pip install -q cmake==3.31.6
  python3 -m venv /opt/cm44  && /opt/cm44/bin/pip install -q cmake==4.4.5
  bash /probe/inner.sh
'
