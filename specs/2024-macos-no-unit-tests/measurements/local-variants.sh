#!/bin/bash
# Spec 2024: our crates' test build on 3 jobs, deps warm, with each rustc's
# peak memory (rss-wrap.sh). Builds in target/macos-sim.
#   specs/2024-macos-no-unit-tests/measurements/local-variants.sh OUT_DIR
HERE=$(cd "$(dirname "$0")" && pwd)
S=${1:?usage: local-variants.sh OUT_DIR}
mkdir -p "$S"
cd "$(git -C "$HERE" rev-parse --show-toplevel)" || exit 2
export CARGO_TARGET_DIR=$PWD/target/macos-sim CARGO_INCREMENTAL=0 RUSTFLAGS="-C split-debuginfo=unpacked"
LT=(CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only)
run() { # name, then env assignments until --, then cargo args
  local name=$1; shift; local envs=(); while [ "$1" != -- ]; do envs+=("$1"); shift; done; shift
  export RSS_LOG=$S/rss-$name.txt; : > $RSS_LOG
  env "${envs[@]}" cargo test --workspace --no-run "$@" > $S/$name-warm.log 2>&1 || { echo "$name warm failed"; tail -3 $S/$name-warm.log; return; }
  cargo clean -p waybill -p waybill-common -p xtask >/dev/null 2>&1
  local t0=$(date +%s)
  env "${envs[@]}" RUSTC_WRAPPER=$HERE/rss-wrap.sh cargo test --workspace --no-run -j 3 "$@" > $S/$name.log 2>&1 || { echo "$name failed"; tail -3 $S/$name.log; return; }
  echo "== $name: $(( $(date +%s)-t0 ))s; rustc over 1 GB: $(sort -k3 -rn $RSS_LOG | awk '$3>1{printf "%s %s %s GB; ", $1,$2,$3}')"
}
run base -- 
run lt "${LT[@]}" --
run nounit -- --lib --test '*'
run lt-nounit "${LT[@]}" -- --lib --test '*'
