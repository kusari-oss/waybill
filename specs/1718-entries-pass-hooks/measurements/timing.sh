#!/usr/bin/env bash
# Spec 1718 T020 (SC-006): the base and the branch on the ROCm SDK, 3 rounds,
# the order alternating each round. Each line names the binary that ran.
# Usage: timing.sh <scratch-dir> <release-dir> <out-file> <sdk-dir>
set -u
S=$1; R=$2; OUT=$3; SDK=$4
mkdir -p "$S/timing"; cd "$S/timing"; : > "$OUT"
for round in 1 2 3; do
  if (( round % 2 == 1 )); then order=(base after); else order=(after base); fi
  for side in "${order[@]}"; do
    bin="$R/waybill-base-1718"; [[ $side == after ]] && bin="$R/waybill-after-1718"
    rm -rf out && mkdir out
    (cd out && /usr/bin/time -p "$bin" --offline sbom scan --path "$SDK" --format cyclonedx-json,spdx-2.3-json,spdx-3-json > /dev/null 2> ../err.txt)
    echo "$side $round $(basename "$bin") $(grep -E '^(real|user|sys) ' err.txt | awk '{printf "%s=%s ", $1, $2}')" >> "$OUT"
  done
done
