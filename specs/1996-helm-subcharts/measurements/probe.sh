#!/usr/bin/env bash
# Spec 1996 probe: Helm subcharts. Builds each tree under OUT/trees, scans it
# twice offline (CycloneDX, SPDX 2.3, SPDX 3) with an empty HOME, and prints
# the rows the spec cites.   probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
CH='apiVersion: v2
name: waybill-fixture-chart
version: 1.2.3
dependencies:
  - name: waybill-fixture-packed
    version: 0.2.0
    repository: https://example.invalid/charts
'
pod() { printf 'apiVersion: v1\nkind: Pod\nmetadata:\n  name: x\nspec:\n  containers:\n    - name: c\n      image: example.invalid/%s:1.0\n' "$1"; }
chart() { mkdir -p "$T/$1/templates"; printf '%s' "$CH" > "$T/$1/Chart.yaml"; pod waybill-fixture-image > "$T/$1/templates/pod.yaml"; }
sub() { mkdir -p "$1/templates"; printf 'apiVersion: v2\nname: waybill-fixture-packed\nversion: 0.2.0\n' > "$1/Chart.yaml"; pod waybill-fixture-subimage > "$1/templates/pod.yaml"; }
chart plain
chart packed; mkdir -p "$OUT/src" "$T/packed/charts"; sub "$OUT/src/waybill-fixture-packed"
(cd "$OUT/src" && COPYFILE_DISABLE=1 tar czf "$T/packed/charts/waybill-fixture-packed-0.2.0.tgz" waybill-fixture-packed)
chart bad; mkdir -p "$T/bad/charts"; printf 'not a tarball' > "$T/bad/charts/waybill-fixture-packed-0.2.0.tgz"
chart dir; sub "$T/dir/charts/waybill-fixture-packed"
chart tpl; pod waybill-fixture-hidden > "$T/tpl/templates/locked.yaml"; chmod 000 "$T/tpl/templates/locked.yaml"
# A control: an npm tarball outside any chart is still an npm package.
mkdir -p "$T/npm-tgz/vendor"; printf 'not read' > "$T/npm-tgz/vendor/waybill-fixture-lib-3.1.0.tgz"
for d in "$T"/*/; do
  t=$(basename "$d"); mkdir -p "$OUT/$t.home"
  for i in 1 2; do
    env HOME="$OUT/$t.home" "$WB" --offline sbom scan --path "$d" --no-deep-hash \
      --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
      --output "cyclonedx-json=$OUT/$t.$i.cdx.json" --output "spdx-2.3-json=$OUT/$t.$i.spdx.json" --output "spdx-3-json=$OUT/$t.$i.spdx3.json" \
      > /dev/null 2> "$OUT/$t.err"
  done
  c=$OUT/$t.1.cdx.json; echo "== $t"
  jq -r '[..|objects|select(.purl?)|.purl]|unique[]|"  \(.)"' "$c"
  echo "  C104=$(jq -r '[.metadata.properties[]?|select(.name=="waybill:graph-completeness")|.value][0] // "-"' "$c")  C255=$(jq -r '[.metadata.properties[]?|select(.name=="waybill:cataloger-failures")|.value][0] // "-"' "$c")"
  echo "  host temp paths: $(grep -c 'waybill-helm-subchart-' "$c")  two scans identical: $(diff -q <(jq -S 'del(.serialNumber,.metadata.timestamp)' "$c") <(jq -S 'del(.serialNumber,.metadata.timestamp)' "$OUT/$t.2.cdx.json") >/dev/null && echo yes || echo no)"
done
chmod 644 "$T/tpl/templates/locked.yaml"
