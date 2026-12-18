#!/usr/bin/env bash
# Spec 1975 (plan, research R1): which files the scan's Go subprocesses write
# in a single module (no go.work) whose go.sum lacks a line, under the scan's
# offline environment (GOPROXY=off GOFLAGS=-mod=mod GOTOOLCHAIN=local) and its
# online one (inherited environment), and whether -modfile=<scratch>/go.mod
# keeps the tree unchanged with the same output.
#   go_module_probe.sh <work-dir>
# Needs github.com/pelletier/go-toml@v1.9.5 in the module cache.
set -uo pipefail
W=$1
rm -rf "$W"; mkdir -p "$W"
listing() { (cd "$1" && find . -type f | LC_ALL=C sort | while read -r f; do shasum -a 256 "$f"; done); }
mkmod() {
  mkdir -p "$1"
  printf 'module example.com/waybill-fixture-mod\n\ngo 1.22\n\nrequire github.com/pelletier/go-toml v1.9.5\n' > "$1/go.mod"
  printf 'package main\n\nimport _ "github.com/pelletier/go-toml"\n\nfunc main() {}\n' > "$1/main.go"
  : > "$1/go.sum"   # present, but missing go-toml's lines
}
run() { # <label> <dir> <env...> -- <go args...>
  local label=$1 dir=$2; shift 2
  local envs=(); while [ "$1" != "--" ]; do envs+=("$1"); shift; done; shift
  listing "$dir" > "$W/$label.before"
  (cd "$dir" && env "${envs[@]}" go "$@" > "$W/$label.out" 2> "$W/$label.err"); local rc=$?
  listing "$dir" > "$W/$label.after"
  if diff -q "$W/$label.before" "$W/$label.after" > /dev/null; then ch=unchanged; else ch="CHANGED: $(diff "$W/$label.before" "$W/$label.after" | grep '^>' | awk '{print $3}' | tr '\n' ' ')"; fi
  printf '%-34s exit=%-3s tree %s\n' "$label" "$rc" "$ch"
}
OFF=(GOPROXY=off GOFLAGS=-mod=mod GOTOOLCHAIN=local)
ON=(GOTOOLCHAIN=local)
for cmd in "list all" "mod why -m -vendor github.com/pelletier/go-toml" "mod graph"; do
  tag=$(echo "$cmd" | awk '{print $1"-"$2}')
  for mode in off on; do
    d="$W/$tag-$mode"; mkmod "$d"
    if [ $mode = off ]; then run "$tag offline" "$d" "${OFF[@]}" -- $cmd; else run "$tag online" "$d" "${ON[@]}" -- $cmd; fi
  done
done
echo "== -modfile=<scratch>/go.mod, offline environment"
for cmd in "list all" "mod why -m -vendor github.com/pelletier/go-toml" "mod graph"; do
  tag=$(echo "$cmd" | awk '{print $1"-"$2}')
  d="$W/$tag-modfile"; mkmod "$d"; s="$W/$tag-scratch"; mkdir -p "$s"; cp "$d/go.mod" "$d/go.sum" "$s/"
  run "$tag modfile" "$d" GOPROXY=off GOFLAGS="-mod=mod -modfile=$s/go.mod" GOTOOLCHAIN=local -- $cmd
  echo "   scratch: $(ls "$s" | tr '\n' ' ')  same output as in-tree offline: $(cmp -s "$W/$tag offline.out" "$W/$tag modfile.out" && echo yes || echo NO)"
done
