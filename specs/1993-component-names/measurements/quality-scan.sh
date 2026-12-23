#!/usr/bin/env bash
# Scan every cached quality-corpus checkout with WAYBILL as the harness does
# (offline, CycloneDX, empty HOME/GOPATH/GOMODCACHE), into OUT.
set -u
WB=$1; Q=$2; OUT=$3
for dir in "$Q"/*/; do
  t=$(basename "$dir"); case "$t" in *.broken-*) continue;; esac
  pin=$(ls "$dir" | awk 'NR==1'); [ -n "$pin" ] || continue
  h="$OUT/$t.home"; rm -rf "$h"; mkdir -p "$h"
  start=$(date +%s)
  env HOME="$h" GOPATH="$h" GOMODCACHE="$h" "$WB" --offline sbom scan --path "$dir$pin" --format cyclonedx-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" --root-name "$t" --root-version "$pin" > /dev/null 2> "$OUT/$t.err"
  echo "$t exit=$? secs=$(( $(date +%s) - start ))"
done
