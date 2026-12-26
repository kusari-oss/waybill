#!/usr/bin/env bash
# Verify a branch before its PR, unattended: every check the project asks for,
# in order, with one summary.
#
#   scripts/verify-local.sh [BASE_REF]     (or `make verify-local`)
#
# BASE_REF defaults to the merge base with origin/main. Steps:
#
#   1. build HEAD's binary, and BASE_REF's in a worktree (target/verify-base,
#      kept so its builds stay warm);
#   2. the tests near the change: every changed test file's module, and every
#      test whose name holds a changed source file's stem (a cheap first pass,
#      so a predictable failure costs seconds, not a whole gate);
#   3. the gate (`scripts/gate.sh … scripts/pre-pr.sh`, clippy included);
#   4. the local corpus diff (`scripts/corpus-diff-local.sh BASE_REF`);
#   5. the committed fixtures, whole documents, base against head
#      (`scripts/verify/fixture-diff.py`);
#   6. the quality corpus, whole documents, base against head
#      (`scripts/verify/quality-diff.sh`);
#   7. the quality bands with HEAD's binary (`xtask quality`, gated).
#
# A failing step 2 or 3 stops the run: the measurements after it would measure
# code that does not pass. Steps 4 to 7 all run, and 5 and 6 run beside 4.
# Results go to target/verify/; target/verify/summary.txt has one line per
# step, `PASS`, `FAIL` or `DIFFERS`, and the run exits 1 if any step failed.
# Differences in steps 4 to 6 are reported, not failures: whether they were
# predicted is the spec's question (its `predictions.md`).
set -uo pipefail

repo=$(git rev-parse --show-toplevel)
cd "$repo" || exit 2
base_ref=${1:-$(git merge-base HEAD origin/main)}
base_sha=$(git rev-parse --verify "$base_ref^{commit}") || { echo "error: no commit $base_ref" >&2; exit 2; }
head_sha=$(git rev-parse HEAD)
V=$repo/target/verify
rm -rf "${V:?}"
mkdir -p "$V"
summary=$V/summary.txt
: > "$summary"
failed=0

note() { echo "$1	$2	$3" | tee -a "$summary"; }
stop() { note "$1" FAIL "$2"; echo "stopped; see $V" | tee -a "$summary"; exit 1; }

echo "verify-local: HEAD ${head_sha:0:9} against ${base_sha:0:9}; results in $V"

# 1. Binaries.
cargo build -p waybill > "$V/build-head.log" 2>&1 || stop build-head "see build-head.log"
cp target/debug/waybill "$V/head-waybill"
wt=$repo/target/verify-base-worktree
git worktree remove --force "$wt" 2>/dev/null || true
git worktree add -q --detach "$wt" "$base_sha" || stop build-base "worktree"
( cd "$wt" && CARGO_TARGET_DIR="$repo/target/verify-base" cargo build -p waybill ) > "$V/build-base.log" 2>&1 || stop build-base "see build-base.log"
cp "$repo/target/verify-base/debug/waybill" "$V/base-waybill"
git worktree remove --force "$wt"
note build PASS "head ${head_sha:0:9}, base ${base_sha:0:9}"

# 2. The tests near the change.
filters=()
while IFS= read -r f; do
  case "$f" in
    waybill-cli/tests/*.rs) m=$(basename "$f" .rs); [ "$m" != it ] && [ "$m" != common ] && filters+=("test(/^$m::/)") ;;
    waybill-cli/src/*.rs) s=$(basename "$f" .rs); [ "$s" != mod ] && [ "$s" != lib ] && [ "$s" != main ] && filters+=("test(/$s/)") ;;
  esac
done < <(git diff --name-only "$base_sha" HEAD)
if [ "${#filters[@]}" -gt 0 ]; then
  expr=$(IFS='|'; echo "${filters[*]}" | sed 's/|/ | /g')
  cargo nextest run -p waybill --no-fail-fast --color never --lib --bins --test it -E "$expr" > "$V/near.log" 2>&1
  line=$(grep -E '^ +Summary \[' "$V/near.log" | tail -1)
  if grep -qE '^ +Summary \[.* [1-9][0-9]* failed' "$V/near.log" || [ -z "$line" ]; then
    stop near-tests "${line:-no Summary line; see near.log}"
  fi
  # A positive signal: the Summary names at least one passed test. A filter
  # that matched nothing verified nothing, and says so; the gate runs every test.
  if echo "$line" | grep -qE ' [1-9][0-9]* passed'; then
    note near-tests PASS "$(echo "$line" | sed 's/^ *//')"
  else
    note near-tests EMPTY "the filter matched no test: $(echo "$line" | sed 's/^ *//')"
  fi
