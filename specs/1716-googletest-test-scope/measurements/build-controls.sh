#!/bin/sh
# Spec 1716: build the four real control trees into <out> (research R1).
# Containers only; nothing is installed on the host. Needs docker, curl, jq.
# Usage: sh build-controls.sh <out dir>
set -eu
out=$1; here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"; cd "$out"

# googletest's own CMake install, shared, v1.14.0 (build-gtest.sh).
docker rm -f s1716-gtest >/dev/null 2>&1 || true
docker run -i --name s1716-gtest --platform linux/amd64 debian:bookworm-slim sh -s < "$here/build-gtest.sh" > gtest-install.log 2>&1
docker cp s1716-gtest:/out/prefix ./gtest-install && docker rm s1716-gtest >/dev/null

# Fedora 41 with the gtest package (shared libraries, rpm-owned).
docker rm -f s1716-fed >/dev/null 2>&1 || true
docker run --name s1716-fed --platform linux/amd64 fedora:41 sh -c 'dnf -y -q install gtest >/dev/null 2>&1; rpm -q gtest'
docker export s1716-fed > fed.tar && docker rm s1716-fed >/dev/null
mkdir -p fed-rootfs && tar -xf fed.tar -C fed-rootfs --exclude='dev/*' && rm fed.tar

# Debian bookworm with libgtest-dev (static archives only).
docker rm -f s1716-deb >/dev/null 2>&1 || true
docker run --name s1716-deb --platform linux/amd64 debian:bookworm-slim sh -c 'apt-get update -qq >/dev/null && apt-get install -y -qq libgtest-dev >/dev/null'
docker export s1716-deb > deb.tar && docker rm s1716-deb >/dev/null
mkdir -p deb-rootfs && tar -xf deb.tar -C deb-rootfs --exclude='dev/*' && rm deb.tar

# Homebrew's googletest bottle 1.18.0, downloaded and verified, not installed.
sha=c0020192311153ae52f04ee1da909282a27ebe9393e82ec28326ccca4691393c
tok=$(curl -s "https://ghcr.io/token?service=ghcr.io&scope=repository:homebrew/core/googletest:pull" | jq -r .token)
curl -sSL -H "Authorization: Bearer $tok" -o bottle.tar.gz "https://ghcr.io/v2/homebrew/core/googletest/blobs/sha256:$sha"
echo "$sha  bottle.tar.gz" | shasum -a 256 -c
mkdir -p brew-prefix/Cellar && tar -xzf bottle.tar.gz -C brew-prefix/Cellar && rm bottle.tar.gz
