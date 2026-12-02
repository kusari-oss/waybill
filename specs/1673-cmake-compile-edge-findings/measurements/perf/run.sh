#!/usr/bin/env bash
# Spec 1673 US4 (T017): generate a tree and configure it (no build) with CMake
# 4.4.5 from a PyPI venv, writing compile_commands.json and a file-API reply.
# Usage: run.sh <work dir> <targets> <units/target> <packages> <includes/unit>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
w=${1:?work dir}; shift
mkdir -p "$w"; w=$(cd "$w" && pwd -P)
[[ -x "$w/venv/bin/cmake" ]] || { python3 -m venv "$w/venv" && "$w/venv/bin/pip" install --quiet cmake==4.4.5; }
python3 -I -B "$here/generate.py" "$w" "$@"
rm -rf "$w/build"; mkdir -p "$w/build/.cmake/api/v1/query"
touch "$w/build/.cmake/api/v1/query/codemodel-v2" "$w/build/.cmake/api/v1/query/cache-v2"
"$w/venv/bin/cmake" --version | head -1
"$w/venv/bin/cmake" -S "$w/src" -B "$w/build" -G "Unix Makefiles" > "$w/configure.log"
echo "configured: $w/build"
