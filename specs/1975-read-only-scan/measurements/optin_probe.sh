#!/usr/bin/env bash
# Spec 1975 (plan, research R4): what the opt-in subprocesses write into the
# scanned tree. Each tree is a tagged git repository.
#   optin_probe.sh <work-dir> <waybill-binary> <kubernetes golangci-lint files>
# Needs nix, helm and go on PATH. Gradle is not measured here (not installed).
set -uo pipefail
W=$1; WB=$2; K8S=$3
[ -d "$W" ] && chmod -R u+w "$W"
rm -rf "$W"; mkdir -p "$W/home" "$W/out"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export GOMODCACHE="$(go env GOMODCACHE)" GOPATH="$(go env GOPATH)"
listing() { (cd "$1" && find . -type f | LC_ALL=C sort | while read -r f; do shasum -a 256 "$f"; done); }
gitify() { (cd "$1" && git init -q && git add -A && git -c user.email=a@b -c user.name=n commit -qm init && git tag v1.0.0) >/dev/null; }
scan() {
  local label=$1 dir=$2; shift 2
  listing "$dir" > "$W/$label.before"
  HOME="$W/home" "$WB" sbom scan --path "$dir" --no-deep-hash --no-deps-dev --no-clearly-defined "$@" \
    --format cyclonedx-json --output "$W/out/$label.json" > /dev/null 2> "$W/$label.log"; local rc=$?
  listing "$dir" > "$W/$label.after"
  if diff -q "$W/$label.before" "$W/$label.after" > /dev/null; then ch=unchanged
  else ch="CHANGED: $(diff "$W/$label.before" "$W/$label.after" | grep '^[<>]' | awk '{print $3}' | sort -u | tr '\n' ' ')"; fi
  printf '%-26s exit=%-2s %s\n' "$label" "$rc" "$ch"
}
SYS=$(nix eval --impure --raw --expr builtins.currentSystem 2>/dev/null)
mkdir -p "$W/flake"
cat > "$W/flake/flake.nix" <<NIX
{
  outputs = { self }: {
    packages.$SYS.default = derivation {
      name = "waybill-fixture-flake"; system = "$SYS"; builder = "/bin/sh";
      args = [ "-c" "echo hi > \$out" ];
    };
  };
}
NIX
gitify "$W/flake"; scan nix-closure "$W/flake" --nix-closure
# A flake with an input (an absolute path: input outside the tree, no
# network) and no flake.lock; then the same with a stale lock (a second
# input added after locking).
mkdir -p "$W/sub1" "$W/sub2"
printf '{ outputs = { self }: { }; }\n' > "$W/sub1/flake.nix"
printf '{ outputs = { self }: { }; }\n' > "$W/sub2/flake.nix"
mkflake() { # <dir> <inputs block> <args>
  mkdir -p "$1"
  cat > "$1/flake.nix" <<NIX
{
  inputs = { $2 };
  outputs = { self, ... }: {
    packages.$SYS.default = derivation {
      name = "waybill-fixture-flake"; system = "$SYS"; builder = "/bin/sh";
      args = [ "-c" "echo hi > \$out" ];
    };
  };
}
NIX
}
mkflake "$W/flake-input" "sub1.url = \"path:$W/sub1\";"
gitify "$W/flake-input"; scan nix-closure-input-nolock "$W/flake-input" --nix-closure
mkflake "$W/flake-stale" "sub1.url = \"path:$W/sub1\";"
(cd "$W/flake-stale" && git init -q && git add -A && nix flake lock > /dev/null 2>&1)
mkflake "$W/flake-stale" "sub1.url = \"path:$W/sub1\"; sub2.url = \"path:$W/sub2\";"
gitify "$W/flake-stale"; scan nix-closure-input-stale "$W/flake-stale" --nix-closure
mkdir -p "$W/chart/templates"
printf 'apiVersion: v2\nname: waybill-fixture-chart\nversion: 0.1.0\n' > "$W/chart/Chart.yaml"
printf 'apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: x\ndata:\n  image: "busybox:1.36"\n' > "$W/chart/templates/cm.yaml"
gitify "$W/chart"; scan helm-render "$W/chart" --helm-render
cp -R "$K8S" "$W/k8smiss"; rm "$W/k8smiss/go.work"
grep -v '^github.com/pelletier/go-toml/v2 v2.2.4 h1:' "$W/k8smiss/go.sum" > "$W/k8smiss/go.sum.new" && mv "$W/k8smiss/go.sum.new" "$W/k8smiss/go.sum"
gitify "$W/k8smiss"; scan warm-go-cache "$W/k8smiss" --warm-go-cache=per-workspace --no-go-mod-why
cp -R "$K8S" "$W/k8sws"; gitify "$W/k8sws"; scan warm-go-cache-ws "$W/k8sws" --warm-go-cache=per-workspace --no-go-mod-why
