#!/bin/sh
# Spec 1962 SC-006: scan time of the binary tier over a large Mach-O tree.
# usage: time.sh <label> <binary> <runs>
label=$1; bin=$2; runs=$3; dir=$(dirname "$0")
for i in $(seq 1 "$runs"); do
  out="$dir/$label-$i.cdx.json"
  start=$(python3 -I -B -c 'import time; print(time.time())')
  HOME="$dir/home" "$bin" --offline sbom scan --path /opt/homebrew/Cellar --catalogers binary --no-deep-hash --format cyclonedx-json --output "$out" >/dev/null 2>"$dir/$label-$i.err"
  status=$?
  end=$(python3 -I -B -c 'import time; print(time.time())')
  python3 -I -B -c "print('$label run $i status $status wall', round($end - $start, 2), 's')"
done
