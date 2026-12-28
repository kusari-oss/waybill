#!/usr/bin/env bash
# Verify a branch before its PR, unattended: every check the project asks for,
# in order, with one summary.
#
#   scripts/verify-local.sh [BASE_REF]     (or `make verify-local`)
#
# BASE_REF defaults to the merge base with origin/main. Before the steps, a
# target/ over WAYBILL_TARGET_MAX_GB (default 40) or a disk over
# WAYBILL_DISK_MAX_PCT full (default 85) is cleaned (`cargo clean`): a large
# target/ slows every build and test, and a full disk breaks them (it reached
# 129 GB and the disk 99% on 2026-12-26). Steps, cheapest first (spec 2022):
#
#   0b. the static checks: homoglyphs, walker audit, held temp paths and test
#      hygiene, in seconds and before any build;
#   1. build HEAD's binary, and BASE_REF's in a worktree (target/verify-base,
#      kept so its builds stay warm, unless step 0 cleaned target/);
#   2. the tests near the change: every changed test file's module, and every
#      test whose name holds a changed source file's stem (a cheap first pass,
#      so a predictable failure costs seconds, not a whole gate);
#   3. the spec's mutations (`specs/<branch>/measurements/mutations/mutations.py`,
#      through `scripts/verify/mutate.py`), when the spec has them: before the
#      gate, so a surviving mutation is found without it;
#   4. the gate (`scripts/gate.sh … scripts/pre-pr.sh`, clippy included), then
#      the integration tests' scan budget: how often each ran waybill
#      (`scripts/verify/scan-budget.py`, `waybill-cli/tests/scan-budget.tsv`);
#   5. the local corpus diff (`scripts/corpus-diff-local.sh BASE_REF`);
#   6. the committed fixtures, whole documents, base against head
#      (`scripts/verify/fixture-diff.py`);
#   7. the quality corpus, whole documents, base against head
#      (`scripts/verify/quality-diff.sh`);
#   8. the quality bands with HEAD's binary (`xtask quality`, gated).
#
# Verification is linear (docs/development/verify.md): each step runs on a
# tree nothing after it will change. So a failing step 0b to 4 stops the run:
# a failing test or a surviving mutation is answered by a commit, and every
# measurement after it would be of a tree that is about to change. The
# mutations run alone, since they and the corpus diff both build target/debug.
# Steps 5 to 8 all run, and 6 and 7 run beside 5.
# Results go to target/verify/; target/verify/summary.txt has one line per
# step, `PASS`, `FAIL` or `DIFFERS`, with the step's duration last, and the run
# exits 1 if any step failed.
# Differences in steps 5 to 7 are reported, not failures: whether they were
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

# Spec 2022 (FR-008): the fourth field is the step's duration in seconds,
# from `step_start` (verify-pr reads fields 1 to 3).
step_t0=$SECONDS
step_start() { step_t0=$SECONDS; }
note() { echo "$1	$2	$3	$((SECONDS - step_t0))s" | tee -a "$summary"; }
stop() { note "$1" FAIL "$2"; echo "stopped; see $V" | tee -a "$summary"; exit 1; }

echo "verify-local: HEAD ${head_sha:0:9} against ${base_sha:0:9}; results in $V"

# 0. The target directory's size and the disk's room. Measured before any
# build; the clean keeps target/verify (this run's results) by recreating it.
max_gb=${WAYBILL_TARGET_MAX_GB:-40}
max_pct=${WAYBILL_DISK_MAX_PCT:-85}
target_gb=$(( $(du -sk "$repo/target" 2>/dev/null | cut -f1) / 1048576 ))
disk_pct=$(df -Pk "$repo" | awk 'NR == 2 { sub("%", "", $5); print $5 }')
if [ "$target_gb" -ge "$max_gb" ] || [ "${disk_pct:-0}" -ge "$max_pct" ]; then
  cargo clean > "$repo/target-clean.log" 2>&1 || stop target "cargo clean failed; see target-clean.log"
  mkdir -p "$V"
  : > "$summary"
  mv "$repo/target-clean.log" "$V/target-clean.log"
  note target CLEANED "target/ was ${target_gb} GB, disk ${disk_pct}% full (limits ${max_gb} GB, ${max_pct}%); $(tail -1 "$V/target-clean.log" | sed 's/^ *//')"
else
  note target PASS "target/ ${target_gb} GB, disk ${disk_pct}% full (limits ${max_gb} GB, ${max_pct}%)"
fi

# 0b. The static checks, cheapest first (spec 2022): seconds, no toolchain.
# pre-pr.sh runs them again inside the gate, where CI runs them too.
step_start
for check in "python3 scripts/check-homoglyphs.py" "bash scripts/check-walker-audit.sh" \
    "python3 -I -B scripts/check-held-temp-paths.py" "python3 -I -B scripts/check-test-hygiene.py"; do
  $check >> "$V/static.log" 2>&1 || stop static "$check failed; see static.log"
done
note static PASS "homoglyphs, walker audit, held temp paths, test hygiene"

# 1. Binaries.
step_start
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
step_start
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
  # Spec 2022: what the local run caught, for later decisions about tests.
  python3 -I scripts/verify/record-failures.py near-tests "$V/near.log" "$head_sha" >> "$V/ledger.out" 2>&1 || true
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

# 3. Mutations, before the gate (spec 2022): they need only the near
# tests, so a surviving one is found without the gate first. The spec's directory is the branch's name, with or without
# its number (`specs/2014-verify-automation` for branch `verify-automation`).
branch=$(git rev-parse --abbrev-ref HEAD)
mdir=specs/$branch/measurements/mutations
for d in specs/[0-9]*-"$branch"; do [ -f "$d/measurements/mutations/mutations.py" ] && mdir=$d/measurements/mutations; done
step_start
if [ -f "$mdir/mutations.py" ]; then
  before=$(git status --porcelain; git diff | git hash-object --stdin)
  python3 -I scripts/verify/mutate.py "$mdir" "$V/mutations" > "$V/mutations.out" 2>&1
  rc=$?
  after=$(git status --porcelain; git diff | git hash-object --stdin)
  [ "$before" = "$after" ] || stop mutations "the tree changed under the mutations"
  total=$(wc -l < "$V/mutations/results.tsv" | tr -d ' ')
  killed=$(grep -c $'\tKILLED\t' "$V/mutations/results.tsv")
  [ "$rc" -eq 0 ] || stop mutations "$killed of $total killed; see mutations/results.tsv"
  note mutations PASS "$killed of $total killed ($mdir)"
else
  note mutations PASS "none ($mdir/mutations.py absent)"
fi

# 4. The gate, then the integration tests' scan budget (spec 2022 FR-006):
# how often each ran waybill, as the gate's debug waybill recorded it.
step_start
rm -rf "$repo/target/invocation-count"
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh > "$V/gate.out" 2>&1
gate=$?
python3 -I scripts/verify/record-failures.py gate target/gate/prepr.log "$head_sha" >> "$V/ledger.out" 2>&1 || true
line=$(grep -E '^ +Summary \[' target/gate/prepr.log | tail -1 | sed 's/^ *//')
[ "$gate" -eq 0 ] || stop gate "${line:-see target/gate/prepr.log}"
note gate PASS "$line"
step_start
if python3 -I scripts/verify/scan-budget.py target/invocation-count > "$V/budget.out" 2>&1; then
  note budget PASS "$(tail -1 "$V/budget.out")"
else
  stop budget "$(grep -c . "$V/budget.out") line(s); see budget.out"
fi

# 5 to 7. Measurements, 6 and 7 beside 5.
step_start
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

# 8. The bands.
step_start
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
