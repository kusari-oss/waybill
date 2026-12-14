#!/usr/bin/env bash
# Spec 1958 research R5: the largest cataloger document a real tree produces,
# to set the import size limit from. Scans every cached corpus tree with
# --dump-catalogers and prints, per tree, the largest document's size and
# entry count. Usage: dump_sizes.sh <waybill binary> <scratch dir>
set -euo pipefail
bin=$1; scratch=$2; mkdir -p "$scratch"
printf 'tree\tdocs\tlargest_bytes\tlargest_cataloger\tlargest_entries\ttotal_entries\n'
for t in "$HOME"/.cache/waybill/corpus/*/*; do
  [ -d "$t" ] || continue
  id=$(basename "$(dirname "$t")")/$(basename "$t" | cut -c1-8)
  d="$scratch/$(echo "$id" | tr / _)"; rm -rf "$d"
  "$bin" --offline sbom scan --path "$t" --format cyclonedx-json --output "$d.cdx.json" --dump-catalogers "$d" >/dev/null 2>&1 || { printf '%s\tscan-failed\n' "$id"; continue; }
  big=$(ls -S "$d"/*.json | head -n 1)
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$id" "$(ls "$d" | wc -l | tr -d ' ')" "$(wc -c < "$big" | tr -d ' ')" \
    "$(basename "$big" .json)" "$(jq '.entries // [] | length' "$big")" "$(cat "$d"/*.json | jq -s 'map(.entries // [] | length) | add')"
done
