#!/usr/bin/env bash
# Spec 1995 probe: build each case's tree under OUT/trees, scan it offline in
# all three formats with an empty HOME, and print the rows the spec cites.
#   probe.sh WAYBILL OUT
# The gem case copies `gem/simple-bundle` from the fixtures cache
# (WAYBILL_FIXTURES_DIR, or ~/.cache/waybill/fixtures/<tests/fixtures.rev>).
set -u
WB=$1; OUT=$2
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../../.." && pwd)
FX=${WAYBILL_FIXTURES_DIR:-$HOME/.cache/waybill/fixtures/$(cat "$repo/tests/fixtures.rev")}
T=$OUT/trees; mkdir -p "$T"
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
PY='[project]
name = "waybill-fixture-app"
version = "1.0.0"
dependencies = ["waybill-fixture-c==3.0.0"]
'
# #2146: a gem and a pypi component naming a dependency the lock does not hold.
cp -R "$FX/gem/simple-bundle" "$T/gem-c115"
w uv-c115/pyproject.toml '[project]
name = "waybill-fixture-app"
version = "1.0.0"
dependencies = ["waybill-fixture-a"]
'
w uv-c115/uv.lock 'version = 1
requires-python = ">=3.11"

[[package]]
name = "waybill-fixture-app"
version = "1.0.0"
source = { virtual = "." }
dependencies = [{ name = "waybill-fixture-a" }]

[[package]]
name = "waybill-fixture-a"
version = "1.0.0"
source = { registry = "https://pypi.org/simple" }
dependencies = [{ name = "waybill-fixture-missing" }]
'
# #1207: a cargo project with CI scripts; the control has none.
CARGO_TOML='[package]
name = "waybill-fixture-tool"
version = "1.0.0"
edition = "2021"
'
CARGO_LOCK='version = 4

[[package]]
name = "waybill-fixture-tool"
version = "1.0.0"
'
for t in cargo-scripts cargo-plain; do w $t/Cargo.toml "$CARGO_TOML"; w $t/Cargo.lock "$CARGO_LOCK"; w $t/src/main.rs 'fn main() {}
'; done
w cargo-scripts/ci/utils.sh '#!/bin/sh
echo waybill-fixture
'
w cargo-scripts/scripts/copy-examples '#!/usr/bin/env bash
echo waybill-fixture
'
chmod +x "$T/cargo-scripts/ci/utils.sh" "$T/cargo-scripts/scripts/copy-examples"
# #1584: a native manifest beside another ecosystem's project, and alone.
for k in vcpkg conan fetch; do w $k-root/pyproject.toml "$PY"; mkdir -p "$T/$k-alone"; done
for t in vcpkg-root vcpkg-alone; do w $t/vcpkg.json '{"name":"waybill-fixture-native","version":"1.0.0","dependencies":["waybill-fixture-port"]}
'; done
for t in conan-root conan-alone; do w $t/conanfile.txt '[requires]
waybill-fixture-conan/1.2.3
'; done
for t in fetch-root fetch-alone; do w $t/CMakeLists.txt 'cmake_minimum_required(VERSION 3.24)
project(waybill-fixture-native VERSION 1.0.0)
include(FetchContent)
FetchContent_Declare(waybill_fixture_dep GIT_REPOSITORY https://github.com/example-invalid/waybill-fixture-dep.git GIT_TAG v2.0.0)
FetchContent_MakeAvailable(waybill_fixture_dep)
'; done
for d in "$T"/*/; do (cd "$d" && git init -q && git add -A && git -c user.email=probe@example.invalid -c user.name=probe commit -q -m probe); done

prop() { jq -r --arg k "$2" '[.metadata.properties[]?|select(.name==$k)|.value][0] // "-"' "$1"; }
for d in "$T"/*/; do
  t=$(basename "$d"); h="$OUT/$t.home"; mkdir -p "$h"
  env HOME="$h" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z "$WB" --offline sbom scan --path "$d" --no-deep-hash \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" --output "spdx-2.3-json=$OUT/$t.spdx.json" --output "spdx-3-json=$OUT/$t.spdx3.json" \
    > /dev/null 2> "$OUT/$t.err"
  echo "== $t exit=$?"
  c=$OUT/$t.cdx.json; [ -f "$c" ] || continue
  root=$(jq -r '.metadata.component."bom-ref"' "$c")
  echo "  root=$(jq -r '.metadata.component.purl // ."metadata".component."bom-ref"' "$c")"
  echo "  C104=$(prop "$c" waybill:graph-completeness)  C105=$(prop "$c" waybill:graph-completeness-reason)"
  echo "  root dependsOn: $(jq -c --arg r "$root" '[.dependencies[]?|select(.ref==$r)|.dependsOn[]?]' "$c")"
  echo "  root claimed complete: $(jq --arg r "$root" '[.compositions[]?|select(.aggregate=="complete" and (.dependencies//[])==[$r])]|length>0' "$c")"
  jq -r '..|objects|select(has("purl") and has("properties"))|select([.properties[]?|select(.name=="waybill:unresolved-declared-dep")]|length>0)|"  C115 \(.purl): \([.properties[]|select(.name=="waybill:unresolved-declared-dep")|.value]|join(","))"' "$c"
  jq -r '([.dependencies[]? | .dependsOn[]?]) as $in | ([.dependencies[]? | select((.dependsOn//[])|length>0) | .ref]) as $out |
    [..|objects|select(has("bom-ref") and has("properties"))|select([.properties[]?|select(.name=="waybill:component-tier" and .value=="file")]|length>0)] as $fs |
    "  file-tier=\($fs|length) with no edge=\([$fs[]|."bom-ref" as $x|select(($in|index($x))==null and ($out|index($x))==null)]|length)"' "$c"
  jq -r '..|objects|select(.purl? and (.purl|test("^pkg:(vcpkg|conan|github|generic)/waybill-fixture")))|"  \(.purl) orphan-reason=\([.properties[]?|select(.name=="waybill:orphan-reason")|.value]|join(",") )"' "$c"
done
