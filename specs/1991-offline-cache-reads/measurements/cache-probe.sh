#!/usr/bin/env bash
# Spec 1991 (specify time). Paths name this machine's cached corpus clones under
# ~/.cache/waybill/corpus; re-derive them at plan time.
# Spec 1991 (#2132): does an --offline scan's document depend on waybill's own
# caches? One variable per arm: cold (empty dir) twice, then warm.
# Usage: cache-probe.sh WAYBILL OUT
set -u
WB=$1; ONLY=${3:-}; OUT=$2; rm -rf "${OUT:?}"; mkdir -p "$OUT"
C=$HOME/.cache/waybill/corpus
LOOTBOX=$C/e0d1b75bd913f6b4/2cd7b1e0fde3888593404d1e1842d45e1b62bb6c/repo
AESON=$C/4f7ceb3dcd152cf8/682162c66d26a770fbfb6271c797e646bc5c4f2e/repo
EXPRESS=$C/f12f3d8cb55abc01/e99649895f714c9dc9b3538e2cb0f58954f0ecfa/repo
FLASK=$C/bb69cc12b4b06266/80be49be88b534d2a72ef6bf5ea4aabf89f3305b/repo
COBRA=$C/562b282d59d223ac/a655097faf7d54f78933a815984b9919d51a05d2/repo
E=$OUT/empty; mkdir -p $E/home
# Every cache variable pinned, so each arm varies exactly one.
base_env() {
  echo HOME=$E/home PATH=/usr/bin:/bin:$(dirname "$(command -v go)"):$(dirname "$(command -v cargo)") \
    WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z \
    WAYBILL_STACK_SNAPSHOT_CACHE=$E/stack WAYBILL_NIXPKGS_CACHE=$E/nixpkgs \
    WAYBILL_DEPS_DEV_CACHE_DIR=$E/depsdev WAYBILL_IDENTITY_CACHE_DIR=$E/identity \
    WAYBILL_HACKAGE_URL=http://127.0.0.1:9
}
scan() { # name tree [VAR=value ...] -- extra args
  local name=$1 tree=$2; shift 2; local envs=(); while [ $# -gt 0 ] && [ "$1" != -- ]; do envs+=("$1"); shift; done; [ "${1:-}" = -- ] && shift
  env -i $(base_env) "${envs[@]}" "$WB" --offline sbom scan --path "$tree" --no-deep-hash "$@" \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$name.cdx.json" --output "spdx-2.3-json=$OUT/$name.spdx.json" --output "spdx-3-json=$OUT/$name.spdx3.json" \
    > /dev/null 2> "$OUT/$name.err" || echo "$name: exit $?" >&2
}
# Stack snapshots: the corpus's cache holds the one lootbox pins.
mkdir -p $OUT/stack-warm; cp $HOME/.cache/waybill/corpus-stack-snapshots/* $OUT/stack-warm/
scan stack-cold-1 $LOOTBOX; scan stack-cold-2 $LOOTBOX; scan stack-warm $LOOTBOX WAYBILL_STACK_SNAPSHOT_CACHE=$OUT/stack-warm
# nixpkgs Haskell files: the corpus's cache, on trees whose flake.lock pins a
# revision it holds (aeson pins none: a positive control showed it never reads
# the cache).
MOAT=$C/53983fe1021353b3/d06905558ba68b49b17f36c875e97f7234a9c19b/repo
SLACKWEB=$C/80cc0929cc1aab22/7b46273d3723ba37da26e4c4f7a3c5575ae9e837/repo
for t in moat:$MOAT slackweb:$SLACKWEB; do n=${t%%:*}; tree=${t#*:}
  scan nixpkgs-$n-cold-1 $tree; scan nixpkgs-$n-cold-2 $tree; scan nixpkgs-$n-warm $tree WAYBILL_NIXPKGS_CACHE=$HOME/.cache/waybill/corpus-nixpkgs
done
# deps.dev: warm a cache with one online scan of each tree, then scan offline.
[ -n "$ONLY" ] && [ "$ONLY" != depsdev ] && exit 0
for t in express:$EXPRESS flask:$FLASK cobra:$COBRA; do n=${t%%:*}; tree=${t#*:}; mkdir -p $OUT/depsdev-$n
  env -i $(base_env) WAYBILL_DEPS_DEV_CACHE_DIR=$OUT/depsdev-$n "$WB" sbom scan --path "$tree" --no-deep-hash --no-clearly-defined --output $OUT/depsdev-$n-online.cdx.json > /dev/null 2> $OUT/depsdev-$n-online.err
  scan depsdev-$n-cold-1 $tree; scan depsdev-$n-cold-2 $tree; scan depsdev-$n-warm $tree WAYBILL_DEPS_DEV_CACHE_DIR=$OUT/depsdev-$n
  # Spec 1991: with the opt-in (a binary without the flag fails this row).
  scan depsdev-$n-warm-flag $tree WAYBILL_DEPS_DEV_CACHE_DIR=$OUT/depsdev-$n -- --deps-dev-offline-cache
  echo "depsdev-$n cache files: $(find $OUT/depsdev-$n -type f | wc -l | tr -d ' ')"
done
# Identity corpus: `waybill corpus update` into a cache, then a binary scan.
mkdir -p $OUT/identity-warm $OUT/bin; cp "$WB" $OUT/bin/
env -i $(base_env) WAYBILL_IDENTITY_CACHE_DIR=$OUT/identity-warm "$WB" corpus update > $OUT/identity-update.out 2>&1; echo "corpus update exit=$?"
scan identity-cold-1 $OUT/bin; scan identity-cold-2 $OUT/bin; scan identity-warm $OUT/bin WAYBILL_IDENTITY_CACHE_DIR=$OUT/identity-warm
