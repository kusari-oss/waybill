#!/usr/bin/env bash
# Spec 1985 (T003): scan every committed fixture tree that holds a pom.xml (the
# topmost pom.xml directory of each tree) with WAYBILL_BIN, offline with an empty
# HOME, one CycloneDX document per tree in OUT_DIR. Compare two runs with
# census-diff.py. Usage: census.sh WAYBILL_BIN OUT_DIR
set -euo pipefail
B=$1; O=$2
rm -rf "${O:?}"; mkdir -p "$O/home"
root=$(git rev-parse --show-toplevel)
git -C "$root" ls-files 'waybill-cli/tests/fixtures/**/pom.xml' | xargs -n1 dirname | sort -u > "$O/dirs.all"
# keep only the topmost: drop a directory whose ancestor is also listed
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
  HOME="$O/home" "$B" --offline sbom scan --path "$root/$d" --no-deep-hash --format cyclonedx-json --output "$O/$name.cdx.json" 2>/dev/null || echo "FAILED $d"
done < "$O/dirs"
echo "scanned $n trees"
