#!/usr/bin/env bash
# Spec 1680 (copied from spec 1673's probe): materialise one committed fixture (as the test harness does) and
# scan it twice, for the verdict records:
#   <work>/scan      with --cmake-build-tree
#   <work>/baseline  the same, with compile_commands*.json and the file-API
#                    reply removed, so analyze.py can tell compile edges apart.
# Usage: scan-fixture.sh <waybill binary> <fixture name> <work dir>
set -euo pipefail
bin=${1:?binary}; name=${2:?fixture}; work=${3:?work dir}
repo=$(cd "$(dirname "$0")/../../../.." && pwd)
fx=$repo/waybill-cli/tests/fixtures/cmake_build_tree/$name
rm -rf "$work"; mkdir -p "$work"
work=$(cd "$work" && pwd -P)
src=$work/tree build=$work/build deps=$work/deps prefix=$work/prefix
mkdir -p "$deps" "$prefix"
cp -R "$fx/source" "$src"; cp -R "$fx/build" "$build"
find "$src" "$build" -name .fixture-keep -delete
grep -rlI '@\(SRC\|BUILD\|DEPS\|PREFIX\)@' "$src" "$build" | while read -r f; do
  sed -i.bak -e "s#@SRC@#$src#g" -e "s#@BUILD@#$build#g" -e "s#@DEPS@#$deps#g" -e "s#@PREFIX@#$prefix#g" "$f" && rm "$f.bak"
done
git -C "$src" init -q && git -C "$src" add -A && git -C "$src" -c user.email=p@example.invalid -c user.name=p commit -qm fixture
scan() { # out dir, build dir
  mkdir -p "$1"
  WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z NO_COLOR=1 RUST_LOG=warn \
  "$bin" --offline sbom scan --path "$src" --no-deep-hash \
    --root-name waybill-fixture-root --root-version 1 \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$1/o.cdx.json" --output "spdx-2.3-json=$1/o.spdx.json" \
    --output "spdx-3-json=$1/o.spdx3.json" --cmake-build-tree "$2" > "$1/log.txt" 2>&1
}
scan "$work/scan" "$build"
cp -R "$build" "$work/build-nocompile"
find "$work/build-nocompile" -name 'compile_commands*.json' -delete
rm -rf "$work/build-nocompile/.cmake/api/v1/reply"
scan "$work/baseline" "$work/build-nocompile"
echo "$work"
