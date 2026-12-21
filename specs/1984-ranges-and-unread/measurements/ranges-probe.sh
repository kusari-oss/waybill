#!/usr/bin/env bash
# Ranges probe: one synthetic tree per ecosystem, each declaring a range, a
# dynamic or floating version, and an exact version (the control), with no
# lockfile. Prints every component whose purl version looks like a range.
#   ranges-probe.sh <waybill binary> <work dir>
set -euo pipefail
B=$1 W=$2
rm -rf "${W:?}/t" "${W:?}/o"; mkdir -p "$W/t" "$W/o" "$W/home"
t() { mkdir -p "$W/t/$1/$(dirname "$2")"; cat > "$W/t/$1/$2"; }
t composer composer.json <<'EOF'
{"name":"waybill-fixture/app","require":{"waybill-fixture/lib":"^1.2","waybill-fixture/other":">=2.0 <3.0","waybill-fixture/star":"1.*","waybill-fixture/exact":"1.4.0"}}
EOF
t pub pubspec.yaml <<'EOF'
name: waybill_fixture_app
version: 1.0.0
dependencies:
  waybill_fixture_lib: ^1.2.0
  waybill_fixture_other: '>=2.0.0 <3.0.0'
  waybill_fixture_any: any
  waybill_fixture_exact: 1.4.0
EOF
t gem Gemfile <<'EOF'
source 'https://rubygems.org'
gem 'waybill-fixture-lib', '~> 1.2'
gem 'waybill-fixture-other', '>= 2.0', '< 3.0'
gem 'waybill-fixture-exact', '1.4.0'
EOF
t cocoapods Podfile <<'EOF'
platform :ios, '15.0'
target 'WaybillFixtureApp' do
  pod 'WaybillFixtureLib', '~> 1.2'
  pod 'WaybillFixtureOther', '>= 2.0'
  pod 'WaybillFixtureExact', '1.4.0'
end
EOF
t swift Package.swift <<'EOF'
// swift-tools-version:5.7
import PackageDescription
let package = Package(
  name: "WaybillFixtureApp",
  dependencies: [
    .package(url: "https://github.com/example/waybill-fixture-from.git", from: "1.2.0"),
    .package(url: "https://github.com/example/waybill-fixture-range.git", "1.0.0"..<"2.0.0"),
    .package(url: "https://github.com/example/waybill-fixture-exact.git", exact: "1.4.0"),
  ]
)
EOF
t elixir mix.exs <<'EOF'
defmodule WaybillFixtureApp.MixProject do
  use Mix.Project
  def project, do: [app: :waybill_fixture_app, version: "1.0.0", deps: deps()]
  defp deps do
    [
      {:waybill_fixture_lib, "~> 1.2"},
      {:waybill_fixture_other, ">= 2.0.0 and < 3.0.0"},
      {:waybill_fixture_exact, "1.4.0"}
    ]
  end
end
EOF
t erlang rebar.config <<'EOF'
{deps, [{waybill_fixture_lib, "~> 1.2"}, {waybill_fixture_exact, "1.4.0"}]}.
EOF
t nuget app/WaybillFixtureApp.csproj <<'EOF'
<Project Sdk="Microsoft.NET.Sdk">
  <ItemGroup>
    <PackageReference Include="Waybill.Fixture.Range" Version="[1.0,2.0)" />
    <PackageReference Include="Waybill.Fixture.Float" Version="1.*" />
    <PackageReference Include="Waybill.Fixture.Exact" Version="1.4.0" />
  </ItemGroup>
