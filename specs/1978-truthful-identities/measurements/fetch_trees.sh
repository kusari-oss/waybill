#!/bin/sh
# Spec 1978: fetch the real trees research R0 measured, each at its full
# commit, into <trees-dir> (one shallow fetch per tree; a directory that
# already exists is left alone). bun's root lockfile comes from the GitHub
# API. Network: github.com.
#   fetch_trees.sh <trees-dir>
set -eu
T=$1
mkdir -p "$T"
fetch() {
  if [ -e "$T/$1" ]; then echo "$1: exists"; return; fi
  mkdir "$T/$1"
  ( cd "$T/$1" && git init -q && git remote add origin "$2" \
      && git fetch -q --depth 1 origin "$3" && git checkout -q FETCH_HEAD ) \
    && echo "$1: $3" || echo "$1: FAILED"
}
fetch octoprint            https://github.com/OctoPrint/OctoPrint                                   7ec56f4b563c3d410651f188ddf71403fae34764
fetch android-coroutines   https://github.com/LukasLechnerDev/Kotlin-Coroutines-and-Flow-UseCases-on-Android 143272262aa039cad671cd31cfcb91e0dbf815e9
fetch flutter-pokedex      https://github.com/hungps/flutter_pokedex                                7e2b6d491bc3db5730398a84beff2bf64c0d7bcd
fetch tauri                https://github.com/tauri-apps/tauri                                      acbafd457c499f61f1dab258b9c25838f2389164
fetch wasm-pack-template   https://github.com/rustwasm/wasm-pack-template                           a6a6658b1487219fddb19736da3fcd846da8354f
fetch solr                 https://github.com/apache/solr                                           6c6c48a6f78486130682ea9c1f7a2723af5a87be
fetch bitwarden            https://github.com/bitwarden/android                                     d817f6b4bf7c17172a74fabca1e09e738c7ec6c9
fetch pnpm-vue-core        https://github.com/vuejs/core                                            d63616ca17de965ed32dcb449a4c5cd9982f15d2
fetch yarn-guac-visualizer https://github.com/guacsec/guac-visualizer                               cd322cd47518f37ff6ec8a24377143eeb911e2e7
if [ ! -e "$T/bun-lock" ]; then
  mkdir "$T/bun-lock"
  for f in bun.lock package.json; do
    gh api "repos/oven-sh/bun/contents/$f?ref=9749a871ac9f4fec0bc51eea60116890314e5e37" \
      -H "Accept: application/vnd.github.raw" > "$T/bun-lock/$f"
  done
  echo "bun-lock: 9749a871ac9f4fec0bc51eea60116890314e5e37"
fi
