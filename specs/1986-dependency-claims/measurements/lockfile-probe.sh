#!/usr/bin/env bash
# Spec 1986 (#2115), clarify: lockfiles that list packages without each
# package's own dependencies, against lockfiles that record them. One exact
# dependency per tree. Same report as claims-probe.sh; a tree with no
# matching component prints "no component".
# usage: lockfile-probe.sh WAYBILL OUT_DIR
set -euo pipefail
BIN=$1; OUT=$2
rm -rf "${OUT:?}"; mkdir -p "$OUT/home"
T=$OUT/trees
mk() { mkdir -p "$T/$1/$(dirname "$2")"; printf '%s\n' "$3" > "$T/$1/$2"; }

# --- flat: the format has no per-package dependency list ---
mk flat-pipfile-lock Pipfile '[packages]
waybill-fixture-dep = "==1.0.0"'
mk flat-pipfile-lock Pipfile.lock '{"_meta":{"hash":{"sha256":"0000000000000000000000000000000000000000000000000000000000000000"},"pipfile-spec":6,"requires":{"python_version":"3.11"},"sources":[{"name":"pypi","url":"https://pypi.org/simple","verify_ssl":true}]},"default":{"waybill-fixture-dep":{"hashes":["sha256:0000000000000000000000000000000000000000000000000000000000000000"],"version":"==1.0.0"}},"develop":{}}'
mk flat-pubspec-lock pubspec.yaml 'name: waybill_fixture_app
dependencies:
  waybill_fixture_dep: 1.0.0'
mk flat-pubspec-lock pubspec.lock 'packages:
  waybill_fixture_dep:
    dependency: "direct main"
    description:
      name: waybill_fixture_dep
      sha256: "0000000000000000000000000000000000000000000000000000000000000000"
      url: "https://pub.dev"
    source: hosted
    version: "1.0.0"
sdks:
  dart: ">=3.0.0 <4.0.0"'
mk flat-package-resolved Package.swift '// swift-tools-version:5.9
import PackageDescription
let package = Package(name: "App", dependencies: [.package(url: "https://github.com/waybill-fixture/waybill-fixture-dep.git", exact: "1.0.0")])'
mk flat-package-resolved Package.resolved '{"pins":[{"identity":"waybill-fixture-dep","kind":"remoteSourceControl","location":"https://github.com/waybill-fixture/waybill-fixture-dep.git","state":{"revision":"0000000000000000000000000000000000000000","version":"1.0.0"}}],"version":2}'
mk flat-go-sum go.mod 'module example.invalid/waybill-fixture-app

go 1.22

require example.invalid/waybill-fixture-dep v1.0.0'
mk flat-go-sum go.sum 'example.invalid/waybill-fixture-dep v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
example.invalid/waybill-fixture-dep v1.0.0/go.mod h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='
mk flat-gradle-lockfile settings.gradle "rootProject.name = 'waybill-fixture-app'"
mk flat-gradle-lockfile build.gradle "plugins { id 'java' }
dependencies { implementation 'org.waybill.fixture.ext:waybill-fixture-dep:1.0.0' }"
mk flat-gradle-lockfile gradle.lockfile '# This is a Gradle generated file for dependency locking.
org.waybill.fixture.ext:waybill-fixture-dep:1.0.0=compileClasspath,runtimeClasspath
empty='
mk flat-conan-lock conanfile.txt '[requires]
waybill-fixture-dep/1.0.0'
mk flat-conan-lock conan.lock '{"version":"0.5","requires":["waybill-fixture-dep/1.0.0#00000000000000000000000000000000%1700000000.0"],"build_requires":[],"python_requires":[],"config_requires":[]}'
mk flat-cabal-freeze waybill-fixture-app.cabal 'cabal-version: 2.4
name: waybill-fixture-app
version: 1.0.0
library
  build-depends: waybill-fixture-dep ==1.0.0'
mk flat-cabal-freeze cabal.project.freeze 'active-repositories: hackage.haskell.org:merge
constraints: any.waybill-fixture-dep ==1.0.0
index-state: hackage.haskell.org 2024-01-01T00:00:00Z'
mk flat-chart-lock Chart.yaml 'apiVersion: v2
name: waybill-fixture-app
version: 1.0.0
dependencies:
  - name: waybill-fixture-dep
    version: 1.0.0
    repository: https://example.invalid/charts'
mk flat-chart-lock Chart.lock 'dependencies:
- name: waybill-fixture-dep
  repository: https://example.invalid/charts
  version: 1.0.0
digest: sha256:0000000000000000000000000000000000000000000000000000000000000000
generated: "2024-01-01T00:00:00Z"'

# --- graph: the format records each package's dependencies (controls) ---
mk graph-poetry-lock pyproject.toml '[tool.poetry]
name = "waybill-fixture-app"
version = "1.0.0"
[tool.poetry.dependencies]
waybill-fixture-dep = "1.0.0"'
mk graph-poetry-lock poetry.lock '[[package]]
name = "waybill-fixture-dep"
version = "1.0.0"
description = ""
optional = false
python-versions = "*"
files = []

