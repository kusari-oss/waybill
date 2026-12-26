#!/usr/bin/env bash
# Verify an open PR's head, unattended, in the order the project asks:
#
#   scripts/verify-pr.sh <PR>               (or `make verify-pr PR=<n>`)
#
#   1. the local checkout must be the PR's head (nothing here builds anything
#      else);
#   2. a dry-run review, `swansong pr review <PR> --no-push` (no touch);
#   3. the spec's mutations, `specs/<branch>/measurements/mutations/mutations.py`,
#      through `scripts/verify/mutate.py`, when the spec has them;
#   4. one corpus regeneration run (`public-corpus.yml`, `regen_goldens=true`)
#      and one quality run (`quality-corpus.yml`), both dispatched with
#      `-f branch=` (main's copy of each workflow) and watched to the end;
#   5. `scripts/corpus-regen-matches.sh <run>`, and the quality run's
#      `scanned commit:` line, each against the head;
#   6. the PR's checks.
#
# A surviving mutation stops the run before step 4: its test is a new commit,
# and a corpus run is evidence only for the head it scanned. Goldens the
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
stop() { note "$1" FAIL "$2"; echo "stopped; see $V" | tee -a "$summary"; exit 1; }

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

# 2. Dry-run review.
swansong pr review "$pr" --no-push > "$V/review.out" 2>&1 || stop review "see review.out"
review=$(grep -E 'finding\(s\) over' "$V/review.out" | sed 's/\x1b\[[0-9;]*m//g; s/^ *//')
findings=$(echo "$review" | grep -oE '^[0-9]+')
# A finding is answered by a change, a new commit, so nothing after this step
# would be evidence for the head that lands.
[ "${findings:-x}" = 0 ] || stop review "${review:-no findings line; see review.out}"
note review PASS "$review"
echo "- **Dry-run review:** $review" >> "$lines"

# 3. Mutations.
# The spec's directory is the branch's name, with or without its number
# (`specs/2014-verify-automation` for branch `verify-automation`).
mdir=specs/$branch/measurements/mutations
for d in specs/[0-9]*-"$branch"; do [ -f "$d/measurements/mutations/mutations.py" ] && mdir=$d/measurements/mutations; done
if [ -f "$mdir/mutations.py" ]; then
  python3 -I scripts/verify/mutate.py "$mdir" "$V/mutations"
  rc=$?
  [ "$(git rev-parse HEAD)" = "$head" ] && [ -z "$(git status --porcelain --untracked-files=no)" ] || stop mutations "the tree changed under the mutations"
  total=$(wc -l < "$V/mutations/results.tsv" | tr -d ' ')
  killed=$(grep -c $'\tKILLED\t' "$V/mutations/results.tsv")
  [ "$rc" -eq 0 ] || stop mutations "$killed of $total killed; see mutations/results.tsv"
  note mutations PASS "$killed of $total killed"
  echo "- **Mutations** (\`$mdir/\`): $killed of $total KILLED." >> "$lines"
else
  note mutations PASS "none ($mdir/mutations.py absent)"
fi

# 4. Corpus regeneration and quality, on the head.
since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
# `-f branch=` names what is scanned; no `--ref`, so main's copy of the
# workflow runs (refreshing-corpus-goldens.md), not one the PR can edit.
gh workflow run public-corpus.yml -f branch="$branch" -f regen_goldens=true > "$V/dispatch.log" 2>&1 || stop corpus "dispatch failed: $(grep -v '^$' "$V/dispatch.log" | sed -n 1p | cut -c1-160)"
gh workflow run quality-corpus.yml -f branch="$branch" >> "$V/dispatch.log" 2>&1 || stop quality "dispatch failed: $(grep -v '^$' "$V/dispatch.log" | tail -1 | cut -c1-160)"
run_of() {
  local wf=$1 id=""
  for _ in $(seq 1 30); do
    # Dispatched from main, so the run is listed under main. The first one
    # since our dispatch is ours; steps 5 check what each actually scanned.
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

# 5. The regeneration run matches the head.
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

# 6. The PR's checks, once none is pending.
for _ in $(seq 1 60); do
  states=$(gh pr checks "$pr" --json state -q '[.[].state] | group_by(.) | map("\(.[0])=\(length)") | join(" ")')
  case "$states" in *PENDING*|*IN_PROGRESS*|*QUEUED*|"") sleep 120 ;; *) break ;; esac
done
if echo "$states" | grep -qE 'FAILURE|CANCELLED|PENDING|IN_PROGRESS|QUEUED'; then
  note checks FAIL "$states"; failed=1
else
  note checks PASS "$states"
fi

[ "$(git rev-parse HEAD)" = "$head" ] || { note head FAIL "HEAD moved during the run"; failed=1; }
echo "summary: $summary; PR lines: $lines"
exit $failed
