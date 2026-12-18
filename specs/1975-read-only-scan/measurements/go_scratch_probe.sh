#!/usr/bin/env bash
# Spec 1975 (plan, research R1): details of keeping Go's writes out of the tree.
#  1. -modfile=<scratch>/go.mod as a command-line argument, per command.
#  2. A relative `replace` in go.mod with -modfile pointing elsewhere.
#  3. A go.work with a relative `replace`, copied with absolute paths.
#   go_scratch_probe.sh <work-dir>   (offline: GOPROXY=off; needs go-toml@v1.9.5 cached)
set -uo pipefail
W=$1
[ -d "$W" ] && chmod -R u+w "$W"; rm -rf "$W"; mkdir -p "$W"
export GOPROXY=off GOTOOLCHAIN=local
listing() { (cd "$1" && find . -type f | LC_ALL=C sort | while read -r f; do shasum -a 256 "$f"; done); }
mkmod() {
  mkdir -p "$1/local"
  printf 'module example.com/waybill-fixture-mod\n\ngo 1.22\n\nrequire (\n\tgithub.com/pelletier/go-toml v1.9.5\n\texample.com/waybill-fixture-local v0.0.0\n)\n\nreplace example.com/waybill-fixture-local => ./local\n' > "$1/go.mod"
  printf 'package main\n\nimport (\n\t_ "github.com/pelletier/go-toml"\n\t_ "example.com/waybill-fixture-local"\n)\n\nfunc main() {}\n' > "$1/main.go"
  printf 'module example.com/waybill-fixture-local\n\ngo 1.22\n' > "$1/local/go.mod"
  printf 'package local\n' > "$1/local/local.go"
  : > "$1/go.sum"
}
echo "== 1-2: -modfile as an argument, with a relative replace (GOFLAGS=-mod=mod)"
for cmd in "list" "mod why" "mod graph" "mod download"; do
  case $cmd in list) post="all";; "mod why") post="-m github.com/pelletier/go-toml";; *) post="";; esac
  tag=$(echo "$cmd" | tr ' ' '-')
  ref="$W/$tag-ref"; mkmod "$ref"
  (cd "$ref" && GOFLAGS=-mod=mod go $cmd $post > "$W/$tag.ref.out" 2>&1); r1=$?
  d="$W/$tag"; mkmod "$d"; s="$W/$tag-scratch"; mkdir -p "$s"; cp "$d/go.mod" "$d/go.sum" "$s/"
  listing "$d" > "$W/$tag.before"
  (cd "$d" && GOFLAGS=-mod=mod go $cmd -modfile="$s/go.mod" $post > "$W/$tag.out" 2>&1); r2=$?
  listing "$d" > "$W/$tag.after"
  same=$(cmp -s "$W/$tag.ref.out" "$W/$tag.out" && echo same || echo DIFFERENT)
  tree=$(diff -q "$W/$tag.before" "$W/$tag.after" > /dev/null && echo unchanged || echo CHANGED)
  printf '%-14s in-tree exit=%s  modfile exit=%s  output %-9s tree %s\n' "$cmd" "$r1" "$r2" "$same" "$tree"
  [ $r2 -ne 0 ] && head -c 200 "$W/$tag.out" && echo
done
echo "== 3: go.work with a relative replace, copied with absolute paths"
mkdir -p "$W/ws/a" "$W/ws/local"
printf 'go 1.22\n\nuse ./a\n\nreplace example.com/waybill-fixture-local => ./local\n' > "$W/ws/go.work"
printf 'module example.com/waybill-fixture-a\n\ngo 1.22\n\nrequire (\n\tgithub.com/pelletier/go-toml v1.9.5\n\texample.com/waybill-fixture-local v0.0.0\n)\n' > "$W/ws/a/go.mod"
printf 'package main\n\nimport (\n\t_ "github.com/pelletier/go-toml"\n\t_ "example.com/waybill-fixture-local"\n)\n\nfunc main() {}\n' > "$W/ws/a/main.go"
: > "$W/ws/a/go.sum"
printf 'module example.com/waybill-fixture-local\n\ngo 1.22\n' > "$W/ws/local/go.mod"; printf 'package local\n' > "$W/ws/local/local.go"
cp -R "$W/ws" "$W/ws-ref"
(cd "$W/ws-ref/a" && go list all > "$W/ws.ref.out" 2>&1); echo "in-tree exit=$? wrote: $(ls "$W/ws-ref" | tr '\n' ' ')"
mkdir -p "$W/ws-scratch"
sed -e "s#use ./a#use $W/ws/a#" -e "s#=> ./local#=> $W/ws/local#" "$W/ws/go.work" > "$W/ws-scratch/go.work"
listing "$W/ws" > "$W/ws.before"
(cd "$W/ws/a" && GOWORK="$W/ws-scratch/go.work" go list all > "$W/ws.out" 2>&1); echo "scratch exit=$? scratch holds: $(ls "$W/ws-scratch" | tr '\n' ' ')"
listing "$W/ws" > "$W/ws.after"
echo "tree: $(diff -q "$W/ws.before" "$W/ws.after" > /dev/null && echo unchanged || echo CHANGED)  output: $(cmp -s "$W/ws.ref.out" "$W/ws.out" && echo same || echo DIFFERENT)"
