#!/usr/bin/env bash
# Spec 1987 draft (#2120): one Gradle tree, scanned with an empty HOME and with
# a HOME whose Gradle cache holds the declared dependency's POM (which depends
# on one more coordinate). GRADLE_USER_HOME unset. usage: gradle-cache-probe.sh WAYBILL OUT_DIR
set -euo pipefail
BIN=$1; OUT=$2
rm -rf "${OUT:?}"; mkdir -p "$OUT/t" "$OUT/empty"
G=org.waybill.fixture.ext
C="$OUT/warm/.gradle/caches/modules-2/files-2.1/$G"
mkdir -p "$C/waybill-fixture-dep/1.0.0/0000000000000000000000000000000000000000" "$C/waybill-fixture-leaf/1.0.0/1111111111111111111111111111111111111111"
printf '%s\n' "rootProject.name = 'waybill-fixture-app'" > "$OUT/t/settings.gradle"
printf '%s\n' "plugins { id 'java' }" "dependencies { implementation '$G:waybill-fixture-dep:1.0.0' }" > "$OUT/t/build.gradle"
printf '%s\n' "<project><modelVersion>4.0.0</modelVersion><groupId>$G</groupId><artifactId>waybill-fixture-dep</artifactId><version>1.0.0</version><dependencies><dependency><groupId>$G</groupId><artifactId>waybill-fixture-leaf</artifactId><version>1.0.0</version></dependency></dependencies></project>" \
  > "$C/waybill-fixture-dep/1.0.0/0000000000000000000000000000000000000000/waybill-fixture-dep-1.0.0.pom"
printf '%s\n' "<project><modelVersion>4.0.0</modelVersion><groupId>$G</groupId><artifactId>waybill-fixture-leaf</artifactId><version>1.0.0</version></project>" \
  > "$C/waybill-fixture-leaf/1.0.0/1111111111111111111111111111111111111111/waybill-fixture-leaf-1.0.0.pom"
# Spec 1987 (T022): a third row, the warm HOME with --gradle-host-cache. A
# binary without the flag fails it, which is expected (printed as such).
for h in empty warm optin; do
  home=$h; args=()
  if [ "$h" = optin ]; then home=warm; args=(--gradle-host-cache); fi
  env -u GRADLE_USER_HOME -u WAYBILL_GRADLE_HOST_CACHE HOME="$OUT/$home" "$BIN" --offline sbom scan --path "$OUT/t" --no-deep-hash --format cyclonedx-json --output "$OUT/$h.cdx.json" ${args[@]+"${args[@]}"} >/dev/null 2>"$OUT/$h.err" \
    || { echo "$h	scan failed (a binary without --gradle-host-cache)"; continue; }
  jq -r --arg h "$h" '"\($h)\tcomponents=[" + ([.components[]?|recurse(.components[]?)|.purl]|map(select(.!=null and test("fixture")))|join(" ")) + "]\tcache-freshness=[" + ([.components[]?|recurse(.components[]?)|.properties[]?|select(.name=="waybill:cache-freshness")|.value]|unique|join(",")) + "]\tC104=" + ([.metadata.properties[]?|select(.name=="waybill:graph-completeness" or .name=="waybill:graph-completeness-reason")|.value]|join(" | "))' "$OUT/$h.cdx.json"
done
