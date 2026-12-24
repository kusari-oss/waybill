#!/usr/bin/env bash
# Scan every quality-corpus checkout with two binaries, as xtask quality does,
# and report which documents differ (serialNumber and timestamp removed).
# Usage: quality.sh <base bin> <head bin> <out dir>
set -u
B=$1; H=$2; O=$3; mkdir -p "$O"
Q=$HOME/.cache/waybill/quality-corpus
for t in $(ls "$Q" | grep -v broken); do
  pin=$(ls "$Q/$t" | head -1); co="$Q/$t/$pin"
  for side in base head; do
    bin=$B; [ $side = head ] && bin=$H
    home="$O/home-$t-$side"; rm -rf "$home"; mkdir -p "$home"
    s=$(date +%s)
    HOME="$home" GOPATH="$home" GOMODCACHE="$home" "$bin" --offline sbom scan --path "$co" --format cyclonedx-json \
      --output "cyclonedx-json=$O/$t.$side.cdx.json" --root-name "$t" --root-version "$pin" >/dev/null 2>"$O/$t.$side.log"
    echo "$t $side exit=$? secs=$(( $(date +%s) - s ))" >> "$O/runs.txt"
  done
  python3 -I - "$O/$t.base.cdx.json" "$O/$t.head.cdx.json" "$t" <<'PY'
import json,sys
def load(p):
    d=json.load(open(p)); d.pop('serialNumber',None); d.get('metadata',{}).pop('timestamp',None); return d
try: a,b=load(sys.argv[1]),load(sys.argv[2])
except Exception as e: print(sys.argv[3],"ERROR",e); sys.exit()
if a==b: print(sys.argv[3],"same"); sys.exit()
P=lambda d:{p['name']:p['value'] for p in d.get('metadata',{}).get('properties',[])}
pa,pb=P(a),P(b)
keys=sorted(k for k in set(pa)|set(pb) if pa.get(k)!=pb.get(k))
ca,cb=a.get('components'),b.get('components')
print(sys.argv[3],"DIFFERS; properties:",keys,"; components same:",ca==cb,"; compositions same:",a.get('compositions')==b.get('compositions'),"; dependencies same:",a.get('dependencies')==b.get('dependencies'))
for k in keys:
    print("   ",k,"| base:",str(pa.get(k))[:200],"| head:",str(pb.get(k))[:300])
PY
done
