#!/usr/bin/env bash
# corpus-regen-matches.sh RUN_ID
#
# Whether HEAD is exactly what a `public-corpus.yml` regeneration run scanned
# plus that run's goldens, so that the run is the corpus evidence for HEAD and
# no second, read-only run is needed. Every condition is checked, and the
# last line says which:
#
#   1. the run completed successfully, in regeneration mode (it uploaded
#      `corpus-goldens-regen`);
#   2. the commit it scanned (its `scanned commit:` line) is an ancestor of
#      HEAD;
#   3. HEAD differs from that commit only under
#      waybill-cli/tests/fixtures/public_corpus/ and specs/;
#   4. the committed fixture directory is byte-identical to the run's
#      artifact (`diff -r`), with no uncommitted change in it.
#
# Exit 0 and `corpus-regen-matches: OK …` only when all four hold; otherwise
# exit 1 naming the first that fails. A run that skipped targets (the heavy
# nix-closure ones) uploads their committed bytes, so the comparison covers
# them too; what it cannot say is that they were scanned.
set -euo pipefail
run=${1:?usage: corpus-regen-matches.sh RUN_ID}
fail() { echo "corpus-regen-matches: FAIL: $*"; exit 1; }
fixtures=waybill-cli/tests/fixtures/public_corpus
cd "$(git rev-parse --show-toplevel)"

state=$(gh run view "$run" --json status,conclusion --jq '.status + " " + .conclusion')
[ "$state" = "completed success" ] || fail "run $run is '$state', not 'completed success'"

scanned=$(gh run view "$run" --log | grep -oE 'scanned commit: [0-9a-f]{40}$' | sort -u | sed 's/scanned commit: //')
[ "$(printf '%s\n' "$scanned" | grep -c .)" = 1 ] || fail "run $run does not name exactly one scanned commit: '${scanned}'"

git merge-base --is-ancestor "$scanned" HEAD || fail "scanned commit $scanned is not an ancestor of HEAD $(git rev-parse HEAD)"

outside=$(git diff --name-only "$scanned" HEAD | grep -vE "^(${fixtures}/|specs/)" || true)
[ -z "$outside" ] || fail "HEAD changes files outside the goldens and specs/ since $scanned: $(echo "$outside" | tr '\n' ' ')"

[ -z "$(git status --porcelain -- "$fixtures")" ] || fail "$fixtures has uncommitted changes"

art=$(mktemp -d)
gh run download "$run" -n corpus-goldens-regen -D "$art" > /dev/null || fail "run $run has no corpus-goldens-regen artifact (not a regeneration run?)"
n=$(find "$art" -type f | wc -l | tr -d ' ')
[ "$n" -gt 0 ] || fail "the artifact of run $run is empty"
diff -r "$art" "$fixtures" > "$art.diff" 2>&1 || fail "the committed goldens differ from run $run's artifact: $(grep -c . "$art.diff") diff line(s), in $art.diff"

echo "corpus-regen-matches: OK HEAD=$(git rev-parse HEAD) run=$run scanned=$scanned files=$n"
