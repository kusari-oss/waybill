#!/usr/bin/env bash
set -euo pipefail
S=$1; REPO=/Users/mlieberman/Projects/mikebom; SDK=/private/tmp/claude-501/-Users-mlieberman-Projects-mikebom/2a3e8b8d-23e6-4a15-b852-7b48eb53d038/scratchpad/rocm-local/vol/sdk
for side in base branch; do
  wt=$S/wt-$side
  if [ $side = base ]; then git -C $REPO worktree add -q --detach $wt d26b5360; else git -C $REPO worktree add -q --detach $wt HEAD; cp -R $REPO/waybill-cli/src/. $wt/waybill-cli/src/; fi
  python3 -I -B $S/probe.py $wt/waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs
  (cd $wt && CARGO_TARGET_DIR=$S/target cargo build --release -p waybill --color never 2>&1 | grep -E "^error" || true)
  (cd $S && $S/target/release/waybill sbom scan --path $SDK --format cyclonedx-json --offline --output cyclonedx-json=$S/$side.cdx.json 2>&1 | grep PROBE1711E | sed 's/.*PROBE1711E //' | sort > $S/$side.txt)
  wc -l < $S/$side.txt
  git -C $REPO worktree remove --force $wt
done
