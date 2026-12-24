#!/usr/bin/env bash
# Batch 9 probe (archives and paths). probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
HERE=$(cd "$(dirname "$0")" && pwd)
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; chmod "${3:-644}" "$T/$1"; }
SH='#!/bin/sh\necho waybill-fixture\n'
# #1881: an excluded directory, in the tree and inside an archive.
w excl/vendor-tools/waybill-fixture-tool "$(printf "$SH")" 755
python3 -I "$HERE/mktar.py" "$T/excl/waybill-fixture-bundle.tar" "vendor-tools/waybill-fixture-tool=$SH:755" "waybill-fixture-kept=$SH:755"
# #1880: build/ directories, in the tree and inside an archive.
w skip/build/waybill-fixture-top-built "$(printf "$SH")" 755
python3 -I "$HERE/mktar.py" "$T/skip/waybill-fixture-bundle.tar" "build/waybill-fixture-member-built=$SH:755" "waybill-fixture-member-run=$SH:755"
# #1977: a crate inside an archive, with a divergent copy.
CT='[package]\nname = "waybill-fixture-twin"\nversion = "0.1.0"\nedition = "2021"\n'
CT2='[package]\nname = "waybill-fixture-twin"\nversion = "0.2.0"\nedition = "2021"\n'
mkdir -p "$T/twin"
python3 -I "$HERE/mktar.py" "$T/twin/waybill-fixture-member.tar" "crates/waybill-fixture-twin/Cargo.toml=$CT" "crates/waybill-fixture-twin/src/lib.rs=\n" "mirrors/waybill-fixture-twin/Cargo.toml=$CT2" "mirrors/waybill-fixture-twin/src/lib.rs=\n"
ln -sfn "$T/twin" "$OUT/twin-link"
# #1856: a Yocto layer with an append.
w yocto/meta-waybill-fixture/conf/layer.conf 'BBPATH .= ":${LAYERDIR}"
BBFILES += "${LAYERDIR}/recipes-*/*/*.bb ${LAYERDIR}/recipes-*/*/*.bbappend"
BBFILE_COLLECTIONS += "waybill-fixture"
'
w yocto/meta-waybill-fixture/recipes-x/waybill-fixture-recipe/waybill-fixture-recipe_1.2.3.bb 'SUMMARY = "fixture"
LICENSE = "MIT"
'
w yocto/meta-waybill-fixture/recipes-x/waybill-fixture-recipe/waybill-fixture-recipe_%.bbappend 'FILESEXTRAPATHS:prepend := "${THISDIR}/files:"
'
# #1979 part 2: a find_package in the parent and in an archive member.
w finds/CMakeLists.txt 'cmake_minimum_required(VERSION 3.20)
project(waybill_fixture_app)
find_package(ZLIB REQUIRED)
'
python3 -I "$HERE/mktar.py" "$T/finds/waybill-fixture-src.tar" 'CMakeLists.txt=cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture_member)\nfind_package(PNG REQUIRED)\n'
scan() {
  local n=$1 p=$2; shift 2; mkdir -p "$OUT/$n.home"
  env HOME="$OUT/$n.home" RUST_LOG=info NO_COLOR=1 "$WB" --offline sbom scan --path "$p" --root-name waybill-fixture-root --no-deep-hash --format cyclonedx-json "$@" --output "cyclonedx-json=$OUT/$n.cdx.json" > /dev/null 2> "$OUT/$n.err"
  echo "== $n (exit $?)"
}
prop() { jq -r --arg k "$2" '[.metadata.properties[]?|select(.name==$k)|.value][0] // "-"' "$1"; }
scan excl "$T/excl" --exclude-path '**/vendor-tools'
jq -r '..|objects|select(.purl? or .name?)|select((.name // "")|test("waybill-fixture-(tool|kept)"))|"  \(.name) files=\([.properties[]?|select(.name=="waybill:source-files")|.value]|join(","))"' "$OUT/excl.cdx.json" | sort -u
scan skip "$T/skip"
jq -r '..|objects|select((.name // "")|test("waybill-fixture-(top|member)"))|"  \(.name)"' "$OUT/skip.cdx.json" | sort -u
echo "  C168 skipped-build-dirs=$(prop "$OUT/skip.cdx.json" waybill:file-inventory-skipped-build-dirs)"
scan twin-canonical "$(cd "$T/twin" && pwd -P)"
jq -r '..|objects|select(.purl? and (.purl|test("waybill-fixture-twin")))|"  \(.purl) member=\([.properties[]?|select(.name=="waybill:workspace-member")|.value]|join(","))"' "$OUT/twin-canonical.cdx.json" | sort -u
scan twin-link "$OUT/twin-link"
jq -r '..|objects|select(.purl? and (.purl|test("waybill-fixture-twin")))|"  \(.purl) member=\([.properties[]?|select(.name=="waybill:workspace-member")|.value]|join(","))"' "$OUT/twin-link.cdx.json" | sort -u
scan yocto "$T/yocto"
jq -r '..|objects|select(.properties?)|.properties[]|select(.name=="waybill:bbappend-applied")|"  bbappend-applied=\(.value)"' "$OUT/yocto.cdx.json" | sort -u | sed "s#$T#<trees>#; s#$(cd "$T" && pwd -P)#<trees-canonical>#"
scan finds "$T/finds"
echo "  C237=$(prop "$OUT/finds.cdx.json" waybill:cmake-find-coverage)"
grep -oE 'summaries_not_merged=[0-9]+' "$OUT/finds.err" | sort -u | sed 's/^/  /'
