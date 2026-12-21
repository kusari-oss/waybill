#!/usr/bin/env bash
# Spec 1984: dependencies declared with no version (an SDK, path or git
# dependency, or no constraint), with no lockfile. Prints each component's
# package URL and its waybill:requirement-ranges.
#   noversion-probe.sh <waybill binary> <work dir>
set -euo pipefail
B=$1 W=$2
rm -rf "${W:?}/t" "${W:?}/o"; mkdir -p "$W/t" "$W/o" "$W/home"
t() { mkdir -p "$W/t/$1/$(dirname "$2")"; cat > "$W/t/$1/$2"; }
t pub pubspec.yaml <<'EOF'
name: waybill_fixture_app
dependencies:
  flutter:
    sdk: flutter
  waybill_fixture_path:
    path: ../waybill_fixture_path
  waybill_fixture_git:
    git: https://github.com/example/waybill_fixture_git.git
  waybill_fixture_bare:
EOF
t cocoapods Podfile <<'EOF'
target 'App' do
  pod 'WaybillFixtureBare'
  pod 'WaybillFixturePath', :path => '../WaybillFixturePath'
  pod 'WaybillFixtureGit', :git => 'https://github.com/example/WaybillFixtureGit.git'
end
EOF
t elixir mix.exs <<'EOF'
defmodule App.MixProject do
  use Mix.Project
  def project, do: [app: :app, version: "1.0.0", deps: deps()]
  defp deps do
    [{:waybill_fixture_path, path: "../waybill_fixture_path"}, {:waybill_fixture_git, github: "example/waybill_fixture_git"}, {:waybill_fixture_bare, ">= 0.0.0"}]
  end
end
EOF
t nuget app/App.csproj <<'EOF'
<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Waybill.Fixture.Central" /></ItemGroup></Project>
EOF
t helm Chart.yaml <<'EOF'
apiVersion: v2
name: waybill-fixture-chart
version: 1.0.0
dependencies:
  - name: waybill-fixture-nover
    repository: https://example.invalid/charts
EOF
for d in "$W"/t/*/; do
  n=$(basename "$d")
  HOME="$W/home" "$B" --offline sbom scan --path "$d" --no-deep-hash --include-declared-deps \
    --format cyclonedx-json --output "$W/o/$n.cdx.json" 2>"$W/o/$n.log" || { echo "$n: SCAN FAILED"; continue; }
  jq -r --arg n "$n" '[.components[]? | .. | objects | select(has("purl")) | "\($n)\t\(.purl)\tranges=\([(.properties//[])[] | select(.name=="waybill:requirement-ranges") | .value][0] // "-")"] | if length == 0 then ["\($n)\t(no components)"] else . end | .[]' "$W/o/$n.cdx.json"
done
