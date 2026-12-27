#!/usr/bin/env bash
# The target guard (verify-local step 0), its three cases, in a scratch repo
# with a stub `cargo` so the real target/ is never cleaned:
#   specs/2014-verify-automation/measurements/target-guard-check.sh   (from the repository)
set -uo pipefail
repo_root=$(git rev-parse --show-toplevel)
S=$(mktemp -d)
trap 'rm -rf "$S"' EXIT
mkdir -p "$S/bin"
printf '#!/bin/sh\n[ "$1" = clean ] && rm -rf target && echo "     Removed 1 files, 3.0MiB total"\n' > "$S/bin/cargo"
chmod +x "$S/bin/cargo"
sed -n '/^# 0. The target directory/,/^fi$/p' "$repo_root/scripts/verify-local.sh" > "$S/step0.sh"
for case in "within-limits:40:85" "over-size:0:85" "over-disk:40:1"; do
  IFS=: read -r name gb pct <<< "$case"
  (
    cd "$S" && rm -rf repo && mkdir -p repo/target/debug && cd repo || exit 2
    dd if=/dev/zero of=target/debug/blob bs=1048576 count=3 2>/dev/null
    repo=$PWD V=$PWD/target/verify
    mkdir -p "$V"; summary=$V/summary.txt; : > "$summary"
    note() { echo "$1	$2	$3" >> "$summary"; }
    stop() { echo "STOP $*"; exit 1; }
    export PATH=$S/bin:$PATH WAYBILL_TARGET_MAX_GB=$gb WAYBILL_DISK_MAX_PCT=$pct
    # shellcheck disable=SC1091
    source "$S/step0.sh"
    echo "$name: $(cat "$summary") | files kept: $([ -f target/debug/blob ] && echo yes || echo no) | target/verify: $([ -d target/verify ] && echo yes || echo no)"
  )
done
