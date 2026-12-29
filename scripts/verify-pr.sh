#!/usr/bin/env bash
# Verify an open PR's head, unattended, in the order the project asks:
#
#   scripts/verify-pr.sh <PR>               (or `make verify-pr PR=<n>`)
#
#   1. the local checkout must be the PR's head, and `make verify-local` must
#      have passed on that same head (its target/verify/summary.txt), mutations
#      included;
#   then a dry-run review, `swansong pr review <PR> --no-push` (no touch),
#   starts in the background and is read after step 4: it reads the head that
#   will land, which nothing below changes;
#   2. one corpus regeneration run (`public-corpus.yml`, `regen_goldens=true`)
#      and one quality run (`quality-corpus.yml`), both dispatched with
#      `-f branch=` (main's copy of each workflow) and watched to the end.
#      The three heavy nix-closure targets run only with
#      WAYBILL_NIX_CLOSURES=always, for a branch that changes the Nix or
#      Haskell readers; otherwise the next nightly run on main checks them;
#   3. `scripts/corpus-regen-matches.sh <run>`, and the quality run's
#      `scanned commit:` line, each against the head;
#   4. the PR's checks.
#
# Verification is linear (docs/development/verify.md): each step runs on a
# tree nothing after it will change. A failure at any step is answered by a
# commit, which restarts at `make verify-local`, so the run stops there and
# nothing after it runs; the review's result is reported with that failure,
# so one round answers both. The review starts only once verify-local passed
# on the head, so it reads the tree, its tasks and its measurements as they
# will land. It used to run after step 4, which put its 4 minutes after the
# last check (spec 2014, amendment of 2026-12-29). Goldens the
# regeneration run changed are not installed here; the run says so, and
# `corpus-regen-matches.sh` fails until they are (see
# docs/development/refreshing-corpus-goldens.md).
#
# Results go to target/verify-pr/; target/verify-pr/pr-lines.md holds the
# measured lines for the PR body, each quoting its tool's own output. Exits 1
# if any step failed.
set -uo pipefail

pr=${1:?usage: scripts/verify-pr.sh <PR>}
repo=$(git rev-parse --show-toplevel)
cd "$repo" || exit 2
V=$repo/target/verify-pr
rm -rf "${V:?}"
mkdir -p "$V"
summary=$V/summary.txt
lines=$V/pr-lines.md
: > "$summary"
: > "$lines"
failed=0
note() { echo "$1	$2	$3" | tee -a "$summary"; }
review_pid=
# The review's line, once it finishes; a finding fails the run, and is
# answered by a commit, which restarts at verify-local.
review_collect() {
  [ -n "$review_pid" ] || return 0
  wait "$review_pid"; local rc=$?; review_pid=
  local review findings
  review=$(grep -E 'finding\(s\) over' "$V/review.out" | sed 's/\x1b\[[0-9;]*m//g; s/^ *//')
  findings=$(echo "$review" | grep -oE '^[0-9]+')
  if [ "$rc" -eq 0 ] && [ "${findings:-x}" = 0 ]; then
    note review PASS "$review"; echo "- **Dry-run review:** $review" >> "$lines"
  else
    note review FAIL "${review:-exit $rc, no findings line; see review.out}"; failed=1
  fi
}
stop() { note "$1" FAIL "$2"; review_collect; echo "stopped; see $V" | tee -a "$summary"; exit 1; }

# 1. The head.
# Right after a push, GitHub may still report the previous head; wait for it.
for _ in 1 2 3 4 5 6; do
  read -r branch head < <(gh pr view "$pr" --json headRefName,headRefOid -q '.headRefName+" "+.headRefOid')
  [ "${head:-}" = "$(git rev-parse HEAD)" ] && break
  sleep 20
done
[ -n "${head:-}" ] || stop head "PR $pr not found"
[ "$(git rev-parse HEAD)" = "$head" ] || stop head "local HEAD $(git rev-parse --short HEAD) is not PR $pr's head ${head:0:9}"
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop head "uncommitted changes"
note head PASS "$branch @ ${head:0:9}"

# verify-local on this head, every step passed. Bands a host could not
# measure are left to step 2's quality run, which measures every target.
local_sum=$repo/target/verify/summary.txt
[ -f "$local_sum" ] || stop verify-local "no $local_sum; run make verify-local on ${head:0:9} first"
grep -qE "^build	PASS	head ${head:0:9}," "$local_sum" || stop verify-local "its summary is not for ${head:0:9}: $(grep -E '^build	' "$local_sum")"
bad=$(grep -vE '^[a-z-]+	(PASS|DIFFERS)	|^bands	UNMEASURED	|^target	CLEANED	|^summary:' "$local_sum")
[ -z "$bad" ] || stop verify-local "$(echo "$bad" | tr '\n' ';' | cut -c1-200)"
grep -qE '^mutations	PASS	' "$local_sum" || stop verify-local "it has no mutations step (an older verify-local?)"
note verify-local PASS "$(grep -E '^gate	' "$local_sum" | cut -f3)"
echo "- **\`make verify-local\` on \`${head:0:9}\`:** gate \`$(grep -E '^gate	' "$local_sum" | cut -f3)\`; mutations: $(grep -E '^mutations	' "$local_sum" | cut -f3)." >> "$lines"

