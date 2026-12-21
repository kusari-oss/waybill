#!/usr/bin/env bash
# Spec 1986 (#2115): per ecosystem, a manifest-only tree with one exact
# dependency, and lockfile controls. Reports each component's tier, its
# out-edges, the compositions[] dependencies record it is in, and C104.
# usage: claims-probe.sh WAYBILL OUT_DIR
set -euo pipefail
BIN=$1; OUT=$2
rm -rf "${OUT:?}"; mkdir -p "$OUT/home"
T=$OUT/trees
mk() { mkdir -p "$T/$1/$(dirname "$2")"; printf '%s\n' "$3" > "$T/$1/$2"; }

mk maven pom.xml '<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-dep</artifactId><version>1.0.0</version></dependency></dependencies></project>'
mk pip-requirements requirements.txt 'waybill-fixture-dep==1.0.0'
mk pip-pyproject pyproject.toml '[project]
name = "waybill-fixture-app"
version = "1.0.0"
dependencies = ["waybill-fixture-dep==1.0.0"]'
mk gradle settings.gradle "rootProject.name = 'waybill-fixture-app'"
mk gradle build.gradle "plugins { id 'java' }
dependencies { implementation 'org.waybill.fixture.ext:waybill-fixture-dep:1.0.0' }"
mk cargo Cargo.toml '[package]
name = "waybill-fixture-app"
version = "1.0.0"
edition = "2021"
[dependencies]
waybill-fixture-dep = "=1.0.0"'
mk npm package.json '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.0.0"}}'
mk gem Gemfile "source 'https://rubygems.org'
gem 'waybill-fixture-dep', '1.0.0'"
mk composer composer.json '{"name":"waybill-fixture/app","require":{"waybill-fixture/dep":"1.0.0"}}'
mk nuget App.csproj '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup><ItemGroup><PackageReference Include="WaybillFixture.Dep" Version="1.0.0" /></ItemGroup></Project>'
mk conan conanfile.txt '[requires]
waybill-fixture-dep/1.0.0'
mk cocoapods Podfile "target 'App' do
  pod 'WaybillFixtureDep', '1.0.0'
end"
mk pub pubspec.yaml 'name: waybill_fixture_app
dependencies:
  waybill_fixture_dep: 1.0.0'
mk rebar rebar.config '{deps, [{waybill_fixture_dep, "1.0.0"}]}.'
mk sbt build.sbt 'libraryDependencies += "org.waybill.fixture.ext" % "waybill-fixture-dep" % "1.0.0"'
mk swift Package.swift '// swift-tools-version:5.9
import PackageDescription
let package = Package(name: "App", dependencies: [.package(url: "https://github.com/waybill-fixture/waybill-fixture-dep.git", exact: "1.0.0")])'
mk helm Chart.yaml 'apiVersion: v2
name: waybill-fixture-app
version: 1.0.0
dependencies:
  - name: waybill-fixture-dep
    version: 1.0.0
    repository: https://example.invalid/charts'
mk go go.mod 'module example.invalid/waybill-fixture-app

go 1.22

require example.invalid/waybill-fixture-dep v1.0.0'
mk cabal waybill-fixture-app.cabal 'cabal-version: 2.4
name: waybill-fixture-app
version: 1.0.0
library
  build-depends: waybill-fixture-dep ==1.0.0'
mk bazel MODULE.bazel 'module(name = "waybill_fixture_app", version = "1.0.0")
bazel_dep(name = "waybill_fixture_dep", version = "1.0.0")'
# Controls: the dependency's own (empty) dependency list is in a lockfile.
mk ctl-npm-lock package.json '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.0.0"}}'
mk ctl-npm-lock package-lock.json '{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.0.0"}},"node_modules/waybill-fixture-dep":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-dep/-/waybill-fixture-dep-1.0.0.tgz","integrity":"sha512-AAAA"}}}'
mk ctl-cargo-lock Cargo.toml '[package]
name = "waybill-fixture-app"
version = "1.0.0"
edition = "2021"
[dependencies]
waybill-fixture-dep = "=1.0.0"'
mk ctl-cargo-lock Cargo.lock 'version = 3

[[package]]
name = "waybill-fixture-app"
version = "1.0.0"
dependencies = ["waybill-fixture-dep"]

[[package]]
name = "waybill-fixture-dep"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000000"'
mk ctl-gem-lock Gemfile "source 'https://rubygems.org'
gem 'waybill-fixture-dep', '1.0.0'"
mk ctl-gem-lock Gemfile.lock 'GEM
  remote: https://rubygems.org/
  specs:
    waybill-fixture-dep (1.0.0)

PLATFORMS
  ruby

DEPENDENCIES
  waybill-fixture-dep (= 1.0.0)'

for d in "$T"/*/; do
  name=$(basename "$d")
  HOME="$OUT/home" "$BIN" --offline sbom scan --path "$d" --no-deep-hash --format cyclonedx-json --output "$OUT/$name.cdx.json" >/dev/null 2>"$OUT/$name.err" || { echo "$name: scan failed ($?)"; continue; }
  jq -r --arg n "$name" '
    def comps: [.components[]? | recurse(.components[]?)];
    . as $d
    | ([.compositions[]? | select(.dependencies) | {agg: .aggregate, refs: .dependencies}]) as $recs
    | ([.dependencies[]? | {key: .ref, value: ((.dependsOn // []) | length)}] | from_entries) as $out
    | (.metadata.properties // [] | map(select(.name == "waybill:graph-completeness" or .name == "waybill:graph-completeness-reason")) | map(.value) | join(" | ")) as $c104
    | comps[] | select(.purl? and (.purl | test("waybill-fixture-dep|waybill_fixture_dep|WaybillFixture|waybill-fixture/dep")))
    | .["bom-ref"] as $r
    | "\($n)\t\(.purl)\ttier=\([.properties[]? | select(.name=="waybill:sbom-tier") | .value][0] // "-")\tout=\($out[$r] // "none")\tdeps-record=\([$recs[] | select(.refs | index($r)) | .agg] | join(",") | if . == "" then "-" else . end)\tC104=\($c104)"' "$OUT/$name.cdx.json"
done
