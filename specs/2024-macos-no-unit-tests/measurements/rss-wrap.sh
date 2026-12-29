#!/bin/bash
# RUSTC_WRAPPER: record peak RSS of each rustc compiling our crates.
for a in "$@"; do case $a in --crate-name) next=1;; *) [ -n "$next" ] && { crate=$a; next=; };; esac; done
case "$crate" in waybill|waybill_common|xtask|it)
  out=$(mktemp); /usr/bin/time -l "$@" 2> >(tee "$out" >&2); rc=$?
  kind=$(printf '%s ' "$@" | grep -oE -- '--test|--crate-type [a-z]+' | head -1)
  echo "$crate ${kind:-?} $(awk '/maximum resident set size/{printf "%.2f GB", $1/1073741824}' "$out")" >> "$RSS_LOG"; rm -f "$out"; exit $rc;;
esac
exec "$@"
