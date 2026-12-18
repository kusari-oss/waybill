#!/usr/bin/env bash
# Spec 1975 (plan, research R1-R3): what a waybill scan writes into the tree.
# Each tree is a tagged git repository, so writes under .git count too.
#   scan_probe.sh <work-dir> <waybill-binary> <kubernetes golangci-lint files>
# Needs go and cargo on PATH, and github.com/pelletier/go-toml@v1.9.5 in the
# module cache (the offline Go cases).
set -uo pipefail
W=$1; WB=$2; K8S=$3
[ -d "$W" ] && chmod -R u+w "$W"   # Go leaves its module cache read-only
rm -rf "$W"; mkdir -p "$W/home" "$W/out"
# The scan gets an empty HOME, but the tools keep their real homes: without
# them rustup finds no toolchain and Go sees an empty module cache.
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export GOMODCACHE="$(go env GOMODCACHE)" GOPATH="$(go env GOPATH)"
listing() { (cd "$1" && find . -type f | LC_ALL=C sort | while read -r f; do shasum -a 256 "$f"; done); }
gitify() {
  (cd "$1" && git init -q && git add -A && git -c user.email=a@b -c user.name=n commit -qm init && git tag v1.0.0) >/dev/null
}
scan() { # <label> <dir> <extra waybill args...>
  local label=$1 dir=$2; shift 2
  listing "$dir" > "$W/$label.before"
  HOME="$W/home" "$WB" "$@" sbom scan --path "$dir" --no-deep-hash --no-deps-dev --no-clearly-defined \
    --format cyclonedx-json --output "$W/out/$label.json" > /dev/null 2> "$W/$label.log"; local rc=$?
  listing "$dir" > "$W/$label.after"
  if diff -q "$W/$label.before" "$W/$label.after" > /dev/null; then ch=unchanged
  else ch="CHANGED: $(diff "$W/$label.before" "$W/$label.after" | grep '^>' | awk '{print $3}' | sort -u | tr '\n' ' ')"; fi
  printf '%-30s exit=%-2s %s\n' "$label" "$rc" "$ch"
}
mkmod() {
  mkdir -p "$1"
  printf 'module example.com/waybill-fixture-mod\n\ngo 1.22\n%s' "$2" > "$1/go.mod"
  printf 'package main\n\nimport _ "github.com/pelletier/go-toml"\n\nfunc main() {}\n' > "$1/main.go"
  : > "$1/go.sum"
}

cp -R "$K8S" "$W/ws-online"; gitify "$W/ws-online"; scan ws-online "$W/ws-online"
cp -R "$K8S" "$W/ws-offline"; gitify "$W/ws-offline"; scan ws-offline "$W/ws-offline" --offline
REQ=$'\nrequire github.com/pelletier/go-toml v1.9.5\n'
for m in online offline; do
  cp -R "$K8S" "$W/k8smod-$m"; rm "$W/k8smod-$m/go.work"; gitify "$W/k8smod-$m"
  if [ $m = online ]; then scan k8smod-online "$W/k8smod-$m"; else scan k8smod-offline "$W/k8smod-$m" --offline; fi
done
# The same module with one needed go.sum line removed (go-toml/v2's h1 line).
for m in online offline; do
  cp -R "$K8S" "$W/k8smiss-$m"; rm "$W/k8smiss-$m/go.work"
  grep -v '^github.com/pelletier/go-toml/v2 v2.2.4 h1:' "$W/k8smiss-$m/go.sum" > "$W/k8smiss-$m/go.sum.new" && mv "$W/k8smiss-$m/go.sum.new" "$W/k8smiss-$m/go.sum"
  gitify "$W/k8smiss-$m"
  if [ $m = online ]; then scan k8smiss-online "$W/k8smiss-$m"; else scan k8smiss-offline "$W/k8smiss-$m" --offline; fi
done
mkmod "$W/mod-online" "$REQ"; gitify "$W/mod-online"; scan mod-online "$W/mod-online"
mkmod "$W/mod-offline" "$REQ"; gitify "$W/mod-offline"; scan mod-offline "$W/mod-offline" --offline
mkmod "$W/untidy-offline" ""; gitify "$W/untidy-offline"; scan untidy-offline "$W/untidy-offline" --offline
mkdir -p "$W/cargo-stale/src"
printf '[package]\nname = "waybill-fixture-stale"\nversion = "0.1.0"\nedition = "2021"\n' > "$W/cargo-stale/Cargo.toml"
printf 'fn main() {}\n' > "$W/cargo-stale/src/main.rs"
(cd "$W/cargo-stale" && cargo generate-lockfile --offline 2>/dev/null)
sed -i '' 's/^version = "0.1.0"/version = "0.2.0"/' "$W/cargo-stale/Cargo.toml"
gitify "$W/cargo-stale"; scan cargo-stale-online "$W/cargo-stale"
