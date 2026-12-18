#!/usr/bin/env bash
# Spec 1975 (T018): wall time of a default scan of the #2035 reproduction
# (kubernetes hack/tools/golangci-lint, a Go workspace, with go on PATH),
# main against the branch, 3 runs each, alternating. Each run scans a fresh
# copy, so main's go.work.sum write does not carry over.
#   timing.sh <work-dir> <main-binary> <branch-binary> <kubernetes files>
set -euo pipefail
W=$1; MAIN=$2; BRANCH=$3; K8S=$4
rm -rf "$W"; mkdir -p "$W/home" "$W/out"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export GOMODCACHE="$(go env GOMODCACHE)" GOPATH="$(go env GOPATH)"
order=(main branch main branch main branch)
for i in "${!order[@]}"; do
  arm=${order[$i]}; bin=$MAIN; [ "$arm" = branch ] && bin=$BRANCH
  t="$W/tree-$i"; cp -R "$K8S" "$t"
  s=$(python3 -I -B -c 'import time;print(time.time())')
  HOME="$W/home" "$bin" sbom scan --path "$t" --no-deep-hash --no-deps-dev --no-clearly-defined \
    --format cyclonedx-json --output "$W/out/$i.json" > /dev/null 2>&1
  e=$(python3 -I -B -c 'import time;print(time.time())')
  python3 -I -B -c "print('$arm', $i, '$(basename "$bin")', round($e-$s, 3))"
done
