#!/usr/bin/env bash
# Spec 1989 (T002): scan every committed fixture tree a reader this spec changes
# reads (the topmost directory holding a gem, npm, pip, nuget or cargo
# manifest, lockfile or installed metadata) with WAYBILL_BIN, offline, one
# CycloneDX document per tree in OUT_DIR. HOME_MODE is `empty` (a fresh HOME)
# or `host` (this machine's HOME). Compare a base and a head run with
# census-diff.py: every supplier, author and creator change is a note.
# Adapted from spec 1988's census.sh.
# Usage: census.sh WAYBILL_BIN OUT_DIR HOME_MODE
set -euo pipefail
B=$1; O=$2; MODE=$3
rm -rf "${O:?}"; mkdir -p "$O/home"
case "$MODE" in empty) H="$O/home" ;; host) H="$HOME" ;; *) echo "HOME_MODE is empty or host" >&2; exit 2 ;; esac
root=$(git rev-parse --show-toplevel)
git -C "$root" ls-files 'waybill-cli/tests/fixtures/**' \
  | grep -v '^waybill-cli/tests/fixtures/public_corpus/' \
  | grep -E '/(Cargo\.(lock|toml)|package(-lock)?\.json|yarn\.lock|pnpm-lock\.yaml|bun\.lockb?|Gemfile(\.lock)?|[^/]+\.gemspec|pyproject\.toml|requirements[^/]*\.txt|setup\.(py|cfg)|Pipfile(\.lock)?|poetry\.lock|uv\.lock|METADATA|PKG-INFO|[^/]+\.csproj|packages\.lock\.json)$' \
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
