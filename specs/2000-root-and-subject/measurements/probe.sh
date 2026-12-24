#!/usr/bin/env bash
# Batch 6 probe (root and subject). probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
REPO=$(git -C "$(dirname "$0")" rev-parse --show-toplevel 2>/dev/null || pwd)
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
CARGO_TOML='[package]
name = "waybill-fixture-rs"
version = "0.1.0"
edition = "2021"
'
CARGO_LOCK='version = 3

[[package]]
name = "waybill-fixture-rs"
version = "0.1.0"
'
lockv3() { printf '{"name":"%s","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"%s","version":"1.0.0"}}}' "$1" "$1"; }
# #2149: two source tarballs with a Gemfile each (spec 1993's builder).
python3 -I "$REPO/specs/1993-component-names/measurements/mkarchives.py" "$T/gen" > /dev/null
mv "$T/gen/archive-two" "$T/archive-two"; rm -rf "$T/gen"
# #1851: cargo in rust/, npm in web/, npm in legacy/ with a v1 lockfile.
for t in lost lost-control; do
  w $t/rust/Cargo.toml "$CARGO_TOML"; w $t/rust/Cargo.lock "$CARGO_LOCK"
  w $t/web/package.json '{"name":"waybill-fixture-web","version":"1.0.0"}'
  w $t/web/package-lock.json "$(lockv3 waybill-fixture-web)"
  w $t/legacy/package.json '{"name":"waybill-fixture-legacy","version":"1.0.0"}'
done
w lost/legacy/package-lock.json '{"name":"waybill-fixture-legacy","version":"1.0.0","lockfileVersion":1,"dependencies":{}}'
w lost-control/legacy/package-lock.json "$(lockv3 waybill-fixture-legacy)"
# #1585: a lone tool manifest; a lone project inside a git submodule.
w tool/tools/package.json '{"name":"waybill-fixture-tool","version":"1.0.0"}'
w tool/README.md 'repo
'
w submodule/.gitmodules '[submodule "x"]
	path = third_party/x
	url = https://github.com/example/waybill-fixture-x.git
'
w submodule/third_party/x/pyproject.toml '[project]
name = "waybill-fixture-x"
version = "2.0.0"
dependencies = []
'
w submodule/README.md 'repo
'
# #1867: a go module at the top of a tree whose other project is pip (a
# directory marker) one level down: the LCP rule should pick the go module.
w lcp/go.mod 'module example.com/waybill-fixture-top

go 1.22
'
w lcp/py/pyproject.toml '[project]
name = "waybill-fixture-py"
version = "1.0.0"
dependencies = []
'
w lcp-npm/go.mod 'module example.com/waybill-fixture-top

go 1.22
'
w lcp-npm/js/package.json '{"name":"waybill-fixture-js","version":"1.0.0"}'
w lcp-npm/js/package-lock.json "$(lockv3 waybill-fixture-js)"
for t in archive-two lost lost-control tool submodule lcp lcp-npm; do
  mkdir -p "$OUT/$t.home"
  env HOME="$OUT/$t.home" "$WB" --offline sbom scan --path "$T/$t" --no-deep-hash --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" --output "spdx-2.3-json=$OUT/$t.spdx.json" --output "spdx-3-json=$OUT/$t.spdx3.json" > /dev/null 2> "$OUT/$t.err"
  c=$OUT/$t.cdx.json
  echo "== $t (exit $?) root=$(jq -r '.metadata.component["bom-ref"]' "$c") heuristic=$(jq -r '[.metadata.properties[]?|select(.name=="waybill:root-selection-heuristic")|.value][0] // "-"' "$c" | cut -c1-120)"
  jq -r '[.metadata.properties[]?|select(.name|test("graph-completeness|orphan|lost"))|"  \(.name|sub("waybill:";""))=\(.value)"]|.[]' "$c" | cut -c1-200
  jq -r '..|objects|select(.purl? and ([.properties[]?|select(.name=="waybill:orphan-reason")]|length>0))|"  orphan \(.purl): \([.properties[]?|select(.name=="waybill:orphan-reason")|.value]|join(","))"' "$c" | sort -u
done
