#!/usr/bin/env bash
# A stable release tag and the workspace manifest state the same version.
#
# Usage: check-tag-matches-manifest.sh <tag> <Cargo.toml>
#
# A stable tag is exactly `v<X>.<Y>.<Z>`. Any other tag (a nightly, a
# release candidate) passes without a comparison: the manifest holds the
# last stable release and never carries a pre-release suffix.
set -euo pipefail

tag="${1:?usage: check-tag-matches-manifest.sh <tag> <Cargo.toml>}"
manifest="${2:?usage: check-tag-matches-manifest.sh <tag> <Cargo.toml>}"

if ! [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "tag ${tag} is not a stable release tag; not compared with ${manifest}"
  exit 0
fi

# The `version = "..."` line of the `[workspace.package]` table.
version="$(awk '
  /^\[workspace\.package\]/ { in_table = 1; next }
  /^\[/                     { in_table = 0 }
  in_table && /^version[[:space:]]*=/ {
    gsub(/^version[[:space:]]*=[[:space:]]*"|"[[:space:]]*$/, "")
    print
    exit
  }
' "$manifest")"

if [ -z "$version" ]; then
  echo "ERROR: no [workspace.package] version found in ${manifest}" >&2
  exit 1
fi
if [ "v${version}" != "$tag" ]; then
  echo "ERROR: the tag is ${tag}, but ${manifest} states ${version}." >&2
  echo "A stable release tag goes on a commit whose Cargo.toml states that version." >&2
  exit 1
fi
echo "tag ${tag} matches ${manifest} (${version})"
