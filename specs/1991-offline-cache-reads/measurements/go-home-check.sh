#!/usr/bin/env bash
# Spec 1991 (T018, quickstart US3): scan Go trees with an empty HOME and
# XDG_CONFIG_HOME, with the base and the head binary, offline and online;
# report what each left under them, and compare the documents.
# Usage: go-home-check.sh BASE HEAD OUT TREE...
set -u
BASE=$1; HEAD=$2; OUT=$3; shift 3
M=$(cd "$(dirname "$0")" && pwd)
rm -rf "${OUT:?}"; mkdir -p "$OUT"
for tree in "$@"; do
  n=$(basename "$(dirname "$tree")")-$(basename "$tree")
  for mode in offline online; do
    for b in base head; do
      d=$OUT/$n-$mode-$b; mkdir -p $d/home $d/config
      bin=$BASE; [ $b = head ] && bin=$HEAD
      off=(); [ $mode = offline ] && off=(--offline)
      env HOME=$d/home XDG_CONFIG_HOME=$d/config WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z \
        "$bin" "${off[@]}" sbom scan --path "$tree" --no-deep-hash --no-deps-dev --no-clearly-defined \
        --output $d/o.cdx.json > /dev/null 2> $d/err || echo "$n $mode $b: exit $?" >&2
      echo "$n $mode $b: HOME files=$(find $d/home $d/config -type f | wc -l | tr -d ' ') go-build=$(find $d/home $d/config -path '*go-build*' -type f | wc -l | tr -d ' ') telemetry=$(find $d/home $d/config -path '*telemetry*' -type f | wc -l | tr -d ' ')"
    done
    echo "$n $mode: base vs head document: $(python3 -I -B $M/check.py --pair $OUT/$n-$mode-base/o.cdx.json $OUT/$n-$mode-head/o.cdx.json | head -n1 | cut -d' ' -f1)"
  done
done
