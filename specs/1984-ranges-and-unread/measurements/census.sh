#!/usr/bin/env bash
# Spec 1984 (T003): which committed test fixtures this spec can change.
#
#   census.sh <waybill binary> <work dir> [fixtures root]
#
# The positive control is this spec's own fixtures:
#   census.sh <bin> <dir> waybill-cli/tests/fixtures/declared_ranges
#
# 1. Every committed fixture directory holding one of the eleven manifests
#    without its lockfile, a conanfile, or a requirements file.
# 2. Each scanned (offline, empty HOME, --include-declared-deps), listing
#    package URLs whose version is a range, a dynamic version or
#    `unspecified`, and documents with one of pip's C341 reasons.
# 3. Test sources that write one of those manifests in code (not scanned;
#    the full suite covers them).
set -euo pipefail
B=$1 W=$2
mkdir -p "$W/home" "$W/o"
F=${3:-waybill-cli/tests/fixtures}
lock_for() {
  case "$1" in
    composer.json) echo composer.lock ;; Podfile) echo Podfile.lock ;; pubspec.yaml) echo pubspec.lock ;;
    mix.exs) echo mix.lock ;; rebar.config) echo rebar.lock ;; Chart.yaml) echo Chart.lock ;;
    build.gradle|build.gradle.kts) echo gradle.lockfile ;; *.csproj) echo packages.lock.json ;;
    *) echo "" ;;
  esac
}
dirs=$( { find "$F" \( -name composer.json -o -name Podfile -o -name pubspec.yaml -o -name mix.exs -o -name rebar.config \
            -o -name pom.xml -o -name build.gradle -o -name build.gradle.kts -o -name build.sbt -o -name Chart.yaml \
            -o -name '*.csproj' -o -name 'conanfile.*' -o -name 'requirements*.txt' \) -not -path "$F/public_corpus/*" \
            $( [ -z "${3:-}" ] && echo "-not -path waybill-cli/tests/fixtures/declared_ranges/*" ) 2>/dev/null; } | while read -r m; do
          l=$(lock_for "$(basename "$m")"); d=$(dirname "$m")
          if [ -z "$l" ] || [ ! -e "$d/$l" ]; then echo "$d"; fi
        done | sort -u)
echo "# $(echo "$dirs" | grep -c .) fixture directories" >&2
i=0
for d in $dirs; do
  i=$((i+1))
  out="$W/o/$i.cdx.json"
  HOME="$W/home" "$B" --offline sbom scan --path "$d" --no-deep-hash --include-declared-deps \
    --format cyclonedx-json --output "$out" >/dev/null 2>&1 || { echo "$d	SCAN-FAILED"; continue; }
  jq -r --arg d "$d" '
    ([.components[]? | .. | objects | select(has("purl")) | .purl
      | select(test("^pkg:(composer|cocoapods|hex|maven|helm|nuget|pub|conan|generic)/"))
      | select(test("@[^?#]*(%5E|%7E|%3C|%3E|%3D|%2A|%5B|%28|%2C|%20|\\^|~|<|>|=|\\*|\\[|\\(|,| |(^|[.@])(%2B|\\+)$|latest|@any$|dev-|unspecified|RELEASE$|LATEST$|!!)"))]
     | .[] | "\($d)\tVERSION\t\(.)"),
    ([.metadata.properties[]? | select(.name=="waybill:unnamed-declarations") | .value | fromjson | .[]
      | select(.reason | test("path-not-a-project|path-outside-scan-root|url-not-a-distribution"))]
     | if length > 0 then "\($d)\tPIP-REASONS\t\(length)" else empty end)' "$out"
done
echo "# code-written trees (test sources naming a manifest in a write):" >&2
grep -rln -E '"(composer\.json|Podfile|pubspec\.yaml|mix\.exs|rebar\.config|Chart\.yaml|build\.sbt|conanfile\.(txt|py))"' waybill-cli/tests/*.rs | sed 's/^/# /' >&2
