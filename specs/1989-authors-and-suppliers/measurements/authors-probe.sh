#!/usr/bin/env bash
# Authors, suppliers and creators: what waybill writes for a package's
# manifest authors, for the scanned project's own package, and for --creator.
#
#   bash authors-probe.sh <waybill binary> <out dir>
#
# Every tree is synthetic (waybill-fixture-*). Scans are --offline with an
# empty HOME. Prints one row per component: tree, purl, CycloneDX supplier,
# CycloneDX authors, SPDX 2.3 supplier, SPDX 2.3 originator, SPDX 3 supplier
# agent (type and name) and originator agents; then the --creator rows.
set -euo pipefail
WB=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
OUT=$2
rm -rf "${OUT:?}/trees" "${OUT:?}/docs"
mkdir -p "$OUT/trees" "$OUT/docs" "$OUT/home"
T=$OUT/trees

# 1. Installed packages whose metadata names authors.
mkdir -p "$T/gem/usr/lib/ruby/gems/3.3.0/specifications"
cat > "$T/gem/usr/lib/ruby/gems/3.3.0/specifications/waybill-fixture-gem-1.0.0.gemspec" <<'EOF'
Gem::Specification.new do |s|
  s.name = "waybill-fixture-gem"
  s.version = "1.0.0"
  s.authors = ["Waybill Fixture Author", "Second Author"]
  s.licenses = ["MIT"]
end
EOF

mkdir -p "$T/npm/node_modules/waybill-fixture-npm" "$T/npm/node_modules/@waybill-fixture/scoped"
cat > "$T/npm/package.json" <<'EOF'
{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-npm":"1.0.0","@waybill-fixture/scoped":"1.0.0"}}
EOF
cat > "$T/npm/package-lock.json" <<'EOF'
{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{
"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-npm":"1.0.0","@waybill-fixture/scoped":"1.0.0"}},
"node_modules/waybill-fixture-npm":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-npm/-/waybill-fixture-npm-1.0.0.tgz","integrity":"sha512-AAAA"},
"node_modules/@waybill-fixture/scoped":{"version":"1.0.0","resolved":"https://registry.npmjs.org/@waybill-fixture/scoped/-/scoped-1.0.0.tgz","integrity":"sha512-BBBB"}}}
EOF
cat > "$T/npm/node_modules/waybill-fixture-npm/package.json" <<'EOF'
{"name":"waybill-fixture-npm","version":"1.0.0","author":{"name":"Waybill Fixture Author","email":"author@example.invalid"},"license":"MIT"}
EOF
cat > "$T/npm/node_modules/@waybill-fixture/scoped/package.json" <<'EOF'
{"name":"@waybill-fixture/scoped","version":"1.0.0","author":"Scoped Author <scoped@example.invalid>","license":"MIT"}
EOF
# The same lock, no node_modules: the control.
mkdir -p "$T/npm-no-node-modules"
cp "$T/npm/package.json" "$T/npm/package-lock.json" "$T/npm-no-node-modules/"

D=$T/pip/venv/lib/python3.12/site-packages
mkdir -p "$D/waybill_fixture_pip-1.0.0.dist-info" "$D/waybill_fixture_pip2-1.0.0.dist-info"
printf 'Metadata-Version: 2.1\nName: waybill-fixture-pip\nVersion: 1.0.0\nAuthor: Waybill Fixture Author\nAuthor-email: author@example.invalid\nLicense: MIT\n' \
  > "$D/waybill_fixture_pip-1.0.0.dist-info/METADATA"
printf 'Metadata-Version: 2.3\nName: waybill-fixture-pip2\nVersion: 1.0.0\nAuthor-email: First Author <first@example.invalid>, Second Author <second@example.invalid>\nMaintainer-email: The Maintainer <maint@example.invalid>\nLicense-Expression: MIT\n' \
  > "$D/waybill_fixture_pip2-1.0.0.dist-info/METADATA"
touch "$D/waybill_fixture_pip-1.0.0.dist-info/RECORD" "$D/waybill_fixture_pip2-1.0.0.dist-info/RECORD"

# 2. The scanned project's own package, its manifest naming an author (#2065).
mkdir -p "$T/main-npm" "$T/main-pypi" "$T/main-gem" "$T/main-nuget" "$T/main-cargo"
cat > "$T/main-npm/package.json" <<'EOF'
{"name":"waybill-fixture-app","version":"1.2.0","author":"App Author <app@example.invalid>","dependencies":{}}
EOF
cat > "$T/main-npm/package-lock.json" <<'EOF'
{"name":"waybill-fixture-app","version":"1.2.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.2.0"}}}
EOF
cat > "$T/main-pypi/pyproject.toml" <<'EOF'
[project]
name = "waybill-fixture-app"
version = "1.2.0"
authors = [{name = "App Author", email = "app@example.invalid"}]
dependencies = []
EOF
cat > "$T/main-gem/waybill-fixture-app.gemspec" <<'EOF'
Gem::Specification.new do |s|
  s.name = "waybill-fixture-app"
  s.version = "1.2.0"
  s.authors = ["App Author"]
  s.email = ["app@example.invalid"]
