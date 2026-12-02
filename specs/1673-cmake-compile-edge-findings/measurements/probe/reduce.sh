#!/usr/bin/env bash
# Spec 1673 (T003): reduce each 4.4.5 build tree from run.sh into a committed
# fixture, with spec 1653's reduce.py (called by path, not copied).
# Usage: reduce.sh <run.sh output dir> [cmake key, default pip4.4]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
out=${1:?run.sh output dir}; k=${2:-pip4.4}
reduce=$repo/specs/1653-cmake-build-tree/measurements/probe/reduce.py
fx=$repo/waybill-cli/tests/fixtures/cmake_build_tree
for cfg in ${CONFIGS:-paired build-root-prefix staged-subpackage archive-named-ep github-named plain-named}; do
  dest=c1673-$cfg; [[ $cfg == paired ]] && dest=c1673-paired-search
  python3 -I -B "$reduce" "$out" "$k-$cfg" "$fx/$dest" "$cfg" "$here/project"
done