[metadata]
lock-version = "2.0"
python-versions = "^3.11"
content-hash = "0000"'
mk graph-uv-lock pyproject.toml '[project]
name = "waybill-fixture-app"
version = "1.0.0"
dependencies = ["waybill-fixture-dep==1.0.0"]'
mk graph-uv-lock uv.lock 'version = 1
requires-python = ">=3.11"

[[package]]
name = "waybill-fixture-app"
version = "1.0.0"
source = { virtual = "." }
dependencies = [{ name = "waybill-fixture-dep" }]

[[package]]
name = "waybill-fixture-dep"
version = "1.0.0"
source = { registry = "https://pypi.org/simple" }'
mk graph-nuget-lock App.csproj '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup><ItemGroup><PackageReference Include="WaybillFixture.Dep" Version="1.0.0" /></ItemGroup></Project>'
mk graph-nuget-lock packages.lock.json '{"version":1,"dependencies":{"net8.0":{"WaybillFixture.Dep":{"type":"Direct","requested":"[1.0.0, )","resolved":"1.0.0","contentHash":"AAAA"}}}}'
mk graph-composer-lock composer.json '{"name":"waybill-fixture/app","require":{"waybill-fixture/dep":"1.0.0"}}'
mk graph-composer-lock composer.lock '{"packages":[{"name":"waybill-fixture/dep","version":"1.0.0","source":{"type":"git","url":"https://example.invalid/dep.git","reference":"0000000000000000000000000000000000000000"},"type":"library"}],"packages-dev":[],"content-hash":"0"}'
mk graph-podfile-lock Podfile "target 'App' do
  pod 'WaybillFixtureDep', '1.0.0'
end"
mk graph-podfile-lock Podfile.lock 'PODS:
  - WaybillFixtureDep (1.0.0)

DEPENDENCIES:
  - WaybillFixtureDep (= 1.0.0)

SPEC REPOS:
  trunk:
    - WaybillFixtureDep

SPEC CHECKSUMS:
  WaybillFixtureDep: 0000000000000000000000000000000000000000

PODFILE CHECKSUM: 0000000000000000000000000000000000000000

COCOAPODS: 1.15.2'
mk graph-yarn-lock package.json '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.0.0"}}'
mk graph-yarn-lock yarn.lock '# yarn lockfile v1


waybill-fixture-dep@1.0.0:
  version "1.0.0"
  resolved "https://registry.yarnpkg.com/waybill-fixture-dep/-/waybill-fixture-dep-1.0.0.tgz#0000000000000000000000000000000000000000"
  integrity sha512-AAAA'
mk graph-mix-lock mix.exs 'defmodule App.MixProject do
  use Mix.Project
  def project, do: [app: :waybill_fixture_app, version: "1.0.0", deps: [{:waybill_fixture_dep, "1.0.0"}]]
end'
mk graph-mix-lock mix.lock '%{
  "waybill_fixture_dep": {:hex, :waybill_fixture_dep, "1.0.0", "0000000000000000000000000000000000000000000000000000000000000000", [:mix], [], "hexpm", "0000000000000000000000000000000000000000000000000000000000000000"},
}'

for d in "$T"/*/; do
  name=$(basename "$d")
  HOME="$OUT/home" "$BIN" --offline sbom scan --path "$d" --no-deep-hash --format cyclonedx-json --output "$OUT/$name.cdx.json" >/dev/null 2>"$OUT/$name.err" || { echo "$name: scan failed ($?)"; continue; }
  line=$(jq -r --arg n "$name" '
    def comps: [.components[]? | recurse(.components[]?)];
    . as $d
    | ([.compositions[]? | select(.dependencies) | {agg: .aggregate, refs: .dependencies}]) as $recs
    | ([.dependencies[]? | {key: .ref, value: ((.dependsOn // []) | length)}] | from_entries) as $out
    | (.metadata.properties // [] | map(select(.name == "waybill:graph-completeness" or .name == "waybill:graph-completeness-reason")) | map(.value) | join(" | ")) as $c104
    | comps[] | select(.purl? and (.purl | test("waybill-fixture-dep|waybill_fixture_dep|WaybillFixture|waybill-fixture/dep")))
    | .["bom-ref"] as $r
    | "\($n)\t\(.purl)\ttier=\([.properties[]? | select(.name=="waybill:sbom-tier") | .value][0] // "-")\tsource=\([.properties[]? | select(.name=="waybill:source-files") | .value][0] // "-")\tout=\($out[$r] // "none")\tdeps-record=\([$recs[] | select(.refs | index($r)) | .agg] | join(",") | if . == "" then "-" else . end)\tC104=\($c104)"' "$OUT/$name.cdx.json")
  if [ -n "$line" ]; then printf '%s\n' "$line"; else
    c104=$(jq -r '[.metadata.properties[]? | select(.name == "waybill:graph-completeness" or .name == "waybill:graph-completeness-reason") | .value] | join(" | ")' "$OUT/$name.cdx.json")
    printf '%s\tno component\tC104=%s\n' "$name" "$c104"
  fi
done
