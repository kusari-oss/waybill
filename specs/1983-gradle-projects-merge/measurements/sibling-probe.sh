#!/usr/bin/env bash
# Spec 1983: the subject of a tree holding two unrelated projects in sibling
# directories, a cabal package in hs/ and a JVM project in jvmapp/.
#
#   sibling-probe.sh <waybill binary> <work dir>
#
# Prints the subject for jvmapp/pom.xml and for jvmapp/build.gradle. On main
# (543f447) the Maven module ties with the cabal package and the subject is
# the placeholder <tree>@0.0.0, while the Gradle project is no candidate and
# the cabal package wins. Under analyze G1 a Gradle project was a main-module
# and tied as the Maven module does; G1 was superseded (no role,
# subject.md), and the head then gives the base's answers.
set -euo pipefail
B=$1 T=$2
rm -rf "${T:?}/tree" "${T:?}/home"
mkdir -p "$T/tree/hs" "$T/tree/jvmapp" "$T/home"
printf 'cabal-version: 2.4\nname: waybill-fixture-hs\nversion: 1.0.0\nlibrary\n  build-depends: base\n' > "$T/tree/hs/waybill-fixture-hs.cabal"
printf '<project><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-jvm</artifactId><version>1.0.0</version></project>\n' > "$T/tree/jvmapp/pom.xml"
subject() { HOME="$T/home" "$B" --offline sbom scan --path "$T/tree" --no-deep-hash --format cyclonedx-json --output "cyclonedx-json=$T/o.cdx.json" 2>/dev/null; jq -r '.metadata.component."bom-ref"' "$T/o.cdx.json"; }
echo "maven sibling:  $(subject)"
rm "$T/tree/jvmapp/pom.xml"
printf "plugins { id 'java' }\n" > "$T/tree/jvmapp/build.gradle"
echo "gradle sibling: $(subject)"
