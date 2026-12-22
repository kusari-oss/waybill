#!/usr/bin/env bash
# Spec 1987 draft (#2121, #2122): where a declared Maven dependency's POM is,
# and whether its edge to its own dependency reaches the document.
# usage: edges-probe.sh WAYBILL OUT_DIR
set -euo pipefail
BIN=$1; OUT=$2
rm -rf "${OUT:?}"; mkdir -p "$OUT"
G=org.waybill.fixture.ext; GP=org/waybill/fixture/ext
POM='<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-dep</artifactId><version>1.0.0</version></dependency></dependencies></project>'
DEP_POM="<project><modelVersion>4.0.0</modelVersion><groupId>$G</groupId><artifactId>waybill-fixture-dep</artifactId><version>1.0.0</version><dependencies><dependency><groupId>$G</groupId><artifactId>waybill-fixture-child</artifactId><version>1.0.0</version></dependency></dependencies></project>"
CHILD_POM="<project><modelVersion>4.0.0</modelVersion><groupId>$G</groupId><artifactId>waybill-fixture-child</artifactId><version>1.0.0</version></project>"
jar() { mkdir -p "$(dirname "$1")"; python3 -I -c 'import sys,zipfile; z=zipfile.ZipFile(sys.argv[1],"w"); z.writestr("META-INF/MANIFEST.MF","Manifest-Version: 1.0\n"); z.close()' "$1"; }
repo() { # repo ROOT WITH_JAR
  local r=$1
  mkdir -p "$r/$GP/waybill-fixture-dep/1.0.0" "$r/$GP/waybill-fixture-child/1.0.0"
  printf '%s\n' "$DEP_POM" > "$r/$GP/waybill-fixture-dep/1.0.0/waybill-fixture-dep-1.0.0.pom"
  printf '%s\n' "$CHILD_POM" > "$r/$GP/waybill-fixture-child/1.0.0/waybill-fixture-child-1.0.0.pom"
  jar "$r/$GP/waybill-fixture-child/1.0.0/waybill-fixture-child-1.0.0.jar"
  if [ "$2" = yes ]; then jar "$r/$GP/waybill-fixture-dep/1.0.0/waybill-fixture-dep-1.0.0.jar"; fi
}
case_() { # NAME TREE_REPO(yes|nojar|none) HOST_REPO(yes|none) FLAG
  local n=$1 d="$OUT/$1"; mkdir -p "$d/t" "$d/home"
  printf '%s\n' "$POM" > "$d/t/pom.xml"
  case $2 in yes) repo "$d/t/root/.m2/repository" yes;; nojar) repo "$d/t/root/.m2/repository" no;; esac
  [ "$3" = yes ] && repo "$d/home/.m2/repository" yes
  HOME="$d/home" "$BIN" --offline sbom scan --path "$d/t" --no-deep-hash --format cyclonedx-json --output "$d/o.cdx.json" $4 >/dev/null 2>"$d/err" || { echo "$n: scan failed"; return; }
  jq -r --arg n "$n" '
    def comps: [.components[]? | recurse(.components[]?)];
    ([.compositions[]? | select(.dependencies) | {agg: .aggregate, refs: .dependencies}]) as $recs
    | (comps | map(select(.purl|test("fixture-(dep|child)"))) | map(.purl) | join(" ")) as $cs
    | ([.dependencies[]? | select(.ref|test("fixture-dep")) | .dependsOn[]?] | map(split("/")[-1]) | join(" ")) as $edges
    | (comps[] | select(.purl|test("fixture-dep@")) | .["bom-ref"]) as $r
    | "\($n)\tcomponents=[\($cs | gsub("pkg:maven/org.waybill.fixture.ext/"; ""))]\tdep-edges=[\($edges)]\tdep-claim=\([$recs[]|select(.refs|index($r))|.agg]|join(","))"' "$d/o.cdx.json"
}
case_ tree-with-jar yes none ""
case_ tree-pom-no-jar nojar none ""
case_ host-no-flag none yes ""
case_ host-flag none yes --maven-host-repository
