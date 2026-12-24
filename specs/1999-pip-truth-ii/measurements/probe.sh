#!/usr/bin/env bash
# Spec 1999 probe (pip II). Builds each tree under OUT/trees, scans it
# offline (CycloneDX) with an empty HOME, prints the rows the spec cites.
#   probe.sh WAYBILL OUT
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
PY='[project]
name = "waybill-fixture-%s"
version = "0.1.0"
dependencies = []
'
# #2103
w vcs/requirements.txt 'git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0
'
# #2110 (scan root is editable/root)
w editable/root/requirements.txt 'waybill-fixture-exact==1.4.0
-e ../outside-a
../outside-b
'
w editable/outside-a/pyproject.toml "$(printf "$PY" a)"
w editable/outside-b/pyproject.toml "$(printf "$PY" b)"
# #1551
w cmake/CMakeLists.txt 'cmake_minimum_required(VERSION 3.20)
project(waybill_fixture_app)
find_package(openssl 1.1.0)
include(FetchContent)
FetchContent_Declare(openssl URL https://example.com/openssl-1.1.0.tar.gz)
'
# #2103: the same line in two files
w vcs-two/requirements.txt 'git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0
'
w vcs-two/requirements-dev.txt 'git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0
'
# #2110: editable forms inside the scan root
w editable-in/pyproject.toml "$(printf "$PY" app)"
w editable-in/sub/pyproject.toml "$(printf "$PY" sub)"
w editable-in/requirements.txt '-e .
-e ./sub
--editable=../elsewhere
-e git+https://github.com/example/waybill-fixture-vcs.git#egg=waybill-fixture-vcs
'
# #1551 control: find_package alone
w cmake-alone/CMakeLists.txt 'cmake_minimum_required(VERSION 3.20)
project(waybill_fixture_app)
find_package(openssl 1.1.0)
'
# #1551 reconciler path: an unpinned requirement beside a lock
w pip-recon/requirements.txt 'waybill-fixture-pad>=1.0
'
w pip-recon/pyproject.toml '[project]
name = "waybill-fixture-app"
version = "0.1.0"
dependencies = ["waybill-fixture-pad>=1.0"]
'
w pip-recon/uv.lock 'version = 1
requires-python = ">=3.9"

[[package]]
name = "waybill-fixture-pad"
version = "1.2.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "waybill-fixture-app"
version = "0.1.0"
source = { editable = "." }
dependencies = [{ name = "waybill-fixture-pad" }]
'
for t in vcs vcs-two editable/root editable-in cmake cmake-alone pip-recon; do
  n=$(echo $t | tr / _); mkdir -p "$OUT/$n.home"
  env HOME="$OUT/$n.home" "$WB" --offline sbom scan --path "$T/$t" --no-deep-hash --format cyclonedx-json --output "cyclonedx-json=$OUT/$n.cdx.json" > /dev/null 2> "$OUT/$n.err"
  echo "== $t (exit $?)"
  jq -r '..|objects|select(.purl? and (.purl|test("^pkg:(pypi|github|generic)")))|"  \(.purl) scope=\(.scope // "-") \([.properties[]?|select(.name|test("sbom-tier|unresolved-reason|requirement-ranges|source-files|source-manifests"))|"\(.name|sub("waybill:";""))=\(.value)"]|join(" "))"' "$OUT/$n.cdx.json" | sort -u
  jq -r '[.metadata.properties[]?|select(.name|test("graph-completeness|unnamed-declarations|cataloger-failures"))|"  \(.name|sub("waybill:";""))=\(.value)"]|.[]' "$OUT/$n.cdx.json"
  jq -r '[.dependencies[]?|select(.dependsOn|length>0)|"  edge \(.ref) -> \(.dependsOn|join(","))"]|.[]' "$OUT/$n.cdx.json"
done
