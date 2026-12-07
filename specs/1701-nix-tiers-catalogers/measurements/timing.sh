#!/usr/bin/env bash
# Spec 1701 (FR-006, FR-013): scan time of a full `--nix-closure` scan
# through a stub `nix`, one binary against another, and the `nix` calls
# each makes.
#
#   timing.sh --tree <dir> <derivations>
#       Writes <dir>/project (the closure suites' Haskell flake project,
#       copied) and <dir>/closure.json: a synthetic `nix derivation show`
#       closure of <derivations> derivations (each depends on up to three
#       earlier ones, and the root on every tenth), in the shape of
#       `tests/fixtures/nix_closure_members/member_roles.json`. No committed
#       closure is larger than 7 KB, and no CI capture is still stored.
#
#   timing.sh <binary A> <binary B> <runs> <dir>
#       Alternates A and B <runs> times each (one uncounted warm-up),
#       printing min / median / max seconds, and saves each binary's `nix`
#       call log of its last run to <dir>/calls-A.log and calls-B.log.
#
# A real `nix` is never run: the stub is first on PATH and the rest of PATH
# is /usr/bin:/bin.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)

if [ "${1:-}" = "--tree" ]; then
  dir=$2; n=$3
  mkdir -p "$dir/project/src"
  src="$repo/waybill-cli/tests/fixtures/closure_role_scope/project"
  for f in flake.nix flake.lock waybill-fixture-roleproj.cabal src/Main.hs src/Lib.hs; do
    cp "$src/$f" "$dir/project/$f"
  done
  python3 -I -B - "$dir/closure.json" "$n" <<'PY'
import json, sys
out, n = sys.argv[1], int(sys.argv[2])
def drv(i):
    return f"/nix/store/{i:032d}"[:43] + f"-waybill-fixture-pkg{i}-1.{i % 7}.drv"
derivations = {}
for i in range(n):
    deps = [j for j in (i - 1, i - 7, i - 31) if j >= 0]
    derivations[drv(i)] = {
        "name": f"waybill-fixture-pkg{i}-1.{i % 7}",
        "env": {"pname": f"waybill-fixture-pkg{i}", "version": f"1.{i % 7}", "out": f"/nix/store/o-pkg{i}"},
        "outputs": {"out": {"path": f"/nix/store/o-pkg{i}"}},
        "inputs": {"drvs": {drv(j): {"dynamicOutputs": {}, "outputs": ["out"]} for j in deps}},
    }
root = "/nix/store/" + "a" * 32 + "-waybill-fixture-app-2.0.drv"
derivations[root] = {
    "name": "waybill-fixture-app-2.0",
    "env": {"pname": "waybill-fixture-app", "version": "2.0", "out": "/nix/store/o-app"},
    "outputs": {"out": {"path": "/nix/store/o-app"}},
    "inputs": {"drvs": {drv(j): {"dynamicOutputs": {}, "outputs": ["out"]} for j in range(0, n, 10)}},
}
json.dump({"derivations": derivations, "version": 4}, open(out, "w"))
PY
  exit 0
fi

a=$1; b=$2; runs=$3; dir=$4
stub_dir=$(mktemp -d)
cache=$(mktemp -d)
rev=a799d3e3886da994fa307f817a6bc705ae538eeb
mkdir -p "$cache/$rev"
echo '{ }' > "$cache/$rev/hackage-packages.nix"
for s in 9.4.x 9.6.x 9.8.x 9.10.x 9.12.x; do echo '{ }' > "$cache/$rev/configuration-ghc-$s.nix"; done
write_stub() { # <log>
  cat > "$stub_dir/nix" <<EOF
#!/bin/sh
echo "\$*" >> '$1'
case "\$*" in
  "config show"*) echo 'allow-dirty = true'; echo 'allow-import-from-derivation = false' ;;
  *builtins.currentSystem*) printf '%s' 'aarch64-darwin' ;;
  "derivation show"*"#packages.aarch64-darwin.default") cat '$dir/closure.json' ;;
  *"#packages.aarch64-darwin") echo '["default"]' ;;
  *"#packages") echo '["aarch64-darwin"]' ;;
  *) echo 'stub nix: unhandled invocation' >&2; exit 1 ;;
esac
EOF
  chmod 755 "$stub_dir/nix"
}
one() { # <binary> <log>
  local out; out=$(mktemp -d)
  : > "$2"; write_stub "$2"
  local start end
  start=$(python3 -I -B -c 'import time; print(time.time())')
  HOME="$out" PATH="$stub_dir:/usr/bin:/bin" WAYBILL_NIXPKGS_CACHE="$cache" \
    WAYBILL_HACKAGE_URL=http://127.0.0.1:9 \
    "$1" sbom scan --path "$dir/project" --no-deep-hash --no-deps-dev --no-clearly-defined \
    --nix-closure --root-name waybill-fixture-root --root-version 1 \
    --output "cyclonedx-json=$out/o.json" >/dev/null 2>"$out/err" || { echo "scan failed: $(tail -2 "$out/err")" >&2; exit 1; }
  end=$(python3 -I -B -c 'import time; print(time.time())')
  python3 -I -B -c "print(f'{$end - $start:.3f}')"
  rm -rf "$out"
}
stats() { python3 -I -B -c 'import sys,statistics as s; v=sorted(float(x) for x in sys.argv[1:]); print(f"min {v[0]:.3f}  median {s.median(v):.3f}  max {v[-1]:.3f}  n={len(v)}")' "$@"; }
one "$a" "$dir/warm.log" >/dev/null
ta=(); tb=()
for _ in $(seq 1 "$runs"); do
  ta+=("$(one "$a" "$dir/calls-A.log")")
  tb+=("$(one "$b" "$dir/calls-B.log")")
done
sed -i.bak "s#$dir#<dir>#g" "$dir/calls-A.log" "$dir/calls-B.log" && rm -f "$dir"/calls-*.log.bak
echo "tree: $(basename "$dir") ($(python3 -I -B -c "import json;print(len(json.load(open('$dir/closure.json'))['derivations']))") derivations)"
echo "  A: $(stats "${ta[@]}")"
echo "  B: $(stats "${tb[@]}")"
echo "  nix calls: A $(wc -l < "$dir/calls-A.log"), B $(wc -l < "$dir/calls-B.log"), identical as multisets: $(cmp -s <(sort "$dir/calls-A.log") <(sort "$dir/calls-B.log") && echo yes || echo no)"
rm -rf "$stub_dir" "$cache"
