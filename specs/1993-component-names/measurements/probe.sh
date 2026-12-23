#!/usr/bin/env bash
# Spec 1993 (specify time). Copy trees/ and the archive trees mkarchives.py
# writes into OUT/trees, then scan each tree --offline with a fresh
# HOME; one row per tree: C104 and its reason, then per component the purl,
# tier, orphan reason, unresolved reason and source files; then every edge;
# then any cataloger failure the log names.
# Usage: probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd); rm -rf "${OUT:?}"; mkdir -p "$OUT/trees"
cp -R "$HERE/trees/." "$OUT/trees/"; python3 -I "$HERE/mkarchives.py" "$OUT/trees"; SRC=$OUT/trees; export SRC_ROOT=$SRC
for t in $(cd "$SRC" && ls); do
  mkdir -p "$OUT/$t.home"
  env HOME="$OUT/$t.home" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z "$WB" --offline sbom scan --path "$SRC/$t" --no-deep-hash --include-declared-deps \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" --output "spdx-2.3-json=$OUT/$t.spdx.json" --output "spdx-3-json=$OUT/$t.spdx3.json" > /dev/null 2> "$OUT/$t.err" || echo "$t: exit $?" >&2
  echo "== $t"
  jq -r '
    def p($n): [.properties[]? | select(.name==$n) | .value] | first // "";
    "  C104=\([.metadata.properties[]? | select(.name=="waybill:graph-completeness") | .value] | first // "-")  reason=\([.metadata.properties[]? | select(.name=="waybill:graph-completeness-reason") | .value] | first // "-")",
    ([.metadata.component // empty] + [.components[]?] | .[] |
      "  \(.purl // .name)  tier=\(p("waybill:sbom-tier"))\(if p("waybill:orphan-reason") != "" then "  orphan=" + p("waybill:orphan-reason") else "" end)\(if p("waybill:unresolved-reason") != "" then "  unresolved=" + p("waybill:unresolved-reason") else "" end)\(if p("waybill:unresolved-declared-dep") != "" then "  C115=" + p("waybill:unresolved-declared-dep") else "" end)  src=\(p("waybill:source-files"))"),
    (.dependencies[]? | select((.dependsOn|length) > 0) | "  edge \(.ref) -> \(.dependsOn | join(", "))")' "$OUT/$t.cdx.json"
  perl -pe 's/\e\[[0-9;]*m//g; s/\Q$ENV{SRC_ROOT}\E/<trees>/g' "$OUT/$t.err" | grep -o 'cataloger failed.*' | sed 's/^/  LOG /' | sort -u
done