</Project>
EOF
t cargo Cargo.toml <<'EOF'
[package]
name = "waybill-fixture-app"
version = "1.0.0"
edition = "2021"
[dependencies]
waybill-fixture-lib = "1.2"
waybill-fixture-other = ">=2.0, <3.0"
waybill-fixture-exact = "=1.4.0"
EOF
t npm package.json <<'EOF'
{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-lib":"^1.2.0","waybill-fixture-other":">=2.0.0 <3.0.0","waybill-fixture-x":"1.x","waybill-fixture-exact":"1.4.0"}}
EOF
t pip requirements.txt <<'EOF'
waybill-fixture-lib>=1.2,<2
waybill-fixture-compat~=1.2
waybill-fixture-exact==1.4.0
EOF
t maven pom.xml <<'EOF'
<project><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version>
<dependencies>
<dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-range</artifactId><version>[1.0,2.0)</version></dependency>
<dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-exact</artifactId><version>1.4.0</version></dependency>
</dependencies></project>
EOF
t gradle build.gradle <<'EOF'
plugins { id 'java' }
dependencies {
    implementation 'org.waybill.fixture:waybill-fixture-dyn:1.+'
    implementation 'org.waybill.fixture:waybill-fixture-range:[1.0,2.0)'
    implementation 'org.waybill.fixture:waybill-fixture-latest:latest.release'
    implementation 'org.waybill.fixture:waybill-fixture-exact:1.4.0'
}
EOF
t gradle-kts build.gradle.kts <<'EOF'
plugins { java }
dependencies {
    implementation("org.waybill.fixture:waybill-fixture-dyn:1.+")
    implementation("org.waybill.fixture:waybill-fixture-range:[1.0,2.0)")
    implementation("org.waybill.fixture:waybill-fixture-exact:1.4.0")
}
EOF
t sbt build.sbt <<'EOF'
name := "waybill-fixture-app"
libraryDependencies += "org.waybill.fixture" %% "waybill-fixture-range" % "[1.0,2.0)"
libraryDependencies += "org.waybill.fixture" %% "waybill-fixture-dyn" % "1.+"
libraryDependencies += "org.waybill.fixture" %% "waybill-fixture-exact" % "1.4.0"
EOF
t helm Chart.yaml <<'EOF'
apiVersion: v2
name: waybill-fixture-chart
version: 1.0.0
dependencies:
  - name: waybill-fixture-lib
    version: ^1.2.0
    repository: https://example.invalid/charts
  - name: waybill-fixture-exact
    version: 1.4.0
    repository: https://example.invalid/charts
EOF
t haskell waybill-fixture-app.cabal <<'EOF'
cabal-version: 2.4
name: waybill-fixture-app
version: 1.0.0
library
  build-depends: base, waybill-fixture-lib >=1.2 && <2, waybill-fixture-exact ==1.4.0
EOF
t conan-py conanfile.py <<'EOF'
from conan import ConanFile
class App(ConanFile):
    name = "waybill-fixture-app"
    version = "1.0.0"
    requires = ["waybill-fixture-a/1.0.0", "waybill-fixture-r/[>=1.0 <2]"]
EOF
t conan-txt conanfile.txt <<'EOF'
[requires]
waybill-fixture-a/1.0.0
waybill-fixture-range/[>=1.0 <2]
[test_requires]
waybill-fixture-t/2.0.0
EOF
for d in "$W"/t/*/; do
  n=$(basename "$d")
  HOME="$W/home" "$B" --offline sbom scan --path "$d" --no-deep-hash --include-declared-deps \
    --format cyclonedx-json --output "$W/o/$n.cdx.json" 2>"$W/o/$n.log" || { echo "$n: SCAN FAILED"; continue; }
  jq -r --arg n "$n" '
    def prop($k): [(.properties // [])[] | select(.name == $k) | .value][0];
    [.components[]? | .. | objects | select(has("purl"))]
    | .[] | .purl as $p
    | ($p | sub("^[^@]*@?"; "") | sub("[?#].*$"; "")) as $v
    | "\($n)\t\($p)\tversion=\(.version // "-")\tranges=\(prop("waybill:requirement-ranges") // "-")\tc151=\(prop("waybill:unresolved-reason") != null)\t\(if ($v | test("[\\^~<>=*\\[\\](),+ ]|%5E|%3C|%3E|%3D|%2A|%5B|%28|%2C|%20|latest|any|\\.x$")) then "RANGE-IN-VERSION" else "" end)"' "$W/o/$n.cdx.json"
done
