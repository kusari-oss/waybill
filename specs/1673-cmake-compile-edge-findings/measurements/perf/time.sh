#!/usr/bin/env bash
# Spec 1673 US4 (T019): time a scan of one generated tree, with and without its
# compile evidence. Prints one line per run: "<with|without> <seconds>".
# The compilation database and file-API reply are MOVED aside for the
# "without" runs and restored afterwards (a copied tree would keep paths into
# the original, which changes what the reader resolves).
# Usage: time.sh <waybill binary> <work dir from run.sh> [runs, default 5]
set -euo pipefail
bin=${1:?binary}; w=${2:?work dir}; n=${3:-5}
out=$(mktemp -d)
aside=$w/aside
trap 'if [ -d "$aside" ]; then mv "$aside/compile_commands.json" "$w/build/" 2>/dev/null || true; mv "$aside/reply" "$w/build/.cmake/api/v1/" 2>/dev/null || true; rmdir "$aside" 2>/dev/null || true; fi; rm -rf "$out"' EXIT
scan() {
  # Timed inside one process: perf_counter's zero point is per-process, so
  # differencing two separate interpreters' readings is meaningless (an
  # earlier version of this script did that and read ~0 s for every run).
  WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z RUST_LOG=error python3 -I -B -c '
import subprocess, sys, time
t = time.perf_counter()
r = subprocess.run(sys.argv[2:], stdout=open(sys.argv[1], "w"), stderr=subprocess.STDOUT)
print("%.3f" % (time.perf_counter() - t))
sys.exit(r.returncode)' "$out/log.txt" "$bin" --offline sbom scan \
    --path "$w/src" --no-deep-hash --format cyclonedx-json --output "cyclonedx-json=$out/o.cdx.json" \
    --cmake-build-tree "$w/build"
}
scan >/dev/null   # warm the file cache once, untimed
for _ in $(seq "$n"); do echo "with $(scan)"; done
cp "$out/o.cdx.json" "$w/with.cdx.json"
mkdir -p "$aside"
mv "$w/build/compile_commands.json" "$aside/"
mv "$w/build/.cmake/api/v1/reply" "$aside/reply"
scan >/dev/null
for _ in $(seq "$n"); do echo "without $(scan)"; done
cp "$out/o.cdx.json" "$w/without.cdx.json"
