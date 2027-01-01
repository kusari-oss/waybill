#!/bin/zsh
# Spec 2025: the 3-job clean test build, alternating main and the branch, so
# that drift over time (1-7 s within an hour on this machine) falls on both
# arms. Each run is baseline.sh's clean_build: the same `cargo clean` and
# `cargo test --workspace --no-run -j 3` under rss-wrap.sh.
#   specs/2025-crate-split/measurements/interleave.sh MAIN_WORKTREE OUT_DIR [RUNS]
# Run it from the branch; make MAIN_WORKTREE with
#   git worktree add --detach <dir> origin/main
main=${1:?usage: interleave.sh MAIN_WORKTREE OUT_DIR [RUNS]}
out=${2:?usage: interleave.sh MAIN_WORKTREE OUT_DIR [RUNS]}
runs=${3:-3}
branch=$PWD
here=${0:A:h}
mkdir -p "$out"
res=$out/interleave.tsv; : > "$res"
for i in $(seq "$runs"); do
  for arm in main branch; do
    if [[ $arm == main ]]; then dir=${main:A}; else dir=$branch; fi
    cd "$dir" || exit 1
    export CARGO_TARGET_DIR=$dir/target/baseline-clean CARGO_INCREMENTAL=0 RSS_LOG=$out/rss-$arm-$i.txt
    : > "$RSS_LOG"
    # Every workspace member, as in baseline.sh.
    ours=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(" ".join("-p " + p["name"] for p in json.load(sys.stdin)["packages"]))')
    cargo clean ${=ours} > /dev/null 2>&1
    t0=$(date +%s)
    RUSTC_WRAPPER=$here/rss-wrap.sh cargo test --workspace --no-run -j 3 > "$out/$arm-$i.log" 2>&1 || { echo "$arm run $i failed"; exit 1; }
    t1=$(date +%s)
    peak=$(awk '{print $(NF-1)}' "$RSS_LOG" | sort -n | tail -1)
    printf '%s\t%s\t%ss\tlargest rustc %s GB\n' "$arm" "$i" $((t1 - t0)) "$peak" >> "$res"
  done
done
cat "$res"
