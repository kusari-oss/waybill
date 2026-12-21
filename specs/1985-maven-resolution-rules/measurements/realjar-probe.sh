#!/usr/bin/env bash
# A real JAR and POM (junit:junit:4.13.2, from Maven Central) in a local
# repository inside the scanned tree. Usage: realjar-probe.sh WAYBILL_BIN OUT_DIR
# Downloads go to their own directory; the scan is --offline with an empty HOME.
set -euo pipefail
B=$1; W=$2
rm -rf "${W:?}"; mkdir -p "$W/dl" "$W/home"
for f in junit-4.13.2.jar junit-4.13.2.pom; do
  curl -sS -A waybill-measurement-probe -o "$W/dl/$f" "https://repo.maven.apache.org/maven2/junit/junit/4.13.2/$f"
done
R=$W/t/root/.m2/repository/junit/junit/4.13.2; mkdir -p "$R" "$W/t/app"
cp "$W/dl/junit-4.13.2.jar" "$W/dl/junit-4.13.2.pom" "$R/"
printf '<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version><dependencies><dependency><groupId>junit</groupId><artifactId>junit</artifactId><version>4.13.2</version></dependency></dependencies></project>\n' > "$W/t/app/pom.xml"
HOME="$W/home" "$B" --offline sbom scan --path "$W/t" --no-deep-hash --format cyclonedx-json --output "$W/o.cdx.json" 2>/dev/null
jq -r '[.components[]? | .. | objects | select(has("purl")) | "\(.purl | split("?")[0]) [\(.type)] orphan=\([(.properties//[])[] | select(.name=="waybill:orphan-reason") | .value][0] // "-")"] | .[]' "$W/o.cdx.json"
