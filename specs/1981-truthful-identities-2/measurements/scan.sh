#!/usr/bin/env bash
# scan.sh DIR: offline CycloneDX scan with a fresh HOME; prints each component's
# purl, version, tier, source files and selected properties, then graph completeness.
set -u
dir=$1; out=$(mktemp -d)
HOME="$out/home" WAYBILL_DEPS_DEV_NO_CACHE=1 "${WAYBILL_BIN:-target/debug/waybill}" --offline sbom scan --path "$dir" \
  --format cyclonedx-json --output "cyclonedx-json=$out/out.json" > "$out/log" 2>&1 || { echo "scan failed:"; tail -5 "$out/log"; }
jq -r '
  def prop($n): [.properties[]? | select(.name == $n) | .value] | join(",");
  [.. | objects | select(has("bom-ref") and has("type") and (.purl // "" | length > 0))] | unique_by(."bom-ref")[]
  | "\(.purl)  version=\(.version // "-")  tier=\(prop("waybill:sbom-tier"))  scope=\(.scope // "-")  files=\(prop("waybill:source-files"))  role=\(prop("waybill:component-role"))  unresolved=\(prop("waybill:unresolved-reason"))  range=\(prop("waybill:requirement-range"))"' "$out/out.json"
jq -r '.metadata.properties[]? | select(.name | test("graph-completeness")) | "\(.name)=\(.value)"' "$out/out.json"
grep -c -iE 'warn' "$out/log" | sed 's/^/warnings in log: /'
echo "out: $out"
