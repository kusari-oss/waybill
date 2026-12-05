#!/usr/bin/env bash
# Spec 1695 (FR-002): which root-selection rule fires, and which root
# results, on each git corpus target in the local corpus cache when the scan
# is given no root name. The corpus goldens cannot show this: their harness
# passes --root-name on every scan.
#
# Usage: census.sh [path to waybill]   (default: target/debug/waybill)
# Reads waybill's CycloneDX output only. No network.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
bin="${1:-$repo/target/debug/waybill}"
cache="${WAYBILL_CORPUS_CACHE:-$HOME/.cache/waybill/corpus}"
manifest="$repo/waybill-cli/tests/corpus_harness_195/manifest.rs"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
printf '| Target | Root | Root-selection record |\n|---|---|---|\n'
for dir in "$cache"/*/*; do
  [ -d "$dir/repo" ] || continue
  pin="$(basename "$dir")"
  name="$(python3 -I -B - "$manifest" "$pin" <<'PY'
import re, sys
text = open(sys.argv[1]).read()
at = text.find(sys.argv[2])
names = re.findall(r'name: "([^"]+)"', text[:at]) if at >= 0 else []
print(names[-1] if names else "?")
PY
)"
  doc="$out/$pin.json"
  ( cd "$dir/repo" && HOME="$out" "$bin" --offline sbom scan --path . --no-deep-hash \
      --format cyclonedx-json --output "$doc" >/dev/null 2>&1 ) || { printf '| %s | scan failed | |\n' "$name"; continue; }
  python3 -I -B - "$doc" "$name" "$(basename "$dir")" <<'PY'
import json, sys
doc = json.load(open(sys.argv[1]))
meta = doc["metadata"]
root = meta["component"].get("purl") or meta["component"].get("name")
root = root.replace(sys.argv[3], "<pin>")
record = next((p["value"] for p in meta.get("properties", []) if p["name"] == "waybill:root-selection-heuristic"), "(none)")
print(f"| {sys.argv[2]} | `{root}` | `{record}` |")
PY
done | sort
