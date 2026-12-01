#!/usr/bin/env bash
# Spec 1677 (T002; copied from spec 1673's probe): reduce each 4.4.5 build tree from run.sh into a committed
# fixture, with spec 1653's reduce.py (called by path, not copied).
# Usage: reduce.sh <run.sh output dir> [cmake key, default pip4.4]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
out=${1:?run.sh output dir}; k=${2:-pip4.4}
reduce=$repo/specs/1653-cmake-build-tree/measurements/probe/reduce.py
fx=$repo/waybill-cli/tests/fixtures/cmake_build_tree
# FX overrides the destination (T009 reduces the 3.31.6 trees into the scratchpad).
fx=${FX:-$fx}
for cfg in ${CONFIGS:-fc-wrapper-same fc-wrapper-split ep-case-same ep-case-split}; do
  dest=c1677-$cfg
  python3 -I -B "$reduce" "$out" "$k-$cfg" "$fx/$dest" "$cfg" "$here/project"
done
