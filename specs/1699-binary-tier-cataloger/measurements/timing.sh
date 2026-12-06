#!/usr/bin/env bash
# Spec 1699 (FR-004, FR-013): scan time, one binary against another.
#
#   timing.sh <binary A> <binary B> <runs> <tree> [<tree> ...]
#
# Runs A and B in alternation <runs> times on each tree and prints the
# minimum, median and maximum wall-clock seconds of each. A single run is
# not a measurement: use at least 5.
#
#   timing.sh --synthetic <dir> <count>
#
# Writes <count> distinct copies of a system binary under <dir>, for a
# tree where the binary tier is nearly all of the scan.
set -euo pipefail

if [ "${1:-}" = "--synthetic" ]; then
  dir=$2; count=$3; src=$(command -v ls)
  mkdir -p "$dir"
  for i in $(seq 1 "$count"); do
    d="$dir/d$((i % 50))"; mkdir -p "$d"
    cp "$src" "$d/waybill-fixture-bin-$i"
    printf '%s' "$i" >> "$d/waybill-fixture-bin-$i"
  done
  exit 0
fi

a=$1; b=$2; runs=$3; shift 3
one() { # <binary> <tree>
  local out; out=$(mktemp -d)
  local start end
  start=$(python3 -I -B -c 'import time; print(time.time())')
  HOME="$out" "$1" --offline sbom scan --path "$2" --no-deep-hash \
    --root-name waybill-fixture-root --root-version 1 \
    --output "cyclonedx-json=$out/o.json" >/dev/null 2>&1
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
  echo "tree: $(basename "$tree")"
  echo "  A: $(stats "${ta[@]}")"
  echo "  B: $(stats "${tb[@]}")"
done
