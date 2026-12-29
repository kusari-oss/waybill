#!/usr/bin/env bash
# Spec 2023: how many PRs merged on main changed only docs and spec records,
# by scripts/changed-code.sh's rule. Main lands by squash, so each
# first-parent commit is one PR.
#   specs/2023-ci-docs-only-skip/measurements/docs-only-prs.sh [SINCE]
set -euo pipefail
since=${1:-2026-10-30}
total=0; docs=0
while IFS= read -r c; do
  total=$((total + 1))
  if [ "$(git show --format= --name-only "$c" | bash scripts/changed-code.sh 2>/dev/null)" = code=false ]; then
    docs=$((docs + 1)); git log -1 --format='  %h %s' "$c"
  fi
done < <(git log --first-parent main --since="$since" --format=%H)
echo "$docs of $total PRs merged on main since $since changed only docs and specs"
