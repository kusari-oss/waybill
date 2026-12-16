#!/usr/bin/env bash
# Spec 1962 (#1667, FR-005): the identity snapshot a release embeds must be
# byte for byte the identity corpus repository's libraries/, symbols/
# (spec 1965) and cpe/ (spec 1967) at the commit snapshot.json names. Run
# by CI's lint job.
#
#   scripts/check-identity-snapshot.sh [--snapshot DIR] [--against DIR]
#
# --snapshot: the snapshot directory (default: the one waybill embeds).
# --against:  a corpus root (holding libraries/ and, at commits that have
#             them, symbols/ and cpe/) to compare with instead of downloading the
#             commit (the tests use it; no network).
#
# Fails when the snapshot is unpinned ("commit": "unpinned"), and on any
# file or directory added, missing or different.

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
  src=("$work"/x/*)
  against="${src[0]}"
fi

status=0
for d in libraries symbols cpe; do
  if [ ! -e "$against/$d" ] && [ ! -e "$snap/$d" ]; then
    continue
  fi
  if [ ! -d "$against/$d" ] || [ ! -d "$snap/$d" ]; then
    echo "error: the identity snapshot differs from $d/ at $commit: present in only one of them" >&2
    status=1
  elif ! diff -r "$against/$d" "$snap/$d" > /dev/null; then
    echo "error: the identity snapshot differs from $d/ at $commit:" >&2
    diff -r "$against/$d" "$snap/$d" >&2 || true
    status=1
  fi
done
if [ "$status" -eq 0 ]; then
  echo "identity snapshot matches $commit"
fi
exit "$status"