end
EOF
cat > "$T/main-nuget/WaybillFixture.App.csproj" <<'EOF'
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net8.0</TargetFramework>
    <PackageId>WaybillFixture.App</PackageId>
    <Version>1.2.0</Version>
    <Authors>App Author</Authors>
    <Company>Waybill Fixture Co</Company>
  </PropertyGroup>
</Project>
EOF
cat > "$T/main-cargo/Cargo.toml" <<'EOF'
[package]
name = "waybill-fixture-app"
version = "1.2.0"
authors = ["App Author <app@example.invalid>"]
edition = "2021"
EOF
mkdir -p "$T/main-cargo/src" && echo 'fn main() {}' > "$T/main-cargo/src/main.rs"
printf 'version = 4\n\n[[package]]\nname = "waybill-fixture-app"\nversion = "1.2.0"\n' > "$T/main-cargo/Cargo.lock"

# 4. A control: a dist-info with no Author, and no own package. Its documents
# must not change.
mkdir -p "$T/control/venv/lib/python3.12/site-packages/waybill_fixture_plain-1.0.0.dist-info"
printf 'Metadata-Version: 2.1\nName: waybill-fixture-plain\nVersion: 1.0.0\nLicense: MIT\n' \
  > "$T/control/venv/lib/python3.12/site-packages/waybill_fixture_plain-1.0.0.dist-info/METADATA"
touch "$T/control/venv/lib/python3.12/site-packages/waybill_fixture_plain-1.0.0.dist-info/RECORD"

scan() { # tree, format, extra args...
  local t=$1 f=$2; shift 2
  HOME=$OUT/home "$WB" sbom scan --offline --path "$T/$t" --format "$f" --output "$OUT/docs/$t.$f.json" "$@" >/dev/null 2>&1
}

for t in gem npm npm-no-node-modules pip main-npm main-pypi main-gem main-nuget main-cargo control; do
  for f in cyclonedx-json spdx-2.3-json spdx-3-json; do scan "$t" "$f"; done
  python3 - "$OUT/docs" "$t" <<'PY'
import json, sys
d, t = sys.argv[1], sys.argv[2]
cdx = json.load(open(f"{d}/{t}.cyclonedx-json.json"))
s2 = json.load(open(f"{d}/{t}.spdx-2.3-json.json"))
s3 = json.load(open(f"{d}/{t}.spdx-3-json.json"))

def walk(c):
    for x in c:
        yield x
        yield from walk(x.get("components", []))
comps = list(walk(cdx.get("components", [])))
if cdx.get("metadata", {}).get("component"):
    comps.append(cdx["metadata"]["component"])
byid = {e.get("spdxId"): e for e in s3.get("@graph", [])}
def agent(iri):
    e = byid.get(iri)
    if not e:
        return "-"
    emails = [x["identifier"] for x in e.get("externalIdentifier", []) if x.get("externalIdentifierType") == "email"]
    return f'{e["type"]}:{e.get("name")}' + "".join(f" <{m}>" for m in emails)
seen = set()
for c in comps:
    p = c.get("purl", "")
    if "aybill" not in p or p in seen:
        continue
    seen.add(p)
    name = c["name"] if not c.get("group") else c["group"] + "/" + c["name"]
    pk2 = next((x for x in s2["packages"] if x["name"] == name and x.get("versionInfo") == c.get("version")), {})
    pk3 = next((x for x in s3["@graph"] if x.get("type") == "software_Package" and x.get("name") == name and x.get("software_packageVersion") == c.get("version")), {})
    print("\t".join([
        t, p,
        "cdx.supplier=" + (c.get("supplier") or {}).get("name", "-"),
        "cdx.authors=" + json.dumps(c.get("authors", "-")),
        "spdx2.supplier=" + pk2.get("supplier", "-"),
        "spdx2.originator=" + pk2.get("originator", "-"),
        "spdx3.suppliedBy=" + (agent(pk3["suppliedBy"]) if pk3.get("suppliedBy") else "-"),
        "spdx3.originatedBy=" + json.dumps([agent(i) for i in pk3.get("originatedBy", [])] or "-"),
    ]))
PY
done

# 3. The SBOM's creators (#1922).
for f in cyclonedx-json spdx-2.3-json spdx-3-json; do
  scan main-npm "$f" --creator "Person: Waybill Fixture Creator <creator@example.invalid>" \
    --creator "Organization: Waybill Fixture Org (https://example.invalid)"
  mv "$OUT/docs/main-npm.$f.json" "$OUT/docs/creator.$f.json"
done
python3 - "$OUT/docs" <<'PY'
import json, sys
d = sys.argv[1]
cdx = json.load(open(f"{d}/creator.cyclonedx-json.json"))
s2 = json.load(open(f"{d}/creator.spdx-2.3-json.json"))
s3 = json.load(open(f"{d}/creator.spdx-3-json.json"))
print("creator\tcdx.metadata.authors=" + json.dumps(cdx["metadata"].get("authors")))
print("creator\tcdx.metadata.manufacturer=" + json.dumps(cdx["metadata"].get("manufacturer")))
print("creator\tspdx2.creators=" + json.dumps(s2["creationInfo"]["creators"]))
for e in s3["@graph"]:
    if e.get("type") in ("Person", "Organization") and "Fixture" in e.get("name", ""):
        print("creator\tspdx3." + e["type"] + "=" + json.dumps({k: v for k, v in e.items() if k not in ("creationInfo", "spdxId")}))
PY
