#!/usr/bin/env bash
# Spec 1998 probe: npm. Builds each tree under OUT/trees, scans it offline
# (CycloneDX, SPDX 2.3, SPDX 3) with an empty HOME, prints the rows the
# spec cites.   probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
# #2151: a standalone project; and a member of a workspace whose root
# lockfile lacks the member's dependency (control for the member string).
w standalone/package.json '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"^1.0.0"}}
'
# #2147: aliases, exact and ranged, beside an exact control.
w alias/package.json '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-x":"npm:waybill-fixture-y@1.0.0","waybill-fixture-exact":"1.4.0","waybill-fixture-r":"npm:waybill-fixture-z@^2.0.0"}}
'
# #2031: two lockfiles in one directory, and the yarn.lock alone (control).
YARN='waybill-fixture-pad@^1.2.0:
  version "1.2.0"
  resolved "https://registry.yarnpkg.com/waybill-fixture-pad/-/waybill-fixture-pad-1.2.0.tgz#0000000000000000000000000000000000000000"
'
for t in two-locks yarn-only; do
  w $t/package.json '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-pad":"^1.2.0"}}
'
  w $t/yarn.lock "$YARN"
done
w two-locks/package-lock.json '{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-pad":"^1.2.0"}},"node_modules/waybill-fixture-pad":{"version":"1.3.0","resolved":"https://registry.npmjs.org/waybill-fixture-pad/-/waybill-fixture-pad-1.3.0.tgz"}}}
'
prop() { jq -r --arg k "$2" '[.metadata.properties[]?|select(.name==$k)|.value][0] // "-"' "$1"; }
for d in "$T"/*/; do
  t=$(basename "$d"); mkdir -p "$OUT/$t.home"
  env HOME="$OUT/$t.home" "$WB" --offline sbom scan --path "$d" --no-deep-hash \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" --output "spdx-2.3-json=$OUT/$t.spdx.json" --output "spdx-3-json=$OUT/$t.spdx3.json" \
    > /dev/null 2> "$OUT/$t.err"
  c=$OUT/$t.cdx.json; echo "== $t"
  jq -r '..|objects|select(.purl? and (.purl|startswith("pkg:npm/")))|"  \(.purl) reason=\([.properties[]?|select(.name=="waybill:unresolved-reason")|.value]|join(",")) files=\([.properties[]?|select(.name=="waybill:source-files")|.value]|join(","))"' "$c" | sort -u
  echo "  C104=$(prop "$c" waybill:graph-completeness)  C255=$(prop "$c" waybill:cataloger-failures)"
done
