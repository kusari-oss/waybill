#!/usr/bin/env bash
# Spec 1670 probe: can anything a closure document carries reach OSV's GHC
# ecosystem? Re-runnable; needs curl, jq, osv-scanner. Writes to stdout.
# Development-time only (FR-011): nothing here runs in the build or a scan.
set -euo pipefail
api=https://api.osv.dev/v1

echo "# probe $(date -u +%F), osv-scanner: $(osv-scanner --version 2>&1 | head -1)"

echo "## GHC ecosystem advisories (all.zip)"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
curl -fsS https://osv-vulnerabilities.storage.googleapis.com/GHC/all.zip -o "$tmp/ghc.zip"
(cd "$tmp" && unzip -qo ghc.zip)
for f in "$tmp"/*.json; do
  jq -c '{id, purls:[.affected[].package.purl // null], aliases, ranges:[.affected[].ranges[].events]}' "$f"
done

echo "## query by ecosystem+name+version"
for v in 9.2.4 9.4.2 9.6.6 9.8.4 9.10.1 9.10.3 9.12.1 9.12.2; do
  r=$(curl -fsS -X POST "$api/query" -d "{\"version\":\"$v\",\"package\":{\"ecosystem\":\"GHC\",\"name\":\"ghc\"}}" | jq -c '[.vulns[]?.id]')
  echo "GHC/ghc@$v $r"
done

echo "## query by purl"
for p in pkg:hackage/ghc@9.4.2 pkg:generic/ghc@9.4.2 pkg:ghc/ghc@9.4.2 \
         'pkg:generic/ghc@9.4.2?ecosystem=GHC' \
         pkg:hackage/base@4.17.0.0 pkg:hackage/process@1.6.17.0; do
  r=$(curl -fsS -X POST "$api/query" -d "{\"package\":{\"purl\":\"$p\"}}" | jq -c '[.vulns[]?.id]')
  echo "$p $r"
done

echo "## osv-scanner over a one-component CycloneDX (name ghc, version 9.4.2 unless noted)"
mk() { # label type name version purl extra-json
  d="$tmp/$1"; mkdir -p "$d"
  printf '{"bomFormat":"CycloneDX","specVersion":"1.6","version":1,"components":[{"type":"%s","name":"%s","version":"%s","bom-ref":"a"%s%s}]}' \
    "$2" "$3" "$4" "${5:+,\"purl\":\"$5\"}" "$6" > "$d/bom.cdx.json"
  r=$(osv-scanner scan source --format json --all-packages "$d" 2>/dev/null \
      | jq -c '[.results[]?.packages[]?|{e:.package.ecosystem,ids:[.vulnerabilities[]?.id]}]' || true)
  echo "$1 ${r:-<no package read>}"
}
mk control-base library base 4.17.0.0 pkg:hackage/base@4.17.0.0 ""
mk hackage library ghc 9.4.2 pkg:hackage/ghc@9.4.2 ""
mk generic application ghc 9.4.2 pkg:generic/ghc@9.4.2 ""
mk ghc-type application ghc 9.4.2 pkg:ghc/ghc@9.4.2 ""
mk no-purl application ghc 9.4.2 "" ""
mk cpe application ghc 9.4.2 pkg:generic/ghc@9.4.2 ',"cpe":"cpe:2.3:a:haskell:ghc:9.4.2:*:*:*:*:*:*:*"'
mk property application ghc 9.4.2 pkg:generic/ghc@9.4.2 ',"properties":[{"name":"ecosystem","value":"GHC"}]'
