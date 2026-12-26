#!/usr/bin/env bash
# Scan every cached quality-corpus checkout with two binaries, as `xtask quality`
# does, and report which whole documents differ (serialNumber and timestamp
# removed). The band check is `xtask quality` itself; this says what moved.
# Usage: scripts/verify/quality-diff.sh <base bin> <head bin> <out dir>
# Prints one line per target: `<target> same`, `<target> DIFFERS; …`, or
# `<target> ERROR …`. Exits 1 when any target errored or none was found.
set -u
B=$1; H=$2; O=$3; mkdir -p "$O"
Q=$HOME/.cache/waybill/quality-corpus
n=0; err=0
for dir in "$Q"/*/; do
  t=$(basename "$dir")
  case "$t" in *broken*) continue ;; esac
  pins=("$Q/$t"/*/)
  if [ "${#pins[@]}" -ne 1 ]; then echo "$t ERROR ${#pins[@]} checkouts, expected 1"; err=1; continue; fi
  co=${pins[0]%/}; pin=$(basename "$co")
  for side in base head; do
    bin=$B; [ $side = head ] && bin=$H
    home="$O/home-$t-$side"; rm -rf "${home:?}"; mkdir -p "$home"
    HOME="$home" GOPATH="$home" GOMODCACHE="$home" "$bin" --offline sbom scan --path "$co" --format cyclonedx-json \
      --output "cyclonedx-json=$O/$t.$side.cdx.json" --root-name "$t" --root-version "$pin" >/dev/null 2>"$O/$t.$side.log"
  done
  n=$((n + 1))
  python3 -I - "$O/$t.base.cdx.json" "$O/$t.head.cdx.json" "$t" <<'PY' || err=1
import json, sys
def load(p):
    d = json.load(open(p)); d.pop('serialNumber', None); d.get('metadata', {}).pop('timestamp', None); return d
try:
    a, b = load(sys.argv[1]), load(sys.argv[2])
except Exception as e:
    print(sys.argv[3], "ERROR", e); sys.exit(1)
if a == b:
    print(sys.argv[3], "same"); sys.exit()
P = lambda d: {p['name']: p['value'] for p in d.get('metadata', {}).get('properties', [])}
pa, pb = P(a), P(b)
keys = sorted(k for k in set(pa) | set(pb) if pa.get(k) != pb.get(k))
print(sys.argv[3], "DIFFERS; properties:", keys, "; components same:", a.get('components') == b.get('components'),
      "; compositions same:", a.get('compositions') == b.get('compositions'), "; dependencies same:", a.get('dependencies') == b.get('dependencies'))
for k in keys:
    print("   ", k, "| base:", str(pa.get(k))[:200], "| head:", str(pb.get(k))[:300])
PY
done
[ "$n" -gt 0 ] || { echo "no quality-corpus checkout under $Q (run xtask quality once)"; exit 1; }
exit $err
