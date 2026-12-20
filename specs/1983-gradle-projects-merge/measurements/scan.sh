#!/usr/bin/env bash
# scan.sh DIR: offline CycloneDX scan with a fresh HOME; prints each component's
# purl, scope, lifecycle scope, optional derivation, tier, source files and
# unresolved reason, then each dependency edge. EXTRA_ARGS adds scan flags (e.g. --include-declared-deps).
set -u
dir=$1; out=$(mktemp -d)
HOME="$out/home" WAYBILL_DEPS_DEV_NO_CACHE=1 "${WAYBILL_BIN:-target/debug/waybill}" --offline sbom scan --path "$dir" \
  --no-deep-hash ${EXTRA_ARGS:-} --format cyclonedx-json --output "cyclonedx-json=$out/out.json" > "$out/log" 2>&1 || { echo "scan failed:"; tail -5 "$out/log"; }
jq -r '
  def prop($n): [.properties[]? | select(.name == $n) | .value] | join(",");
  [.. | objects | select(has("bom-ref") and has("type") and (.purl // "" | length > 0))] | unique_by(."bom-ref")[]
  | "\(.purl)  scope=\(.scope // "-")  lifecycle=\(prop("waybill:lifecycle-scope"))  derivation=\(prop("waybill:optional-derivation"))  tier=\(prop("waybill:sbom-tier"))  files=\(prop("waybill:source-files"))  unresolved=\(prop("waybill:unresolved-reason"))"' "$out/out.json"
jq -r '.dependencies[]? | select((.dependsOn // []) | length > 0) | "edge \(.ref) -> \(.dependsOn | join(", "))"' "$out/out.json"
echo "out: $out"
