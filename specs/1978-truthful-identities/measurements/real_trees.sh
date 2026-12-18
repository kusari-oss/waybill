#!/bin/sh
# Spec 1978: scan the real trees the spec names, the quality corpus's way
# (offline, empty HOME/GOMODCACHE/GOPATH), and count each defect.
#   real_trees.sh <waybill> <trees-dir> <out-dir>
set -eu
W=$1; T=$2; OUT=$3
mkdir -p "$OUT"
H=$(mktemp -d "$OUT/home.XXXX")
for t in octoprint android-coroutines flutter-pokedex bun-lock tauri wasm-pack-template bitwarden solr pnpm-vue-core yarn-guac-visualizer; do
  [ -d "$T/$t" ] || { echo "$t: missing"; continue; }
  start=$(date +%s)
  GOMODCACHE="$H" GOPATH="$H" HOME="$H" "$W" --offline sbom scan --path "$T/$t" --format cyclonedx-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" > /dev/null 2> "$OUT/$t.log" < /dev/null || echo "$t: scan exit $?"
  echo "$t: $(( $(date +%s) - start ))s"
done
python3 -I -B "$(dirname "$0")/count_defects.py" "$OUT"/*.cdx.json
