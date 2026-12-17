#!/usr/bin/env bash
# Spec 1971 (#2013) probe: does a vulnerability matcher keep matching a crates.io advisory
# when the cargo package URL carries a source qualifier, or another type?
# Needs curl, jq, osv-scanner. Development-time only.
set -euo pipefail
api=https://api.osv.dev/v1
echo "# probe $(date -u +%F), osv-scanner: $(osv-scanner --version 2>&1 | head -1)"

sha=0123456789abcdef0123456789abcdef01234567
vcs="git%2Bhttps://github.com/waybill-fixture/rust-openssl@$sha"
repo="https:%2F%2Fwaybill-fixture.example%2Findex"
purls=(
  "pkg:cargo/openssl@0.10.72"
  "pkg:cargo/openssl@0.10.72?vcs_url=$vcs"
  "pkg:cargo/openssl@0.10.72?repository_url=$repo"
  "pkg:cargo/openssl@0.10.72?download_url=https:%2F%2Fexample.org%2Fx.crate"
  "pkg:generic/openssl@0.10.72?vcs_url=$vcs"
  "pkg:github/waybill-fixture/rust-openssl@$sha"
)

echo "## OSV API query by purl"
for p in "${purls[@]}"; do
  r=$(curl -sS -X POST "$api/query" -d "{\"package\":{\"purl\":\"$p\"}}" | jq -c '{n:([.vulns[]?.id]|length), err:(.message // null)}')
  echo "$p $r"
done

echo "## OSV API query by ecosystem+name+version (what a name-only consumer asks)"
curl -sS -X POST "$api/query" -d '{"version":"0.10.72","package":{"ecosystem":"crates.io","name":"openssl"}}' | jq -c '{n:([.vulns[]?.id]|length)}'

echo "## osv-scanner over a one-component CycloneDX"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
i=0
for p in "${purls[@]}"; do
  i=$((i+1)); d="$tmp/$i"; mkdir -p "$d"
  printf '{"bomFormat":"CycloneDX","specVersion":"1.6","version":1,"components":[{"type":"library","name":"openssl","version":"0.10.72","bom-ref":"a","purl":"%s"}]}' "$p" > "$d/bom.cdx.json"
  r=$(osv-scanner scan source --format json --all-packages "$d" 2>/dev/null \
      | jq -c '[.results[]?.packages[]?|{e:.package.ecosystem,n:([.vulnerabilities[]?.id]|length)}]' || true)
  echo "$p ${r:-<no package read>}"
done
