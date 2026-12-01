#!/usr/bin/env bash
# Spec 1677 (T002; copied from spec 1673's probe): runs INSIDE the container started by run.sh. Builds each
# configuration under CMake 3.31.6 and 4.4.5 with Ninja and keeps each build
# tree's metadata, in spec 1653's layout, for reduce.sh and analyze.py.
# No build touches the network: the one "download" is a local copy.
set -euo pipefail

SRC=/probe/project
OUT=/out
WORK=/work
mkdir -p "$WORK" "$OUT"
rm -rf "$WORK/deps" && cp -r "$SRC/deps" "$WORK/deps"

declare -A CMAKES=([pip3.31]=/opt/cm331/bin/cmake [pip4.4]=/opt/cm44/bin/cmake)
: > "$OUT/versions.txt"
for k in pip3.31 pip4.4; do echo "$k $(${CMAKES[$k]} --version | head -1)" >> "$OUT/versions.txt"; done
echo "ninja $(ninja --version)" >> "$OUT/versions.txt"
echo "cc $(cc --version | head -1)" >> "$OUT/versions.txt"

keep() { # name, build dir
  local name=$1 b=$2
  (cd "$b" && find . -printf '%y\t%s\t%p\n' | sort -k3) > "$OUT/$name.listing.tsv"
  mkdir -p "$OUT/$name"
  (cd "$b" && find . \( -name CMakeCache.txt -o -name compile_commands.json \
        -o -path '*/.cmake/api/v1/reply/*' -o -path '*-stamp/*' \) -type f -size -2M \
        -exec cp --parents {} "$OUT/$name/" \;)
}

run() { # cmake key, configuration
  local k=$1 cfg=$2 cm=${CMAKES[$1]}
  local name=$k-$cfg b=$WORK/b/$k-$cfg rc=0
  rm -rf "$b"; mkdir -p "$b/.cmake/api/v1/query"
  touch "$b/.cmake/api/v1/query/codemodel-v2" "$b/.cmake/api/v1/query/cache-v2"
  {
    local extra=()
  # US1: ZLIB installed outside the source tree, at the prefix reduce.py maps to @PREFIX@.
  case $cfg in fc-wrapper-same|fc-wrapper-split|ep-case-same|ep-case-split)
    rm -rf "$WORK/prefix-$k" && cp -r "$WORK/deps/zlib-prefix" "$WORK/prefix-$k"
    extra=(-DCMAKE_PREFIX_PATH="$WORK/prefix-$k");;
  esac
  "$cm" -S "$SRC/$cfg" -B "$b" -G Ninja -DDEPS="$WORK/deps" "${extra[@]}" &&
    "$cm" --build "$b" &&
    # US2: the second configure finds the package the build installed.
    { [[ $cfg != build-root-prefix && $cfg != staged-subpackage ]] || "$cm" -S "$SRC/$cfg" -B "$b"; }
  } > "$b.log" 2>&1 || rc=$?
  echo "$name rc=$rc" >> "$OUT/runs.txt"
  cp "$b.log" "$OUT/$name.log"
  keep "$name" "$b"
}

: > "$OUT/runs.txt"
for k in pip3.31 pip4.4; do
  # CONFIGS (space-separated) narrows the run, so a fixture can be regenerated alone.
  for cfg in ${CONFIGS:-fc-wrapper-same fc-wrapper-split ep-case-same ep-case-split}; do
    run "$k" "$cfg"
  done
done
echo done
