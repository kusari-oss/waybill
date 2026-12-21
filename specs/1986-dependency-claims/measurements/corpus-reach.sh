#!/usr/bin/env bash
# Spec 1986 (#2115): per committed CycloneDX document, the leaves (no
# out-edges) in a `complete` dependencies record, by ecosystem, tier and the
# basename of their source files. usage: corpus-reach.sh FILE...
set -euo pipefail
for f in "$@"; do
  jq -r --arg f "$f" '
    def comps: [.components[]? | recurse(.components[]?)];
    def files(c): [c.properties[]? | select(.name=="waybill:source-files") | .value | fromjson? // [.] | .[]];
    ([.compositions[]? | select(.aggregate=="complete" and .dependencies) | .dependencies[]] | unique) as $complete
    | ([.dependencies[]? | {key: .ref, value: ((.dependsOn // []) | length)}] | from_entries) as $out
    | [comps[] | select(.["bom-ref"] as $r | ($complete | index($r)) and (($out[$r] // 0) == 0))
       | select((.purl // "") | test("^pkg:"))
       | "\(.purl | capture("^pkg:(?<e>[^/]+)/").e)/\([.properties[]? | select(.name=="waybill:sbom-tier") | .value][0] // "-")/\(files(.) | map(split("/") | .[-1]) | unique | join("+"))"]
    | select(length > 0) | group_by(.) | map("\(.[0])=\(length)") | join(", ") | "\($f)\t\(.)"' "$f"
done
