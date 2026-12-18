#!/usr/bin/env bash
# Spec 1975 (T012, SC-005): the test-suite check's cost. The integration and
# unit tests of the waybill crate, 3 runs with the check (as
# .cargo/config.toml sets it) and 3 with it off (an empty value), alternating.
# Build once first, so no run pays for compilation.
#   net_cost.sh <log-dir>      (run from the repository root)
set -euo pipefail
L=$1; mkdir -p "$L"
cargo nextest run -p waybill --tests --no-run --color never > "$L/build.log" 2>&1
order=(on off on off on off)
for i in "${!order[@]}"; do
  arm=${order[$i]}
  s=$(python3 -I -B -c 'import time;print(time.time())')
  if [ "$arm" = on ]; then
    cargo nextest run -p waybill --tests --no-fail-fast --color never > "$L/run-$i-$arm.log" 2>&1 || true
  else
    WAYBILL_CHECK_SCAN_ROOT_UNCHANGED= cargo nextest run -p waybill --tests --no-fail-fast --color never > "$L/run-$i-$arm.log" 2>&1 || true
  fi
  e=$(python3 -I -B -c 'import time;print(time.time())')
  summary=$(grep -E '^ +Summary' "$L/run-$i-$arm.log" | sed 's/^ *//')
  python3 -I -B -c "print('$arm', $i, round($e-$s, 1), '''$summary''')"
done
