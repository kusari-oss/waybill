#!/usr/bin/env bash
# Set the workspace version (#1133, spec 1691).
#
# Usage: scripts/release-bump.sh NEW_VERSION
#
# A version bump is three files:
#   1. Cargo.toml: [workspace.package] version;
#   2. Cargo.lock: the workspace crates only (`--workspace`), because a
#      version bump must not upgrade dependencies;
#   3. waybill-ebpf/Cargo.lock: the kernel crate is its own workspace with
#      waybill-common as a path dependency. It is updated with the root
#      toolchain (`+<channel>` overrides waybill-ebpf/rust-toolchain.toml),
#      so a bump does not need the pinned eBPF nightly installed.
#
# No golden changes: golden documents state a placeholder version (spec
# 1691). The script fails if it changed anything but those three files.
# It runs once per release, in the release PR (RELEASING.md §2); nothing is
# bumped after a release.
set -euo pipefail

NEW="${1:?usage: release-bump.sh NEW_VERSION}"
OLD=$(grep -m1 '^version' Cargo.toml | sed 's/version = "\(.*\)"/\1/')
if [ "$OLD" = "$NEW" ]; then
  echo "Cargo.toml is already $NEW" >&2
  exit 1
fi
before=$(mktemp); after=$(mktemp); trap 'rm -f "$before" "$after"' EXIT
git status --porcelain | LC_ALL=C sort > "$before"
echo ">>> bumping workspace $OLD -> $NEW"
perl -0pi -e "s/^version = \"\Q$OLD\E\"/version = \"$NEW\"/m" Cargo.toml
cargo update --workspace
channel=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)
cargo "+$channel" update --workspace --manifest-path waybill-ebpf/Cargo.toml
git status --porcelain | LC_ALL=C sort > "$after"
unexpected=$(LC_ALL=C comm -13 "$before" "$after" | awk '{print $NF}' \
  | grep -vxE 'Cargo\.toml|Cargo\.lock|waybill-ebpf/Cargo\.lock' || true)
if [ -n "$unexpected" ]; then
  echo "release-bump changed files other than Cargo.toml and the two lockfiles:" >&2
  echo "$unexpected" >&2
  exit 1
fi
for f in Cargo.toml Cargo.lock waybill-ebpf/Cargo.lock; do
  git diff --quiet -- "$f" && { echo "release-bump did not change $f" >&2; exit 1; }
done
echo ">>> $OLD -> $NEW: Cargo.toml, Cargo.lock, waybill-ebpf/Cargo.lock"
