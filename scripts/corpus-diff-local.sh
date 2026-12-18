#!/usr/bin/env bash
# What does this branch change in the public corpus goldens? Answered on this
# machine, before the CI corpus run (about 23 min a cycle).
#
#   scripts/corpus-diff-local.sh [BASE_REF] [OUT_DIR]
#
# BASE_REF defaults to the merge base with origin/main. It runs the public
# corpus in regeneration mode twice, at HEAD and at BASE_REF (in a temporary
# worktree), keeps each run's masked goldens
# under OUT_DIR, restores the committed goldens, and lists the golden files
# whose content differs between the two runs.
#
# Why a difference and not a comparison with the committed goldens: run on
# macOS or with a warm ~/.cargo or Go module cache, the corpus does not
# match the Linux CI goldens (the host system is recorded, and local caches
# resolve what CI's empty ones cannot), on main too. Both runs here share
# the host, so those effects cancel, and what remains is the branch's.
# Measured 2026-12-18 on macOS (arm64), warm corpus caches:
#   positive control, b0999a0da (before spec 1978): exactly the two
#     hpack-ogmios goldens CI's regeneration found, with the same change;
#     exit 1, 242 s;
#   negative control, HEAD against itself: nothing differs; exit 0, 194 s.
# Each run's tests take about a minute; the base worktree's build about a
# minute every time (its sources are always new); HEAD's none once built.
#
# Targets a run could not scan (class corpus-infra: a clone, a nixpkgs
# fetch, a nix realise) write no golden, so they would look unchanged. They
# are listed as NOT COVERED, and only CI checks them.
#
# The base run builds in its own target directory, target/corpus-diff-base,
# kept between runs so its builds stay warm. It must not share target/:
# cargo decides whether a workspace crate is fresh by file times, so after a
# worktree build the repository's older sources looked fresh and HEAD
# compiled against the base's waybill-common (found by this script's
# positive control, 2026-12-18).
#
# Exit status: 0 no golden differs, 1 some differ, 2 the check could not run.
# Nothing it writes is to be committed: goldens are regenerated only by
# public-corpus.yml's regen_goldens.
set -euo pipefail

repo=$(git rev-parse --show-toplevel)
cd "$repo"
fixtures=waybill-cli/tests/fixtures/public_corpus
base_ref=${1:-$(git merge-base HEAD origin/main)}
out=${2:-$(mktemp -d "${TMPDIR:-/tmp}/corpus-diff.XXXXXX")}
threads=${CORPUS_DIFF_THREADS:-6}
base_sha=$(git rev-parse --verify "$base_ref^{commit}") || { echo "error: no commit $base_ref" >&2; exit 2; }

if [ -n "$(git status --porcelain -- "$fixtures")" ]; then
  echo "error: $fixtures has uncommitted changes; commit or stash them first" >&2
  exit 2
fi
mkdir -p "$out"

# One regeneration run in $1 building in target directory $3, its goldens
# copied to $out/$2.
regen() {
  local dir=$1 name=$2 target=$3
  ( cd "$dir" && CARGO_TARGET_DIR="$target" WAYBILL_RUN_PUBLIC_CORPUS=1 WAYBILL_UPDATE_PUBLIC_CORPUS_GOLDENS=1 \
      cargo test --test public_corpus --release -- --nocapture --include-ignored --test-threads="$threads" \
      > "$out/$name.log" 2>&1 ) || true
  grep -q '^test result:' "$out/$name.log" || { echo "error: the $name run did not finish; see $out/$name.log" >&2; exit 2; }
  rm -rf "${out:?}/$name"
  cp -R "$dir/$fixtures" "$out/$name"
  git -C "$dir" checkout -q HEAD -- "$fixtures"
  git -C "$dir" clean -fdq -- "$fixtures"
}

echo "HEAD $(git rev-parse --short HEAD) against $(git rev-parse --short "$base_sha"); output in $out"
regen "$repo" head "$repo/target"

wt="$out/base-worktree"
git worktree add -q --detach "$wt" "$base_sha"
trap 'git -C "$repo" worktree remove --force "$wt" 2>/dev/null || true' EXIT
regen "$wt" base "$repo/target/corpus-diff-base"

uncovered=$(cat "$out/head.log" "$out/base.log" | awk '/^class: +corpus-infra/{infra=1; next} infra && /^target:/{print $2; infra=0}' | sort -u)
differs=$(cd "$out/head" && find . -type f | sed 's|^\./||' | sort | while read -r f; do cmp -s "$f" "$out/base/$f" || echo "$f"; done)
only=$(diff <(cd "$out/head" && find . -type f | sort) <(cd "$out/base" && find . -type f | sort) || true)

[ -n "$only" ] && { echo "golden files present in one run only:"; echo "$only"; }
if [ -n "$uncovered" ]; then
  echo "NOT COVERED (could not scan here; CI checks them):"
  echo "$uncovered" | sed 's/^/  /'
fi
if [ -z "$differs" ] && [ -z "$only" ]; then
  echo "no golden differs between HEAD and $(git rev-parse --short "$base_sha")"
  exit 0
fi
echo "goldens that differ (head: $out/head, base: $out/base):"
echo "$differs" | sed 's/^/  /'
exit 1
