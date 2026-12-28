#!/bin/bash
# Run one integration-test file under coverage and export which source files it executed.
# usage: run_one.sh <file-module>
set -uo pipefail
D="$(cd "$(dirname "$0")" && pwd)"
source "$D/env.sh"
F="$1"
RAW="$D/raw/$F"; rm -rf "$RAW"; mkdir -p "$RAW" "$D/out" "$D/logs"
export LLVM_PROFILE_FILE="$RAW/%p-%m.profraw"
cargo nextest run -p waybill --test it --no-fail-fast --color never -E "test(/^${F}::/)" > "$D/logs/$F.log" 2>&1
echo "exit=$?" >> "$D/logs/$F.log"
n=$(ls "$RAW" | wc -l | tr -d ' ')
if [ "$n" = 0 ]; then echo -e "$F\tNO_PROFRAW" >> "$D/status.tsv"; exit 0; fi
"$PROFDATA" merge -sparse "$RAW"/*.profraw -o "$RAW/m.profdata" 2>>"$D/logs/$F.log"
"$LLVMCOV" export -skip-expansions -instr-profile="$RAW/m.profdata" \
  "$CARGO_TARGET_DIR/debug/waybill" -object "$(cat "$D/it-bin.txt")" \
  > "$RAW/export.json" 2>>"$D/logs/$F.log"
python3 -I - "$RAW/export.json" "$D/out/$F.tsv" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
with open(sys.argv[2], 'w') as o:
    for f in d["data"][0]["functions"]:
        if f["count"] <= 0:
            continue
        own = [r for r in f["regions"] if r[5] == 0]
        if not own:
            continue
        path = f["filenames"][0]
        if "/mikebom/" not in path or "/tests/" in path:
            continue
        o.write(f'{path.split("/mikebom/", 1)[1]}\t{min(r[0] for r in own)}\t{max(r[2] for r in own)}\t{f["name"]}\n')
PY
echo -e "$F\tOK\t$n" >> "$D/status.tsv"
rm -f "$RAW"/*.profraw "$RAW/m.profdata" "$RAW/export.json"
