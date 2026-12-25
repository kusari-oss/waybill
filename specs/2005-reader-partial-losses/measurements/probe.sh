#!/usr/bin/env bash
# Spec 2005 probe: a reader that skips part of an input (#2156), for the
# most-used readers. Usage: probe.sh <waybill binary> <work dir>
set -u
W=${1:?binary}; D=${2:?workdir}
rm -rf "$D"; mkdir -p "$D"
f() { mkdir -p "$(dirname "$D/$1")"; printf '%s' "$2" > "$D/$1"; }
PKG='{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}}'
mk() { case $1 in
  npm-bun-broken) f "$1/package.json" "$PKG"; f "$1/bun.lock" '{ "lockfileVersion": 1, "packages": { ' ;;
  npm-pnpm-broken) f "$1/package.json" "$PKG"; f "$1/pnpm-lock.yaml" "lockfileVersion: '9.0'
packages: [ : :" ;;
  npm-yarn-berry-broken) f "$1/package.json" "$PKG"; f "$1/yarn.lock" '__metadata:
  version: 8
"is-number@npm:7.0.0": [ :' ;;
  npm-alias-broken) f "$1/package.json" '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-x":"npm:"}}' ;;
  pip-uvlock-broken) f "$1/pyproject.toml" '[project]
name = "waybill-fixture-app"
version = "0.1.0"
dependencies = ["requests==2.32.3"]
'; f "$1/uv.lock" 'version = 1
[[package]
name = ' ;;
  pip-uvlock-entry-noname) f "$1/pyproject.toml" '[project]
name = "waybill-fixture-app"
version = "0.1.0"
dependencies = ["requests==2.32.3"]
'; f "$1/uv.lock" 'version = 1
requires-python = ">=3.9"

[[package]]
name = "waybill-fixture-app"
version = "0.1.0"
source = { virtual = "." }
dependencies = [{ name = "requests" }]

[[package]]
name = "requests"
version = "2.32.3"
source = { registry = "https://pypi.org/simple" }

[[package]]
version = "1.0.0"
source = { registry = "https://pypi.org/simple" }
' ;;
  pip-dynamic-missing) f "$1/pyproject.toml" '[project]
name = "waybill-fixture-app"
version = "0.1.0"
dynamic = ["dependencies"]
[tool.setuptools.dynamic]
dependencies = { file = ["missing-requirements.txt"] }
' ;;
  gradle-lock-badlines) f "$1/build.gradle" 'plugins { id "java" }
'; f "$1/gradle.lockfile" 'com.example:waybill-fixture-a:1.0=runtimeClasspath
not-a-coordinate
com.example:waybill-fixture-b=runtimeClasspath
empty=
' ;;
  nuget-csproj-broken) f "$1/app.csproj" '<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Newtonsoft.Json" Version="13.0.3" />' ;;
  nuget-pkglock-broken) f "$1/app.csproj" '<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Newtonsoft.Json" Version="13.0.3" /></ItemGroup></Project>'; f "$1/packages.lock.json" '{ "version": 1, "dependencies": { ' ;;
  nuget-noinclude) f "$1/app.csproj" '<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Version="1.0.0" /><PackageReference Include="Newtonsoft.Json" Version="13.0.3" /></ItemGroup></Project>' ;;
  nuget-depsjson-broken) f "$1/app.deps.json" '{ "targets": { ' ;;
  composer-json-broken) f "$1/composer.json" '{ "name": "waybill-fixture/app", "require": { ' ;;
  composer-lock-broken) f "$1/composer.json" '{"name":"waybill-fixture/app","require":{"psr/log":"^3.0"}}'; f "$1/composer.lock" '{"packages":[{"name":"psr/log","version":"3.0.0"},{"version":"1.0.0"}],"packages-dev":[]}' ;;
  composer-installed-broken) f "$1/composer.json" '{"name":"waybill-fixture/app","require":{"psr/log":"^3.0"}}'; f "$1/vendor/composer/installed.json" '{ "packages": [ ' ;;
  cocoapods-lock-broken) f "$1/Podfile" "platform :ios, '15.0'
target 'App' do
  pod 'Alamofire', '5.8.0'
end
"; f "$1/Podfile.lock" 'PODS:
  - Alamofire (5.8.0
  : [' ;;
  cocoapods-lock-badentry) f "$1/Podfile" "pod 'Alamofire', '5.8.0'
"; f "$1/Podfile.lock" 'PODS:
  - Alamofire (5.8.0)
  - 42

DEPENDENCIES:
  - Alamofire (= 5.8.0)

COCOAPODS: 1.15.2
' ;;
  dart-pubspec-broken) f "$1/pubspec.yaml" 'name: waybill_fixture_app
dependencies: [ : :' ;;
  dart-lock-broken) f "$1/pubspec.yaml" 'name: waybill_fixture_app
version: 1.0.0
dependencies:
  path: ^1.9.0
'; f "$1/pubspec.lock" 'packages:
  path:
    dependency: "direct main"
    description:
      name: path
      url: "https://pub.dev"
    source: hosted
    version: "1.9.0"
  broken: 7
sdks:
  dart: ">=3.0.0 <4.0.0"
' ;;
  ctl-npm-ok) f "$1/package.json" "$PKG"; f "$1/package-lock.json" '{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}},"node_modules/is-number":{"version":"7.0.0","resolved":"https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz"}}}' ;;
esac; }
for t in npm-bun-broken npm-pnpm-broken npm-yarn-berry-broken npm-alias-broken pip-uvlock-broken pip-uvlock-entry-noname pip-dynamic-missing gradle-lock-badlines nuget-csproj-broken nuget-pkglock-broken nuget-noinclude nuget-depsjson-broken composer-json-broken composer-lock-broken composer-installed-broken cocoapods-lock-broken cocoapods-lock-badentry dart-pubspec-broken dart-lock-broken ctl-npm-ok; do
  mk $t
  out="$D/$t.cdx.json"
  HOME="$D/home" "$W" sbom scan --offline --path "$D/$t" --format cyclonedx-json --output "cyclonedx-json=$out" >"$D/$t.log" 2>&1
  echo "== $t (exit $?)"
  python3 -I - "$out" <<'PY'
import json,sys
try: d=json.load(open(sys.argv[1]))
except Exception as e: print("  no document:",e); sys.exit()
def walk(cs):
    for c in cs or []:
        yield c; yield from walk(c.get('components'))
print("  subject:", (d.get("metadata",{}).get("component") or {}).get("purl"))
print("  components:", sorted(c.get('purl') or c.get('name') for c in walk(d.get('components'))))
P={p['name']:p['value'] for p in d.get('metadata',{}).get('properties',[])}
for k in ["waybill:graph-completeness","waybill:graph-completeness-reason","waybill:cataloger-failures","waybill:unnamed-declarations"]:
    if k in P: print(f"  {k.split(':')[1]}={P[k][:260]}")
PY
  sed 's/\x1b\[[0-9;]*m//g' "$D/$t.log" | grep -E ' WARN ' | sed -E 's/^.*WARN //' | cut -c1-150 | sed 's/^/  WARN /'
done
