#!/usr/bin/env bash
# Spec 1988 (T002): scan every committed fixture tree the cargo reader reads
# (the topmost directory holding a Cargo.lock or Cargo.toml) with WAYBILL_BIN,
# offline, one CycloneDX document per tree in OUT_DIR. HOME_MODE is `empty` (a
# fresh HOME, no cargo home) or `host` (this machine's HOME, CARGO_HOME unset),
# so a base `host` run shows every value a tree took from this machine's cargo
# home. Compare two runs with census-diff.py.
# Usage: census.sh WAYBILL_BIN OUT_DIR HOME_MODE
set -euo pipefail
B=$1; O=$2; MODE=$3
rm -rf "${O:?}"; mkdir -p "$O/home"
case "$MODE" in empty) H="$O/home" ;; host) H="$HOME" ;; *) echo "HOME_MODE is empty or host" >&2; exit 2 ;; esac
root=$(git rev-parse --show-toplevel)
git -C "$root" ls-files 'waybill-cli/tests/fixtures/**' \
  | grep -v '^waybill-cli/tests/fixtures/public_corpus/' \
  | grep -E '/Cargo\.(lock|toml)$' \
  | sed -E 's#/[^/]+$##' | sort -u > "$O/dirs.all"
python3 -I -c '
import sys
dirs = [l.strip() for l in open(sys.argv[1]) if l.strip()]
s = set(dirs)
for d in dirs:
    parts = d.split("/")
    if not any("/".join(parts[:i]) in s for i in range(1, len(parts))):
        print(d)
' "$O/dirs.all" > "$O/dirs"
n=0
while read -r d; do
  n=$((n+1)); name=$(echo "$d" | sed 's#^waybill-cli/tests/fixtures/##; s#/#__#g')
  env -u CARGO_HOME -u XDG_CACHE_HOME HOME="$H" "$B" --offline sbom scan --path "$root/$d" --no-deep-hash \
    --format cyclonedx-json --output "cyclonedx-json=$O/$name.cdx.json" >/dev/null 2>&1 || echo "FAILED $d"
done < "$O/dirs"
echo "scanned $n trees"
