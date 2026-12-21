#!/usr/bin/env bash
# Spec 1983 (research M2, T022): every committed CycloneDX document, read for
# a component carrying C151 (`waybill:unresolved-reason`) while not design
# tier, or C122 (`waybill:optional-derivation`) while not optional.
#
#   census.sh            the working tree's committed documents
#   census.sh <commit>   the same paths as they are at <commit>
#
# Prints one line per violation and a count line; exits 1 on any violation.
set -euo pipefail
REF=${1:-}
FILTER='
  def walk_c: .[]? | ., (.components | walk_c);
  def prop($k): [(.properties // [])[] | select(.name == $k) | .value][0];
  [.components | walk_c] + [.metadata.component // empty]
  | .[]
  | select(type == "object")
  | {purl, tier: prop("waybill:sbom-tier"), life: prop("waybill:lifecycle-scope"),
     c151: (prop("waybill:unresolved-reason") != null), c122: (prop("waybill:optional-derivation") != null)}
  | select((.c151 and .tier != "design") or (.c122 and .life != "optional"))
  | "\(.purl)\ttier=\(.tier // "-")\tlife=\(.life // "-")\tc151=\(.c151)\tc122=\(.c122)"'
n=0 docs=0
while IFS= read -r f; do
  if [ -n "$REF" ]; then text=$(git show "$REF:$f" 2>/dev/null) || continue; else text=$(cat "$f"); fi
  docs=$((docs + 1))
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    printf '%s\t%s\n' "$f" "$line"; n=$((n + 1))
  done < <(printf '%s' "$text" | jq -r "$FILTER" 2>/dev/null || true)
done < <(git ls-files '*.cdx.json')
echo "# $docs documents, $n violations" >&2
[ "$n" -eq 0 ]
