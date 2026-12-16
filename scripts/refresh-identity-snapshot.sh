#!/usr/bin/env bash
# Spec 1962 (#1667): refresh the identity snapshot a release embeds from the
# identity corpus repository at one commit.
#
#   scripts/refresh-identity-snapshot.sh <40-hex commit>
#
# Replaces waybill-cli/src/scan_fs/binary/identity/snapshot/libraries/,
# symbols/ (spec 1965) and cpe/ (spec 1967), each absent at commits that
# have none, with the repository's at that commit, and writes snapshot.json with the commit and
# its date. Refreshing is a data change: no code changes and,
# because the golden harnesses leave the record out, no golden changes.
# scripts/check-identity-snapshot.sh verifies the result.

set -euo pipefail
commit="${1:-}"
if [[ ! "$commit" =~ ^[0-9a-f]{40}$ ]]; then
  echo "usage: scripts/refresh-identity-snapshot.sh <40-hex commit>" >&2
  exit 2
fi
repo="kusari-sandbox/waybill-fingerprints"
root="$(cd "$(dirname "$0")/.." && pwd)"
snap="$root/waybill-cli/src/scan_fs/binary/identity/snapshot"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl -fsSL "https://github.com/$repo/archive/$commit.tar.gz" -o "$work/corpus.tar.gz"
mkdir "$work/x"
tar -xzf "$work/corpus.tar.gz" -C "$work/x"
src=("$work"/x/*/libraries)
if [ ! -f "${src[0]}/index.json" ]; then
  echo "error: $repo at $commit has no libraries/index.json" >&2
  exit 1
fi
date="$(curl -fsSL -H 'Accept: application/vnd.github+json' "https://api.github.com/repos/$repo/commits/$commit" \
  | python3 -I -B -c 'import json, sys; print(json.load(sys.stdin)["commit"]["committer"]["date"])')"

rm -rf "$snap/libraries" "$snap/symbols" "$snap/cpe"
mkdir -p "$snap/libraries"
cp "${src[0]}"/*.json "$snap/libraries/"
for d in symbols cpe; do
  dir=("$work"/x/*/"$d")
  if [ -d "${dir[0]}" ]; then
    if [ ! -f "${dir[0]}/index.json" ]; then
      echo "error: $repo at $commit has $d/ but no $d/index.json" >&2
      exit 1
    fi
    mkdir -p "$snap/$d"
    cp "${dir[0]}"/*.json "$snap/$d/"
  fi
done
printf '{\n  "commit": "%s",\n  "date": "%s"\n}\n' "$commit" "$date" > "$snap/snapshot.json"
echo "identity snapshot: $commit ($date)"
