#!/usr/bin/env bash
# Spec 1962 (#1667, FR-005): the identity snapshot a release embeds must be
# byte for byte the identity corpus repository's libraries/ at the commit
# snapshot.json names. Run by CI's lint job.
#
#   scripts/check-identity-snapshot.sh [--snapshot DIR] [--against DIR]
#
# --snapshot: the snapshot directory (default: the one waybill embeds).
# --against:  compare with this directory instead of downloading the
#             commit's libraries/ (the tests use it; no network).
#
# Fails when the snapshot is unpinned ("commit": "unpinned"), and on any
# file added, missing or different.

set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
snap="$root/waybill-cli/src/scan_fs/binary/identity/snapshot"
against=""
while [ $# -gt 0 ]; do
  case "$1" in
    --snapshot) snap="$2"; shift 2 ;;
    --against) against="$2"; shift 2 ;;
    *) echo "usage: scripts/check-identity-snapshot.sh [--snapshot DIR] [--against DIR]" >&2; exit 2 ;;
  esac
done

commit="$(python3 -I -B -c 'import json, sys; print(json.load(open(sys.argv[1]))["commit"])' "$snap/snapshot.json")"
if [ "$commit" = "unpinned" ]; then
  echo "error: the identity snapshot is unpinned; run scripts/refresh-identity-snapshot.sh <commit> once the corpus repository has the entries" >&2
  exit 1
fi
if [[ ! "$commit" =~ ^[0-9a-f]{40}$ ]]; then
  echo "error: snapshot.json's commit $commit is not 40 lowercase hex digits" >&2
  exit 1
fi

if [ -z "$against" ]; then
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  curl -fsSL "https://github.com/kusari-sandbox/waybill-fingerprints/archive/$commit.tar.gz" -o "$work/corpus.tar.gz"
  mkdir "$work/x"
  tar -xzf "$work/corpus.tar.gz" -C "$work/x"
  src=("$work"/x/*/libraries)
  against="${src[0]}"
fi

if diff -r "$against" "$snap/libraries" > /dev/null; then
  echo "identity snapshot matches $commit"
else
  echo "error: the identity snapshot differs from libraries/ at $commit:" >&2
  diff -r "$against" "$snap/libraries" >&2 || true
  exit 1
fi
