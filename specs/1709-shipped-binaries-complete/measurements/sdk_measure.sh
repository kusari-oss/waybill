#!/usr/bin/env bash
# Usage: sdk_measure.sh <waybill binary> <sdk dir> <out dir>
# Scans the SDK into three formats and prints the T002/T016 counts.
set -euo pipefail
bin=$1; sdk=$2; out=$3; mkdir -p "$out"
t0=$(date +%s)
"$bin" --offline sbom scan --path "$sdk" --root-name rocm-sdk-gfx1150 --root-version 7.14.0a20260612 \
  --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
  --output "cyclonedx-json=$out/sdk.cdx.json" --output "spdx-2.3-json=$out/sdk.spdx.json" --output "spdx-3-json=$out/sdk.spdx3.json" \
  > "$out/scan.log" 2>&1
echo "scan seconds: $(( $(date +%s) - t0 ))"
for f in cdx spdx spdx3; do printf 'size %-6s %s bytes\n' $f "$(wc -c < "$out/sdk.$f.json" | tr -d ' ')"; done
F="$out/sdk.cdx.json"
find "$sdk" -type f -o -type l | sed 's|.*/||' | sort -u > "$out/names.txt"
jq -r 'def props: ((.properties//[])|map({(.name):.value})|add)//{};
  [..|objects|select(has("bom-ref") and has("name") and has("type"))] as $c
  | ($c|map(select((props["waybill:evidence-kind"]//"")=="dynamic-linkage"))) as $s
  | "stand-ins: \($s|length)", ($s[]|"  stand-in \(.name)"),
    "static-library components (binary-class ar): \($c|map(select((props["waybill:binary-class"]//"")=="ar"))|length)",
    "  of those with an edge to a versioned package: see below",
    "components: \($c|length)",
    ([ $c[]|select((.purl//"")|test("file-sha256="))|.purl|capture("file-sha256=(?<h>[0-9a-f]+)").h ]|group_by(.)|map(select(length>1)) as $g| "shared file-sha256: \($g|length) hashes over \($g|map(length)|add // 0) components"),
    "soname-resolution annotations: \($c|map(select(props["waybill:soname-resolution"]))|length)"' "$F" > "$out/counts.txt"
grep '^  stand-in ' "$out/counts.txt" | sed 's/  stand-in //' | while read n; do if grep -qxF "$n" "$out/names.txt"; then echo "  shipped: $n"; fi; done > "$out/shipped.txt"
grep -v '^  stand-in ' "$out/counts.txt"
echo "stand-ins whose name is a file in the tree: $(wc -l < "$out/shipped.txt" | tr -d ' ')"; cat "$out/shipped.txt"
jq -r 'def props: ((.properties//[])|map({(.name):.value})|add)//{};
  [..|objects|select(has("bom-ref") and has("name") and has("type"))] as $c
  | ($c|map({key:.["bom-ref"], value:.})|from_entries) as $by
  | (.dependencies//[]|map({key:.ref, value:(.dependsOn//[])})|from_entries) as $deps
  | [$c[]|select((props["waybill:binary-class"]//"")=="ar")|select([$deps[.["bom-ref"]][]?|$by[.]|select(.!=null)|select((.version//"")!="" and ((.purl//"")|test("file-sha256")|not))]|length>0)]|length
  | "static libraries with a package edge: \(.)"' "$F"
sed -E 's/\x1b\[[0-9;]*m//g' "$out/scan.log" | grep -a 'binary tier timing' | sed 's/^.*INFO //' | cut -c1-400 || true
