#!/usr/bin/env bash
# Spec 1984 (analyze, I1/I2): explicitly exact version forms, and a Maven
# version that does not start with a digit, with no lockfile.
#   exactforms-probe.sh <waybill binary> <work dir>
set -euo pipefail
B=$1 W=$2
rm -rf "${W:?}/t" "${W:?}/o"; mkdir -p "$W/t" "$W/o" "$W/home"
t() { mkdir -p "$W/t/$1/$(dirname "$2")"; cat > "$W/t/$1/$2"; }
t composer composer.json <<'EOF'
{"name":"waybill-fixture/app","require":{"waybill-fixture/eq":"=1.4.0","waybill-fixture/eqeq":"==1.4.0","waybill-fixture/v":"v1.4.0"}}
EOF
t cocoapods Podfile <<'EOF'
target 'App' do
  pod 'WaybillFixtureEq', '= 1.4.0'
end
EOF
t mix mix.exs <<'EOF'
defmodule App.MixProject do
  use Mix.Project
  def project, do: [app: :app, version: "1.0.0", deps: deps()]
  defp deps, do: [{:waybill_fixture_eq, "== 1.4.0"}]
end
EOF
t maven pom.xml <<'EOF'
<project><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>app</artifactId><version>1.0.0</version><dependencies><dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-hard</artifactId><version>[1.4.0]</version></dependency><dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-r09</artifactId><version>r09</version></dependency></dependencies></project>
EOF
t gradle build.gradle <<'EOF'
plugins { id 'java' }
dependencies { implementation 'org.waybill.fixture:waybill-fixture-strict:1.4.0!!' }
EOF
t nuget app/App.csproj <<'EOF'
<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Waybill.Fixture.Hard" Version="[1.4.0]" /></ItemGroup></Project>
EOF
for d in "$W"/t/*/; do
  n=$(basename "$d")
  HOME="$W/home" "$B" --offline sbom scan --path "$d" --no-deep-hash --include-declared-deps \
    --format cyclonedx-json --output "$W/o/$n.cdx.json" 2>"$W/o/$n.log" || { echo "$n: SCAN FAILED"; continue; }
  jq -r --arg n "$n" '[.components[]? | .. | objects | select(has("purl")) | select(.purl | test("fixture|Fixture")) | "\($n)\t\(.purl)"] | .[]' "$W/o/$n.cdx.json"
done
