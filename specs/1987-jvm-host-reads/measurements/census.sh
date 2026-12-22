#!/usr/bin/env bash
# Spec 1987 (T002): scan every committed fixture tree the Maven or Gradle reader
# reads (the topmost such directory of each tree) with WAYBILL_BIN, offline with
# an empty HOME and no host repository variables, one CycloneDX document per
# tree in OUT_DIR. Compare two runs with census-diff.py.
# Usage: census.sh WAYBILL_BIN OUT_DIR
set -euo pipefail
B=$1; O=$2
rm -rf "${O:?}"; mkdir -p "$O/home"
root=$(git rev-parse --show-toplevel)
git -C "$root" ls-files 'waybill-cli/tests/fixtures/**' \
  | grep -v '^waybill-cli/tests/fixtures/public_corpus/' \
  | grep -E '/(pom\.xml|[^/]+\.pom|build\.gradle(\.kts)?|settings\.gradle(\.kts)?|gradle\.lockfile)$' \
  | sed -E 's#/\.m2/.*##; s#/[^/]+$##' | sort -u > "$O/dirs.all"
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
  env -u GRADLE_USER_HOME -u M2_REPO -u MAVEN_HOME -u CARGO_HOME -u WAYBILL_TEST_GRADLE_CACHE \
    HOME="$O/home" GOMODCACHE="$O/home/gomod" GOPATH="$O/home/gopath" "$B" --offline sbom scan --path "$root/$d" --no-deep-hash \
    --format cyclonedx-json --output "cyclonedx-json=$O/$name.cdx.json" >/dev/null 2>&1 || echo "FAILED $d"
done < "$O/dirs"
echo "scanned $n trees"