# The dry-run review, beside steps 2 to 4 and read after them.
swansong pr review "$pr" --no-push > "$V/review.out" 2>&1 &
review_pid=$!

# 2. Corpus regeneration and quality, on the head.
since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
# `-f branch=` names what is scanned; no `--ref`, so main's copy of the
# workflow runs (refreshing-corpus-goldens.md), not one the PR can edit.
nix_closures=${WAYBILL_NIX_CLOSURES:-auto}
case "$nix_closures" in auto|always) ;; *) stop corpus "WAYBILL_NIX_CLOSURES must be auto or always, not $nix_closures" ;; esac
gh workflow run public-corpus.yml -f branch="$branch" -f regen_goldens=true -f nix_closures="$nix_closures" > "$V/dispatch.log" 2>&1 || stop corpus "dispatch failed: $(grep -v '^$' "$V/dispatch.log" | sed -n 1p | cut -c1-160)"
gh workflow run quality-corpus.yml -f branch="$branch" >> "$V/dispatch.log" 2>&1 || stop quality "dispatch failed: $(grep -v '^$' "$V/dispatch.log" | tail -1 | cut -c1-160)"
run_of() {
  local wf=$1 id=""
  for _ in $(seq 1 30); do
    # Dispatched from main, so the run is listed under main. The first one
    # since our dispatch is ours; step 3 checks what each actually scanned.
    id=$(gh run list --workflow "$wf" --event workflow_dispatch --json databaseId,createdAt \
      -q "[.[] | select(.createdAt >= \"$since\")] | sort_by(.createdAt) | first | .databaseId // empty")
    [ -n "$id" ] && break
    sleep 20
  done
  echo "$id"
}
corpus_run=$(run_of public-corpus.yml)
quality_run=$(run_of quality-corpus.yml)
[ -n "$corpus_run" ] && [ -n "$quality_run" ] || stop dispatch "a dispatched run did not appear"
# `gh run watch` polls every 3 s by default, which met GitHub's per-user rate
# limit (HTTP 403) on 2026-12-26 beside other polling; 60 s is enough for runs
# that take 10 to 25 minutes.
gh run watch "$corpus_run" --exit-status --interval 60 > /dev/null 2>&1; corpus_rc=$?
gh run watch "$quality_run" --exit-status --interval 60 > /dev/null 2>&1; quality_rc=$?

# 3. The regeneration run matches the head.
matches=$(scripts/corpus-regen-matches.sh "$corpus_run" 2>&1 | grep -E '^corpus-regen-matches:')
if [ "$corpus_rc" -eq 0 ] && echo "$matches" | grep -q ': OK '; then
  note corpus PASS "$matches"
  echo "- **Corpus:** regeneration run $corpus_run on \`${head:0:9}\`: \`$matches\`" >> "$lines"
else
  note corpus FAIL "run $corpus_run exit $corpus_rc; ${matches:-no corpus-regen-matches line}"; failed=1
fi
gh run view "$quality_run" --log > "$V/quality.log" 2>/dev/null
qline=$(grep -oE 'No violations\. Every measured value is inside its authored range \(or unranged\)\.' "$V/quality.log" | sort -u)
qsha=$(grep -oE 'scanned commit: [0-9a-f]{40}' "$V/quality.log" | sed -n 1p | cut -d' ' -f3)
if [ "$qsha" != "$head" ]; then
  note quality FAIL "run $quality_run scanned ${qsha:-an unknown commit}, not ${head:0:9}"; failed=1
elif [ "$quality_rc" -eq 0 ] && [ -n "$qline" ]; then
  note quality PASS "run $quality_run: $qline"
  echo "- **Quality dispatch:** run $quality_run on \`${head:0:9}\`: \`$qline\`" >> "$lines"
else
  note quality FAIL "run $quality_run exit $quality_rc"; failed=1
fi

# 4. The PR's checks, once none is pending.
for _ in $(seq 1 60); do
  states=$(gh pr checks "$pr" --json state -q '[.[].state] | group_by(.) | map("\(.[0])=\(length)") | join(" ")')
  case "$states" in *PENDING*|*IN_PROGRESS*|*QUEUED*|"") sleep 120 ;; *) break ;; esac
done
if echo "$states" | grep -qE 'FAILURE|CANCELLED|PENDING|IN_PROGRESS|QUEUED'; then
  note checks FAIL "$states"; failed=1
else
  note checks PASS "$states"
fi

[ "$(git rev-parse HEAD)" = "$head" ] || stop head "HEAD moved during the run"
review_collect
[ "$failed" -eq 0 ] || { echo "stopped; see $V" | tee -a "$summary"; exit 1; }

echo "summary: $summary; PR lines: $lines"
exit 0