else
  note near-tests PASS "no changed source or test file"
fi

# 3. The gate.
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh > "$V/gate.out" 2>&1
gate=$?
line=$(grep -E '^ +Summary \[' target/gate/prepr.log | tail -1 | sed 's/^ *//')
[ "$gate" -eq 0 ] || stop gate "${line:-see target/gate/prepr.log}"
note gate PASS "$line"

# 4 to 6. Measurements, 5 and 6 beside 4.
python3 -I scripts/verify/fixture-diff.py "$V/base-waybill" "$V/head-waybill" waybill-cli/tests/fixtures "$V/fixtures" > "$V/fixtures.out" 2>&1 &
fx=$!
scripts/verify/quality-diff.sh "$V/base-waybill" "$V/head-waybill" "$V/quality" > "$V/quality.out" 2>&1 &
qd=$!
scripts/corpus-diff-local.sh "$base_sha" "$V/corpus" > "$V/corpus.out" 2>&1
case $? in
  0) note corpus-diff PASS "$(grep -E '^no golden differs' "$V/corpus.out")" ;;
  1) note corpus-diff DIFFERS "$(grep -cE '^  ' "$V/corpus.out") line(s); see corpus.out" ;;
  *) note corpus-diff FAIL "see corpus.out"; failed=1 ;;
esac
if wait $fx; then
  changed=$(grep -c '^==' "$V/fixtures/changed.txt" 2>/dev/null)
  changed=${changed:-0}
  scanned=$(grep -oE '^[0-9]+ directories scanned' "$V/fixtures.out" | cut -d' ' -f1)
  if [ "${scanned:-0}" -eq 0 ]; then note fixtures FAIL "no directory scanned; see fixtures.out"; failed=1
  elif [ "$changed" -eq 0 ]; then note fixtures PASS "$(cat "$V/fixtures.out"); 0 changed"
  else note fixtures DIFFERS "$(cat "$V/fixtures.out"); $changed changed; see fixtures/changed.txt"; fi
else note fixtures FAIL "see fixtures.out"; failed=1; fi
if wait $qd; then
  moved=$(grep -c ' DIFFERS' "$V/quality.out")
  moved=${moved:-0}
  same=$(grep -c ' same$' "$V/quality.out")
  if [ "${same:-0}" -eq 0 ] && [ "$moved" -eq 0 ]; then note quality-diff FAIL "no target compared; see quality.out"; failed=1
  elif [ "$moved" -eq 0 ]; then note quality-diff PASS "$same targets, all same"
  else note quality-diff DIFFERS "$moved target(s); see quality.out"; fi
else note quality-diff FAIL "see quality.out"; failed=1; fi

# 7. The bands.
if cargo run -q -p xtask -- quality --waybill-bin "$V/head-waybill" --output "$V/bands.md" > "$V/bands.out" 2>&1 \
    && grep -qE '^No violations' "$V/bands.out"; then
  note bands PASS "$(grep -E '^No violations' "$V/bands.out" | cut -c1-200)"
else
  violations=$(grep -cE 'expected .* observed' "$V/bands.out")
  unmeasured=$(grep -c 'UNMEASURABLE' "$V/bands.out")
  if [ "${violations:-0}" -eq 0 ] && [ "${unmeasured:-0}" -gt 0 ]; then
    # Not a band failure: a target this host could not measure, which CI's
    # quality run measures from a fresh clone.
    note bands UNMEASURED "$unmeasured target(s) not measured here, 0 violations; see bands.out"; failed=1
  else
    note bands FAIL "${violations:-0} violation(s); see bands.out"; failed=1
  fi
fi

[ "$(git rev-parse HEAD)" = "$head_sha" ] || { note head FAIL "HEAD moved during the run"; failed=1; }
echo "summary: $summary"
exit $failed
