#!/usr/bin/env bash
# fixture.sh <waybill> <out>: build case-differing fixtures, scan, summarise.
set -euo pipefail
W=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT"; : > "$OUT/summary.tsv"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
cabal() { # dir name deps...
  local d=$1 n=$2; shift 2; mkdir -p "$d"
  local bd="base"; for x in "$@"; do bd="$bd, $x"; done
  printf 'cabal-version: 2.4\nname: %s\nversion: 0.1.0\nlibrary\n  build-depends: %s\n' "$n" "$bd" > "$d/$n.cabal"
}
scan() { # label root
  local o="$T/out-$1"; mkdir -p "$o"
  HOME="$T/home" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z "$W" --offline sbom scan --path "$2" --no-deep-hash \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$o/w.cdx.json" --output "spdx-2.3-json=$o/w.spdx.json" --output "spdx-3-json=$o/w.spdx3.json" >/dev/null 2>"$o/stderr"
  python3 -I -B "$HERE/summarize.py" "$1" "$o" >> "$OUT/summary.tsv"
}
P="waybill-fixture-"
# (a) .cabal pair
cabal "$T/a" ${P}app "${P}QuickCheck >=2" "${P}quickcheck <3" "${P}Text" "${P}text"; scan a "$T/a"
# (b) hpack pair
mkdir -p "$T/b"; printf 'name: %sapp\nversion: 0.1.0\nlibrary:\n  dependencies: [base, "%sQuickCheck >=2", "%squickcheck <3", %sText, %stext]\n' $P $P $P $P $P > "$T/b/package.yaml"; scan b "$T/b"
# (c) single case
cabal "$T/c" ${P}app "${P}QuickCheck >=2" "${P}Text"; scan c "$T/c"
# (d1) haskell fold-only attempt: declared lowercase, freeze pins mixed case
cabal "$T/d1" ${P}app "${P}quickcheck"; printf 'constraints: %sQuickCheck ==2.0\n' $P > "$T/d1/cabal.project.freeze"; printf 'packages: .\n' > "$T/d1/cabal.project"; scan d1 "$T/d1"
# (d2) both forms declared, freeze pins the mixed case
cabal "$T/d2" ${P}app "${P}quickcheck" "${P}QuickCheck"; printf 'constraints: %sQuickCheck ==2.0\n' $P > "$T/d2/cabal.project.freeze"; printf 'packages: .\n' > "$T/d2/cabal.project"; scan d2 "$T/d2"
# (e-npm) package-lock with a case pair
mkdir -p "$T/npm"; cat > "$T/npm/package.json" <<J
{"name":"${P}app","version":"1.0.0","dependencies":{"${P}JSONStream":"1.0.0","${P}jsonstream":"2.0.0"}}
J
cat > "$T/npm/package-lock.json" <<J
{"name":"${P}app","version":"1.0.0","lockfileVersion":3,"packages":{
"":{"name":"${P}app","version":"1.0.0","dependencies":{"${P}JSONStream":"1.0.0","${P}jsonstream":"2.0.0"}},
"node_modules/${P}JSONStream":{"version":"1.0.0"},
"node_modules/${P}jsonstream":{"version":"2.0.0"}}}
J
scan npm "$T/npm"
# (e-go) go.mod with a case pair
mkdir -p "$T/go"; cat > "$T/go/go.mod" <<G
module example.com/${P}app
go 1.21
require (
	github.com/${P}org/Logrus v1.0.0
	github.com/${P}org/logrus v2.0.0
)
G
printf 'github.com/%sorg/Logrus v1.0.0 h1:AAAA=\ngithub.com/%sorg/Logrus v1.0.0/go.mod h1:AAAA=\ngithub.com/%sorg/logrus v2.0.0 h1:BBBB=\ngithub.com/%sorg/logrus v2.0.0/go.mod h1:BBBB=\n' $P $P $P $P > "$T/go/go.sum"
scan go "$T/go"
# (e-maven) pom with a case pair
mkdir -p "$T/mvn"; cat > "$T/mvn/pom.xml" <<X
<project><modelVersion>4.0.0</modelVersion><groupId>org.${P}g</groupId><artifactId>${P}app</artifactId><version>1.0.0</version>
<dependencies>
<dependency><groupId>org.${P}g</groupId><artifactId>${P}Lib</artifactId><version>1.0.0</version></dependency>
<dependency><groupId>org.${P}g</groupId><artifactId>${P}lib</artifactId><version>2.0.0</version></dependency>
</dependencies></project>
X
scan mvn "$T/mvn"
for d in "$T"/out-*; do echo "== $(basename $d)"; grep -ci 'warn\|error' "$d/stderr" || true; done > "$OUT/stderr-counts.txt"
