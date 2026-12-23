#!/usr/bin/env bash
# Spec 1992 (specify time). TREES is this directory's trees/, written from the
# reproductions on #2111, #1874 and #1773 (synthetic waybill-fixture-* names).
# Spec 1992: scan each tree under SRC --offline with a fresh HOME; one row per
# tree: C104, the components, and every edge.
# Usage: js-probe.sh WAYBILL SRC OUT
set -u
WB=$1; SRC=$2; OUT=$3; rm -rf "${OUT:?}"; mkdir -p "$OUT"
for t in $(cd "$SRC" && ls); do
  mkdir -p "$OUT/$t.home"
  env HOME="$OUT/$t.home" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z "$WB" --offline sbom scan --path "$SRC/$t" --no-deep-hash \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" --output "spdx-2.3-json=$OUT/$t.spdx.json" --output "spdx-3-json=$OUT/$t.spdx3.json" > /dev/null 2> "$OUT/$t.err" || echo "$t: exit $?" >&2
  jq -r --arg t "$t" '
    ([.metadata.properties[]? | select(.name=="waybill:graph-completeness") | .value] | first // "-") as $c104 |
    ([.components[]? | .purl] | sort | join(" ")) as $cs |
    ([.dependencies[]? | select((.dependsOn|length) > 0) | "\(.ref | sub("pkg:[a-z]+/";"")) -> \(.dependsOn | map(sub("pkg:[a-z]+/";"")) | join(","))"] | join("; ")) as $es |
    "\($t)\tC104=\($c104)\tcomponents: \($cs)\tedges: \($es)"' "$OUT/$t.cdx.json"
done
