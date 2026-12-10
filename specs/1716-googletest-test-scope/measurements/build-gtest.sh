#!/bin/sh
# googletest v1.14.0's own CMake install, shared libraries, into /out/prefix.
set -eu
apt-get update -qq >/dev/null
apt-get install -y -qq cmake g++ curl ca-certificates >/dev/null
cd /tmp
curl -sSL -o gt.tgz https://github.com/google/googletest/archive/refs/tags/v1.14.0.tar.gz
tar xzf gt.tgz
cmake -S googletest-1.14.0 -B build -DBUILD_SHARED_LIBS=ON -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/out/prefix >/dev/null
cmake --build build -j4 >/dev/null
cmake --install build >/dev/null
find /out/prefix -type f -o -type l | sort
