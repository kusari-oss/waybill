#!/usr/bin/env bash
# Spec 1711 research R4/R5: how CMake's find_package treats version files.
# Usage: cmake_probe.sh <empty dir on a CASE-SENSITIVE filesystem>
# Measured 2026-12-09 with cmake 4.5.1 (Homebrew), see research.md.
set -euo pipefail
S=$1
mkdir -p "$S/pfx/lib/cmake/Foo" "$S/pfx/lib/cmake/bar" "$S/pfx/lib/cmake/Qux" "$S/pfx/lib/cmake/Baz" "$S/proj"
# 1. Both spellings for one <Name>Config.cmake, and for one <name>-config.cmake.
echo 'set(Foo_FOUND TRUE)' > "$S/pfx/lib/cmake/Foo/FooConfig.cmake"
printf 'set(PACKAGE_VERSION "1.0")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\nmessage(STATUS "read FooConfigVersion.cmake")\n' > "$S/pfx/lib/cmake/Foo/FooConfigVersion.cmake"
printf 'set(PACKAGE_VERSION "2.0")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\nmessage(STATUS "read FooConfig-version.cmake")\n' > "$S/pfx/lib/cmake/Foo/FooConfig-version.cmake"
echo 'set(bar_FOUND TRUE)' > "$S/pfx/lib/cmake/bar/bar-config.cmake"
printf 'set(PACKAGE_VERSION "3.0")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\nmessage(STATUS "read bar-configVersion.cmake")\n' > "$S/pfx/lib/cmake/bar/bar-configVersion.cmake"
printf 'set(PACKAGE_VERSION "4.0")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\nmessage(STATUS "read bar-config-version.cmake")\n' > "$S/pfx/lib/cmake/bar/bar-config-version.cmake"
# 2. A wrong-case spelling.
echo 'set(Qux_FOUND TRUE)' > "$S/pfx/lib/cmake/Qux/QuxConfig.cmake"
printf 'set(PACKAGE_VERSION "9.0")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\nmessage(STATUS "read QuxConfig-Version.cmake")\n' > "$S/pfx/lib/cmake/Qux/QuxConfig-Version.cmake"
# 3. A version file the config include()s, under a name find_package does not search for.
printf 'set(PACKAGE_VERSION "5.0")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\n' > "$S/pfx/lib/cmake/Baz/baz-version.cmake"
printf 'include(${CMAKE_CURRENT_LIST_DIR}/baz-version.cmake)\nset(Baz_FOUND TRUE)\n' > "$S/pfx/lib/cmake/Baz/BazConfig.cmake"
cat > "$S/proj/CMakeLists.txt" <<'CM'
cmake_minimum_required(VERSION 3.20)
project(p NONE)
find_package(Foo CONFIG REQUIRED)
message(STATUS "Foo_VERSION=[${Foo_VERSION}]")
find_package(bar CONFIG REQUIRED)
message(STATUS "bar_VERSION=[${bar_VERSION}]")
find_package(Qux CONFIG REQUIRED)
message(STATUS "Qux_VERSION=[${Qux_VERSION}]")
find_package(Baz CONFIG REQUIRED)
message(STATUS "Baz_VERSION=[${Baz_VERSION}] PACKAGE_VERSION=[${PACKAGE_VERSION}]")
find_package(Baz 5.0 CONFIG QUIET)
message(STATUS "Baz with a version request: Baz_FOUND=[${Baz_FOUND}]")
CM
cmake --version | head -1
cmake -S "$S/proj" -B "$S/build" -DCMAKE_PREFIX_PATH="$S/pfx" 2>&1 | grep -E 'read |_VERSION=|Baz_FOUND'
