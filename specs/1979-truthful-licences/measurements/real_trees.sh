#!/usr/bin/env bash
# Spec 1979: scan the measured trees with one binary.
#
#   real_trees.sh <waybill> <out-dir> offline|pair <name>=<dir>...
#
# offline: one offline scan per tree (<name>.off.cdx.json).
# pair:    an offline scan and an online scan with an empty deps.dev cache
#          (a fresh HOME each), for licence_classes.py.
set -euo pipefail
bin=$1 out=$2 mode=$3; shift 3
mkdir -p "$out"
scan() { # name dir online?
  local home; home=$(mktemp -d "$out/home.XXXXXX")
  local flag=--offline; [ "$3" = on ] && flag=
  HOME="$home" "$bin" $flag sbom scan --path "$2" --format cyclonedx-json,spdx-2.3-json \
    --output "cyclonedx-json=$out/$1.$3.cdx.json" --output "spdx-2.3-json=$out/$1.$3.spdx.json" \
    > "$out/$1.$3.log" 2>&1 || echo "$1 $3: exit $?"
}
for pair in "$@"; do
  name=${pair%%=*} dir=${pair#*=}
  scan "$name" "$dir" off
  [ "$mode" = pair ] && scan "$name" "$dir" on
  echo "$name done"
done
