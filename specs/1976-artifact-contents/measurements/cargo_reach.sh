#!/usr/bin/env bash
# Spec 1976: cargo's own reach sets for one crate, as `name@version` lines.
# Usage: cargo_reach.sh <workspace dir> <crate> <out dir> [cargo tree args...]
#   e.g. cargo_reach.sh caliptra-sw caliptra-rom out --target riscv32imc-unknown-none-elf \
#          --no-default-features --features riscv,cfi
# Writes <out>/<crate>.<edges>.txt for each edge set below, and the wall time
# of each invocation. RUSTUP_TOOLCHAIN overrides a repository's pinned
# toolchain without installing it; --locked --offline keep cargo from writing
# the lockfile or touching the network.
set -euo pipefail
dir=$1; crate=$2; out=$3; shift 3
mkdir -p "$out"
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.98.1}
for edges in normal,no-proc-macro normal normal,build normal,build,dev; do
  start=$(python3 -I -B -c 'import time; print(time.time())')
  (cd "$dir" && cargo tree --locked --offline -p "$crate" -e "$edges" --prefix none --format '{p}' "$@") \
    | sed 's/ (\*)$//; s/ (proc-macro)//' | awk '{print $1"@"$2}' | sed 's/@v/@/' | sort -u > "$out/$crate.$edges.txt"
  end=$(python3 -I -B -c 'import time; print(time.time())')
  printf '%s -e %s: %s crates, %.2f s\n' "$crate" "$edges" "$(wc -l < "$out/$crate.$edges.txt" | tr -d ' ')" "$(python3 -I -B -c "print($end-$start)")"
done
