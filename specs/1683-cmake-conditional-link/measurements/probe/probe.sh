#!/bin/bash
# Usage: probe.sh <waybill binary> <output dir>. Scans one tree per case and
# prints: case, CycloneDX scope, C122, C235.
# Spec 1683 control probe (#1655): one installed-library record linked by
# directory + plain name under each enclosing condition from #1639's table.
set -u
BIN=$1; OUT=$2; mkdir -p "$OUT"
LINK='  target_link_directories(t PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/shared/sdk/lnx/lib)
  target_link_libraries(t PRIVATE waybill-fixture-sdk)'
case_() { # name, cmake body
  d="$OUT/$1"; mkdir -p "$d/shared/sdk/lnx/lib/cmake/waybill-fixture-sdk"
  printf 'set(PACKAGE_VERSION "1.0.0")\n' > "$d/shared/sdk/lnx/lib/cmake/waybill-fixture-sdk/waybill-fixture-sdkConfigVersion.cmake"
  printf 'project(top)\n%s\n' "$2" > "$d/CMakeLists.txt"
  "$BIN" sbom scan --path "$d" --format cyclonedx-json --output "$d.cdx.json" >/dev/null 2>"$d.log" || { echo "$1: scan failed"; return; }
  jq -r --arg n "$1" '.components[] | select(.name=="waybill-fixture-sdk") |
    [$n, (.scope // "required"),
     ((.properties // [])[] | select(.name=="waybill:optional-derivation") | .value) // "-",
     ((.properties // [])[] | select(.name=="waybill:cmake-link-conditions") | .value) // "-"] | @tsv' "$d.cdx.json"
}
case_ none            "$LINK"
case_ if-linux        "if(CMAKE_SYSTEM_NAME STREQUAL \"Linux\")
$LINK
endif()"
case_ if-unix         "if(UNIX)
$LINK
endif()"
case_ else-of-win32   "if(WIN32)
else()
$LINK
endif()"
case_ superbuild      "if(NOT CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
$LINK
endif()"
case_ option-on       "option(X \"\" ON)
if(X)
$LINK
endif()"
case_ option-off      "option(X \"\" OFF)
if(X)
$LINK
endif()"
case_ unknown-var     "if(SOME_UNSET_THING)
$LINK
endif()"
case_ function-body   "function(helper)
$LINK
endfunction()
helper()"
# With a matching package search beside the link (spec 1641 evaluates it).
SEARCH='  find_package(waybill-fixture-sdk)'
case_ search+link-if-unix   "if(UNIX)
$SEARCH
$LINK
endif()"
case_ search+link-option-off "option(X \"\" OFF)
if(X)
$SEARCH
$LINK
endif()"
