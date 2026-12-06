#!/usr/bin/env bash
# Spec 1700 (FR-005, FR-015): scan time, one binary against another.
#
#   FLAGS="--file-inventory full" timing.sh <binary A> <binary B> <runs> <tree> [<tree> ...]
#
# Runs A and B in alternation <runs> times on each tree, with $FLAGS added
# to each scan, and prints the minimum, median and maximum wall-clock
# seconds of each. A single run is not a measurement: use at least 5.
#
#   timing.sh --synthetic-tar <dir> <count>
#
# Writes <dir>/waybill-fixture-many.tar holding <count> distinct shell
# scripts in 50 directories: a tree where the descent and the member's
# file tier are nearly all of the scan.
set -euo pipefail

#   timing.sh --synthetic-dir <dir> <count>
#
# Writes <count> distinct shell scripts and <count> text files in 50
# directories under <dir>: a tree where the file tier's walk is nearly all
# of the scan. (No cached corpus checkout was suitable: the largest, 6,479
# files, gives the file tier 226 files, its `node_modules/` being excluded.)
if [ "${1:-}" = "--synthetic-dir" ]; then
  dir=$2; count=$3
  for i in $(seq 1 "$count"); do
    d="$dir/d$((i % 50))"; mkdir -p "$d"
    printf '#!/bin/sh\necho waybill-fixture-%s\n' "$i" > "$d/waybill-fixture-run-$i"
    printf 'waybill-fixture %s\n' "$i" > "$d/waybill-fixture-note-$i.txt"
  done
  exit 0
fi

if [ "${1:-}" = "--synthetic-tar" ]; then
  dir=$2; count=$3
  stage=$(mktemp -d)
  for i in $(seq 1 "$count"); do
    d="$stage/d$((i % 50))"; mkdir -p "$d"
    printf '#!/bin/sh\necho waybill-fixture-%s\n' "$i" > "$d/waybill-fixture-run-$i"
  done
  mkdir -p "$dir"
  (cd "$stage" && tar -cf "$dir/waybill-fixture-many.tar" .)
  rm -rf "$stage"
  exit 0
fi

a=$1; b=$2; runs=$3; shift 3
read -r -a flags <<< "${FLAGS:-}"
one() { # <binary> <tree>
  local out; out=$(mktemp -d)
  local start end
  start=$(python3 -I -B -c 'import time; print(time.time())')
  HOME="$out" "$1" --offline sbom scan --path "$2" --no-deep-hash \
    --root-name waybill-fixture-root --root-version 1 \
    --output "cyclonedx-json=$out/o.json" "${flags[@]}" >/dev/null 2>&1
  end=$(python3 -I -B -c 'import time; print(time.time())')
  rm -rf "$out"
  python3 -I -B -c "print(f'{$end - $start:.3f}')"
}
stats() { python3 -I -B -c 'import sys,statistics as s; v=sorted(float(x) for x in sys.argv[1:]); print(f"min {v[0]:.3f}  median {s.median(v):.3f}  max {v[-1]:.3f}  n={len(v)}")' "$@"; }
for tree in "$@"; do
  ta=(); tb=()
  one "$a" "$tree" >/dev/null   # warm the file cache once, not counted
  for _ in $(seq 1 "$runs"); do
    ta+=("$(one "$a" "$tree")")
    tb+=("$(one "$b" "$tree")")
  done
  echo "tree: $(basename "$tree")  flags: ${FLAGS:-none}"
  echo "  A: $(stats "${ta[@]}")"
  echo "  B: $(stats "${tb[@]}")"
done
