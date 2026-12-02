#!/usr/bin/env bash
# Spec 1673 research R5: does CMake write a compiler launcher into
# compile_commands.json, and how does the file-API reply carry a SYSTEM include?
# Usage: launcher-probe.sh <scratch-dir> [generator]   (default: Unix Makefiles)
set -euo pipefail
S=${1:?scratch dir}; GEN=${2:-Unix Makefiles}
rm -rf "$S"; mkdir -p "$S/src/sys" "$S/src/inc" "$S/b/.cmake/api/v1/query"
cat > "$S/src/CMakeLists.txt" <<'CM'
cmake_minimum_required(VERSION 3.24)
project(p C)
add_library(a STATIC a.c)
target_include_directories(a PRIVATE inc)
target_include_directories(a SYSTEM PRIVATE sys)
CM
echo 'int x;' > "$S/src/a.c"
printf '#!/bin/sh\nexec "$@"\n' > "$S/launch.sh"; chmod +x "$S/launch.sh"
touch "$S/b/.cmake/api/v1/query/codemodel-v2"
cmake -S "$S/src" -B "$S/b" -G "$GEN" -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
  -DCMAKE_C_COMPILER_LAUNCHER="$S/launch.sh" >/dev/null
cmake --version | head -1; echo "generator: $GEN"
python3 -I -B - "$S/b" <<'PY'
import glob, json, sys
b = sys.argv[1]
for e in json.load(open(b + "/compile_commands.json")):
    cmd = e.get("command") or " ".join(e["arguments"])
    print("compile_commands[0]:", cmd.split()[0], "| launcher present:", "launch.sh" in cmd)
for f in glob.glob(b + "/.cmake/api/v1/reply/target-*.json"):
    t = json.load(open(f))
    for g in t.get("compileGroups", []):
        print("fragments:", [x["fragment"] for x in g.get("compileCommandFragments", [])])
        print("includes:", [(i["path"].rsplit("/", 1)[-1], i.get("isSystem", False)) for i in g.get("includes", [])])
    print("launchers key:", t.get("launchers"))
PY
