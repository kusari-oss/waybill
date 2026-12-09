#!/usr/bin/env bash
# Usage: sdk_timing.sh <sdk dir> <out dir> <runs> <label=binary>...
# Alternates the binaries, <runs> times each; prints wall seconds and the
# binary tier's discover/prepare times per run.
set -uo pipefail
sdk=$1; out=$2; runs=$3; shift 3; mkdir -p "$out"
for i in $(seq 1 "$runs"); do
  for lb in "$@"; do
    label=${lb%%=*}; bin=${lb#*=}
    t0=$(python3 -I -B -c 'import time;print(time.time())')
    "$bin" --offline sbom scan --path "$sdk" --root-name rocm-sdk-gfx1150 --root-version 7.14.0a20260612 \
      --format cyclonedx-json --output "cyclonedx-json=$out/$label.cdx.json" > "$out/$label.$i.log" 2>&1
    t1=$(python3 -I -B -c 'import time;print(time.time())')
    line=$(sed -E 's/\x1b\[[0-9;]*m//g' "$out/$label.$i.log" | grep -a 'binary tier timing' | grep -oE '(discover_ms|prepare_wall_ms)=[0-9]+' | tr '\n' ' ')
    printf '%s run %s: %.1f s  %s\n' "$label" "$i" "$(python3 -I -B -c "print($t1-$t0)")" "$line"
  done
done
