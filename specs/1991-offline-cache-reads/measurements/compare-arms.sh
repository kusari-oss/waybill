#!/usr/bin/env bash
# Spec 1991: one table row per probe arm in OUT (cache-probe.sh's output):
# cold vs cold (the control) and cold vs warm, all three formats, then the
# CycloneDX summary of what the warm cache changed.
# Usage: compare-arms.sh OUT [ARM ...]
set -u
OUT=$1; shift
M=$(cd "$(dirname "$0")" && pwd)
ARMS=${*:-stack nixpkgs-moat nixpkgs-slackweb depsdev-express depsdev-flask depsdev-cobra identity}
T=$(mktemp -d)
for arm in $ARMS; do
  row="| $arm |"
  for f in cdx.json spdx.json spdx3.json; do
    for x in cold-1 cold-2 warm; do sed -e "s#$OUT/[a-z0-9-]*##g" "$OUT/$arm-$x.$f" > "$T/$x.$f"; done
    c=$(python3 -I -B "$M/check.py" --pair "$T/cold-1.$f" "$T/cold-2.$f" | head -n1 | cut -d' ' -f1)
    w=$(python3 -I -B "$M/check.py" --pair "$T/cold-1.$f" "$T/warm.$f" | head -n1 | cut -d' ' -f1)
    row="$row $c / $w |"
  done
  echo "$row"
  python3 -I "$M/cdxdiff.py" "$OUT/$arm-cold-1.cdx.json" "$OUT/$arm-warm.cdx.json" | sed 's/  e\.g\..*//' | sed "s/^/    $arm: /"
done
rm -rf "${T:?}"
