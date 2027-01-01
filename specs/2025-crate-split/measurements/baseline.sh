#!/bin/bash
# Spec 2025 FR-003, on the current tree: our crates' clean test build with 3
# jobs and with every core (each rustc's peak memory with rss-wrap.sh), and an
# incremental rebuild after a one-line edit to the dpkg reader. Three runs each.
#   specs/2025-crate-split/measurements/baseline.sh OUT_DIR
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=${1:?usage: baseline.sh OUT_DIR}
mkdir -p "$OUT"
cd "$(git -C "$HERE" rev-parse --show-toplevel)" || exit 2
EDIT=${WAYBILL_BASELINE_EDIT:-waybill-cli/src/scan_fs/package_db/dpkg.rs}
# Every workspace member, so a clean rebuilds a crate that depends on neither
# waybill nor waybill-common (waybill-oci, waybill-version) too.
OURS=($(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(" ".join("-p " + p["name"] for p in json.load(sys.stdin)["packages"]))'))
res=$OUT/results.tsv; : > "$res"

clean_build() { # name, jobs
  local name=$1 jobs=$2
  export CARGO_TARGET_DIR=$PWD/target/baseline-clean CARGO_INCREMENTAL=0
  cargo test --workspace --no-run -q > /dev/null 2>&1 || { echo "warm build failed"; exit 1; }
  for i in 1 2 3; do
    cargo clean "${OURS[@]}" > /dev/null 2>&1
    export RSS_LOG=$OUT/rss-$name-$i.txt; : > "$RSS_LOG"
    local t0=$(date +%s)
    RUSTC_WRAPPER=$HERE/rss-wrap.sh cargo test --workspace --no-run -j "$jobs" > "$OUT/$name-$i.log" 2>&1 || { echo "$name run $i failed"; exit 1; }
    local t=$(( $(date +%s) - t0 ))
    local peak=$(awk '{print $(NF-1)}' "$RSS_LOG" | sort -n | tail -1)
    printf '%s\t%s\t%ss\tlargest rustc %s GB\n' "$name" "$i" "$t" "$peak" | tee -a "$res"
  done
  unset CARGO_TARGET_DIR CARGO_INCREMENTAL RSS_LOG
}

edit_rebuild() { # incremental, as a developer builds: default target/ and profile
  cargo test --workspace --no-run -q > /dev/null 2>&1 || { echo "warm build failed"; exit 1; }
  cp "$EDIT" "$OUT/edit.bak"
  for i in 1 2 3; do
    printf '\n// spec 2025 baseline edit %s\n' "$i" >> "$EDIT"
    local t0=$(date +%s)
    cargo test --workspace --no-run > "$OUT/edit-$i.log" 2>&1; local rc=$?
    local t=$(( $(date +%s) - t0 ))
    cp "$OUT/edit.bak" "$EDIT"
    [ "$rc" -eq 0 ] || { echo "edit rebuild $i failed"; exit 1; }
    local units=$(grep -cE '^ +Compiling ' "$OUT/edit-$i.log")
    printf 'edit-rebuild\t%s\t%ss\t%s units: %s\n' "$i" "$t" "$units" "$(grep -E '^ +Compiling ' "$OUT/edit-$i.log" | sed -E 's/^ +Compiling //; s/ v[0-9].*//' | tr '\n' ' ')" | tee -a "$res"
  done
  cmp -s "$OUT/edit.bak" "$EDIT" || { echo "the edited file was not restored"; exit 1; }
  cargo test --workspace --no-run -q > /dev/null 2>&1
}

clean_build jobs3 3
clean_build all-cores "$(sysctl -n hw.ncpu 2>/dev/null || nproc)"
edit_rebuild
echo "results: $res"
