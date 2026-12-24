#!/usr/bin/env bash
# Batch 7 probe (one subject across formats). probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
HERE=$(cd "$(dirname "$0")" && pwd)
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
# #1634: only a CMakeLists.txt with find_package.
w cmake-zlib/CMakeLists.txt 'cmake_minimum_required(VERSION 3.20)
find_package(ZLIB REQUIRED)
'
# #1507: a one-package dpkg tree.
w dpkg/etc/os-release 'ID=debian
VERSION_ID="12"
'
w dpkg/var/lib/dpkg/status 'Package: waybill-fixture-osdep
Status: install ok installed
Version: 1.0.0
Architecture: amd64
Maintainer: Fixture
Description: fixture

'
# #2059, #2060: a clean checkout with two projects, so the subject is the repository.
w repo/a/go.mod 'module example.com/waybill-fixture-a

go 1.22
'
w repo/b/go.mod 'module example.com/waybill-fixture-b

go 1.22
'
( cd "$T/repo" && git init -q && git remote add origin https://github.com/example/waybill-fixture-repo.git && git add -A && git -c user.name=waybill -c user.email=waybill@example.invalid commit -qm init )
# #1804: a docker-save image with no RepoTags.
python3 -I "$HERE/mkimage.py" "$T/image.tar"
subjects() {
  local n=$1
  printf '  cdx=%s\n' "$(jq -r '.metadata.component.purl // .metadata.component["bom-ref"]' "$OUT/$n.cdx.json")"
  printf '  spdx2.3 describes=%s name=%s\n' "$(jq -r '. as $d | ($d.documentDescribes[0]) as $r | ($d.packages[]|select(.SPDXID==$r)|([.externalRefs[]?|select(.referenceType=="purl")|.referenceLocator][0] // .name))' "$OUT/$n.spdx.json")" "$(jq -r '.name' "$OUT/$n.spdx.json")"
  printf '  spdx3 root=%s name=%s\n' "$(jq -r '."@graph" as $g | ([$g[]|select(.type=="SpdxDocument")][0].rootElement[0]) as $r | ([$g[]|select(.spdxId==$r)][0]) as $e | (if $e.type=="software_Sbom" then ([$g[]|select(.spdxId==$e.rootElement[0])][0]) else $e end) | (.software_packageUrl // .name)' "$OUT/$n.spdx3.json")" "$(jq -r '[."@graph"[]|select(.type=="SpdxDocument")][0].name' "$OUT/$n.spdx3.json")"
  printf '  heuristic=%s\n' "$(jq -r '[.metadata.properties[]?|select(.name=="waybill:root-selection-heuristic")|.value][0] // "-"' "$OUT/$n.cdx.json")"
  grep -hoE 'WARN [^ ]+: (root-component selected via heuristic[^;]*|SPDX document name uses repository identity[^;]*)' "$OUT/$n.err" | sed 's/^/  warn: /' | cut -c1-200
  grep -oE 'selected=[^ ]+' "$OUT/$n.err" | sed 's/^/  warn /'
}
scan() {
  local n=$1; shift; mkdir -p "$OUT/$n.home"
  env HOME="$OUT/$n.home" "$WB" --offline sbom scan "$@" --no-deep-hash --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$n.cdx.json" --output "spdx-2.3-json=$OUT/$n.spdx.json" --output "spdx-3-json=$OUT/$n.spdx3.json" > /dev/null 2> "$OUT/$n.err"
  echo "== $n (exit $?)"; subjects "$n"
}
scan cmake-zlib --path "$T/cmake-zlib"
scan dpkg --path "$T/dpkg"
scan repo --path "$T/repo"
scan image --image "$T/image.tar"
