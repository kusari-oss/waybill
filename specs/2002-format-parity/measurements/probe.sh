#!/usr/bin/env bash
# Batch 8 probe (cross-format parity). probe.sh WAYBILL OUT
# Each tree is scanned in three formats into OUT/<tree>/ under the names
# `sbom parity-check` reads, then checked; the failing rows are printed.
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
# #1844: a lone versionless cabal project.
w hs-versionless/hs/waybill-fixture-hs.cabal 'cabal-version: 2.4
name: waybill-fixture-hs
build-depends: base
'
# #1775: a cargo project with no dependencies.
w cargo-alone/Cargo.toml '[package]
name = "waybill-fixture-rs"
version = "0.1.0"
edition = "2021"
'
w cargo-alone/Cargo.lock 'version = 3

[[package]]
name = "waybill-fixture-rs"
version = "0.1.0"
'
w cargo-alone/src/main.rs 'fn main(){}
'
# #1788: "no licence" declarations.
w no-licence/a/waybill-fixture-a.cabal 'cabal-version: 2.4
name: waybill-fixture-a
version: 1.0.0
license: NONE
'
w no-licence/web/package.json '{"name":"waybill-fixture-web","version":"1.0.0","license":"UNLICENSED","private":true}
'
# #1653, #1854: a CMake dataset list and a guarded fetch (cataloger_inputs.rs's shapes).
w cmake-data/CMakeLists.txt 'cmake_minimum_required(VERSION 3.25)
project(waybill_fixture_app)
include(FetchContent)
include(cmake/ClientMatrices.cmake)
FetchContent_Declare(waybill-fixture-fetched URL https://example.invalid/waybill-fixture-fetched-1.0.tar.gz)
add_subdirectory(sub)
'
w cmake-data/sub/CMakeLists.txt 'if(NOT TARGET waybill-fixture-dep)
FetchContent_Declare(waybill-fixture-dep GIT_REPOSITORY https://github.com/waybill-org/waybill-fixture-dep.git GIT_TAG v9.0)
endif()
'
w cmake-data/cmake/ClientMatrices.cmake 'set(TEST_MATRICES
  WaybillFixtureA/waybill-fixture-m1
  WaybillFixtureB/waybill-fixture-m2
  waybill-fixture-m3
)
set(TEST_MD5HASH
  aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  cccccccccccccccccccccccccccccccc
)
list(LENGTH TEST_MATRICES len)
math(EXPR len1 "${len} - 1")
foreach(i RANGE 0 ${len1})
  list(GET TEST_MATRICES ${i} m)
  list(GET TEST_MD5HASH ${i} md5)
  file(DOWNLOAD https://example.invalid/MM/${m}.tar.gz ${CMAKE_MATRICES_DIR}/m.tar.gz STATUS DL)
  file(MD5 ${CMAKE_MATRICES_DIR}/m.tar.gz hash)
endforeach()
'
for t in hs-versionless cargo-alone no-licence cmake-data; do
  d=$OUT/$t; mkdir -p "$d" "$OUT/$t.home"
  env HOME="$OUT/$t.home" "$WB" --offline sbom scan --path "$T/$t" --no-deep-hash --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$d/waybill.cdx.json" --output "spdx-2.3-json=$d/waybill.spdx.json" --output "spdx-3-json=$d/waybill.spdx3.json" > /dev/null 2> "$OUT/$t.err"
  env HOME="$OUT/$t.home" "$WB" --offline sbom parity-check --scan-dir "$d" --format json > "$OUT/$t.parity.json" 2>> "$OUT/$t.err"
  echo "== $t (scan + check exit $?)"
  jq -r '[.. | objects | select(.row_id? and (.status? // .verdict? // "") != "" )] | .[] | select((.status // .verdict) | tostring | test("pass|ok|Pass|Ok|na|NotApplicable|n/a") | not) | "  \(.row_id) \(.label // "") \(.status // .verdict) \(.per_format // .counts // "" | tostring)"' "$OUT/$t.parity.json" 2>/dev/null | cut -c1-200
done
