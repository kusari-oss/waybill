#!/usr/bin/env bash
# Spec 1721 T021 (SC-006), spec 1720's script: the base and the branch, 3 rounds, the order
# alternating each round, on the ROCm SDK and on the stub closure project, whose
# closure resolves, so the join's eight passes run
# (`tests/command_passes.rs`'s `emit_closure_tree`, spec 1719's). Each line
# names the binary that ran. Nothing else may run meanwhile.
# Usage: timing.sh <scratch-dir> <release-dir> <out-file> <sdk-dir> <closure-dir> [after-first]
# `after-first` starts round 1 with the branch instead (the second set).
set -u
S=$1; R=$2; OUT=$3; SDK=$4; C=$5; FIRST=${6:-base}
mkdir -p "$S/timing"; cd "$S/timing"; : > "$OUT"
for target in sdk closure; do
  for round in 1 2 3; do
    if (( round % 2 == 1 )); then order=(base after); else order=(after base); fi
    if [[ $FIRST == after-first ]]; then order=("${order[1]}" "${order[0]}"); fi
    for side in "${order[@]}"; do
      bin="$R/waybill-base-1721"; [[ $side == after ]] && bin="$R/waybill-after-1721"
      rm -rf out && mkdir out
      if [[ $target == sdk ]]; then
        (cd out && /usr/bin/time -p "$bin" --offline sbom scan --path "$SDK" \
          --format cyclonedx-json,spdx-2.3-json,spdx-3-json > /dev/null 2> ../err.txt)
      else
        (cd out && HOME="$S/timing" WAYBILL_NIXPKGS_CACHE="$C/cache" WAYBILL_HACKAGE_URL=http://127.0.0.1:9 \
          PATH="$C/bin:/usr/bin:/bin" /usr/bin/time -p "$bin" sbom scan --path "$C/project" --no-deep-hash \
          --no-deps-dev --no-clearly-defined --root-name waybill-fixture-root --root-version 1 --nix-closure \
          --format cyclonedx-json,spdx-2.3-json,spdx-3-json > /dev/null 2> ../err.txt)
      fi
      echo "$target $side $round $(basename "$bin") $(grep -E '^(real|user|sys) ' err.txt | awk '{printf "%s=%s ", $1, $2}')" >> "$OUT"
    done
  done
done
