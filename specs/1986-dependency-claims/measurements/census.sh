#!/usr/bin/env bash
# Spec 1986 (T003): scan every committed fixture directory holding a file one of
# the affected readers reads (the topmost such directory of each tree) with
# WAYBILL_BIN, offline with an empty HOME, one CycloneDX document per tree in
# OUT_DIR. Compare two runs with census-diff.py.
# Usage: census.sh WAYBILL_BIN OUT_DIR
set -euo pipefail
B=$1; O=$2
rm -rf "${O:?}"; mkdir -p "$O/home"
root=$(git rev-parse --show-toplevel)
git -C "$root" ls-files 'waybill-cli/tests/fixtures/**' \
  | grep -v '^waybill-cli/tests/fixtures/public_corpus/' \
  | grep -E '/(pom\.xml|[^/]*requirements[^/]*\.txt|pyproject\.toml|Pipfile\.lock|[^/]+\.csproj|MODULE\.bazel|WORKSPACE(\.bazel)?|gradle\.lockfile|pubspec\.lock|conan\.lock|cabal\.project\.freeze|stack\.yaml\.lock|Package\.resolved|Package\.swift|Cargo\.toml|Gemfile|[^/]+\.gemspec)$' \
  | xargs -n1 dirname | sort -u > "$O/dirs.all"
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
  HOME="$O/home" GOMODCACHE="$O/home/gomod" GOPATH="$O/home/gopath" "$B" --offline sbom scan --path "$root/$d" --no-deep-hash \
    --format cyclonedx-json --output "cyclonedx-json=$O/$name.cdx.json" >/dev/null 2>&1 || echo "FAILED $d"
done < "$O/dirs"
echo "scanned $n trees"
