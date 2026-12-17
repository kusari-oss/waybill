#!/usr/bin/env bash
# Spec 1974 (T014): time scans of trees whose dot-directories the Go reader
# excludes (.venv, .git) or now enters (.tools).
#   walk_cost.sh <work-dir> <base-binary> <branch-binary>
set -euo pipefail
W=$1; BASE=$2; BRANCH=$3
rm -rf "$W"; mkdir -p "$W/home"
python3 -I -B - "$W" <<'PY'
import os, sys
W = sys.argv[1]
def tree(root, n, ext):
    for i in range(n):
        d = os.path.join(root, f"d{i // 100:03d}")
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, f"f{i}{ext}"), "w").write("x\n")
for name, dirs in {"excluded": [".venv/lib/site-packages", ".git/objects"], "entered": [".tools/vendorish"], "plain": []}.items():
    r = os.path.join(W, name)
    os.makedirs(r)
    open(os.path.join(r, "go.mod"), "w").write("module example.com/waybill-fixture-walk\n\ngo 1.22\n")
    open(os.path.join(r, "go.sum"), "w").write("")
    for d in dirs:
        tree(os.path.join(r, d), 25000, ".py" if "venv" in d else ".txt")
PY
for case in plain excluded entered; do
  for bin in "$BASE" "$BRANCH"; do
    for i in 1 2 3; do
      s=$(python3 -I -B -c 'import time;print(time.time())')
      HOME="$W/home" PATH=/usr/bin:/bin "$bin" --offline sbom scan --path "$W/$case" --no-deep-hash \
        --no-deps-dev --no-clearly-defined --format cyclonedx-json --output "$W/out.json" 2>/dev/null
      e=$(python3 -I -B -c 'import time;print(time.time())')
      python3 -I -B -c "print('$case', '$(basename "$bin")', $i, round($e-$s,2))"
    done
  done
done
