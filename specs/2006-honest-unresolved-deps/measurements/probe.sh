#!/usr/bin/env bash
# Spec 2006 probe (#2157): C115 for marker-excluded pypi dependencies and
# virtual or alternative deb/opkg dependencies. Usage: probe.sh <waybill> <work dir>
set -u
W=${1:?binary}; D=${2:?workdir}
rm -rf "$D"; mkdir -p "$D"
f() { mkdir -p "$(dirname "$D/$1")"; printf '%s' "$2" > "$D/$1"; }
art() { printf '"artifacts":[{"algorithm":"sha256","hash":"%064d","url":"https://files.pythonhosted.org/packages/xx/%s-1.0.0-py3-none-any.whl"}]' 0 "$1"; }
req() { printf '{"project_name":"%s","version":"1.0.0","requires_dists":%s,%s}' "$1" "$2" "$(art "$1")"; }
lock() { printf '{"pex_version":"2.10.0","requirements":["waybill-fixture-app==1.0.0"],"locked_resolves":[{"locked_requirements":[%s]}]}' "$1"; }
PANTS='[python]
interpreter_constraints = [">=3.11"]

[python.resolves]
app = "3rdparty/python/app.lock"
'
DEB='ID=debian
VERSION_ID="12"
NAME="Debian GNU/Linux"
'
POKY='ID=poky
VERSION_ID=5.0
NAME="Poky (Yocto Project Reference Distro)"
'
# One status stanza, appended to $D/<file>, ending in a blank line.
st() { mkdir -p "$(dirname "$D/$1")"; printf 'Package: %s\nStatus: install ok installed\nVersion: 1.0-1\nArchitecture: %s\n' "$2" "$3" >> "$D/$1"; [ -n "$4" ] && printf '%s\n' "$4" >> "$D/$1"; printf '\n' >> "$D/$1"; }
mk() { case $1 in
  pypi-lock-marker-absent) f "$1/pants.toml" "$PANTS"; f "$1/3rdparty/python/app.lock" "$(lock "$(req waybill-fixture-app '["waybill-fixture-leaf","waybill-fixture-win; platform_system == \"Windows\"","waybill-fixture-old; python_version < \"3.11\""]'),$(req waybill-fixture-leaf '[]')")" ;;
  pypi-lock-missing) f "$1/pants.toml" "$PANTS"; f "$1/3rdparty/python/app.lock" "$(lock "$(req waybill-fixture-app '["waybill-fixture-leaf","waybill-fixture-gone"]'),$(req waybill-fixture-leaf '[]')")" ;;
  pypi-lock-marker-present) f "$1/pants.toml" "$PANTS"; f "$1/3rdparty/python/app.lock" "$(lock "$(req waybill-fixture-app '["waybill-fixture-leaf; python_version >= \"3.8\""]'),$(req waybill-fixture-leaf '[]')")" ;;
  pypi-distinfo-marker-absent) S=usr/local/lib/python3.12/site-packages
    f "$1/$S/waybill_fixture_app-1.0.0.dist-info/METADATA" 'Metadata-Version: 2.1
Name: waybill-fixture-app
Version: 1.0.0
Requires-Dist: waybill-fixture-leaf
Requires-Dist: waybill-fixture-win; platform_system == "Windows"
Requires-Dist: waybill-fixture-dev; extra == "dev"
'
    f "$1/$S/waybill_fixture_leaf-1.0.0.dist-info/METADATA" 'Metadata-Version: 2.1
Name: waybill-fixture-leaf
Version: 1.0.0
' ;;
  pypi-distinfo-missing) S=usr/local/lib/python3.12/site-packages
    f "$1/$S/waybill_fixture_app-1.0.0.dist-info/METADATA" 'Metadata-Version: 2.1
Name: waybill-fixture-app
Version: 1.0.0
Requires-Dist: waybill-fixture-gone
' ;;
  deb-provides) f "$1/etc/os-release" "$DEB"; st "$1/var/lib/dpkg/status" waybill-fixture-app amd64 'Depends: waybill-fixture-virtual'; st "$1/var/lib/dpkg/status" waybill-fixture-provider amd64 'Provides: waybill-fixture-virtual'; st "$1/var/lib/dpkg/status" waybill-fixture-vprov amd64 'Provides: waybill-fixture-versioned (= 2.0)'; st "$1/var/lib/dpkg/status" waybill-fixture-app2 amd64 'Depends: waybill-fixture-versioned (>= 1.0)' ;;
  deb-alternative) f "$1/etc/os-release" "$DEB"; st "$1/var/lib/dpkg/status" waybill-fixture-app amd64 'Depends: waybill-fixture-cur | waybill-fixture-alt'; st "$1/var/lib/dpkg/status" waybill-fixture-cur amd64 '' ;;
  deb-missing) f "$1/etc/os-release" "$DEB"; st "$1/var/lib/dpkg/status" waybill-fixture-app amd64 'Depends: waybill-fixture-gone, waybill-fixture-gone2 | waybill-fixture-gone3' ;;
  opkg-provides) f "$1/etc/os-release" "$POKY"; st "$1/var/lib/opkg/status" waybill-fixture-app x86_64 'Depends: waybill-fixture-virtual'; st "$1/var/lib/opkg/status" waybill-fixture-provider x86_64 'Provides: waybill-fixture-virtual' ;;
  opkg-alternative) f "$1/etc/os-release" "$POKY"; st "$1/var/lib/opkg/status" waybill-fixture-app x86_64 'Depends: waybill-fixture-alt | waybill-fixture-cur'; st "$1/var/lib/opkg/status" waybill-fixture-cur x86_64 '' ;;
  opkg-missing) f "$1/etc/os-release" "$POKY"; st "$1/var/lib/opkg/status" waybill-fixture-app x86_64 'Depends: waybill-fixture-gone' ;;
  control-deb) f "$1/etc/os-release" "$DEB"; st "$1/var/lib/dpkg/status" waybill-fixture-app amd64 'Depends: waybill-fixture-leaf (>= 1.0)'; st "$1/var/lib/dpkg/status" waybill-fixture-leaf amd64 '' ;;
  deb-two-providers) f "$1/etc/os-release" "$DEB"; st "$1/var/lib/dpkg/status" waybill-fixture-app amd64 'Depends: waybill-fixture-virtual'; st "$1/var/lib/dpkg/status" waybill-fixture-p1 amd64 'Provides: waybill-fixture-virtual'; st "$1/var/lib/dpkg/status" waybill-fixture-p2 amd64 'Provides: waybill-fixture-virtual' ;;
  deb-alt-provided) f "$1/etc/os-release" "$DEB"; st "$1/var/lib/dpkg/status" waybill-fixture-app amd64 'Depends: waybill-fixture-cur | waybill-fixture-virtual'; st "$1/var/lib/dpkg/status" waybill-fixture-cur amd64 'Provides: waybill-fixture-virtual' ;;
  opkg-alt-provided) f "$1/etc/os-release" "$POKY"; st "$1/var/lib/opkg/status" waybill-fixture-app x86_64 'Depends: waybill-fixture-virtual | waybill-fixture-other'; st "$1/var/lib/opkg/status" waybill-fixture-provider x86_64 'Provides: waybill-fixture-virtual' ;;
  pypi-lock-extra-and-env) f "$1/pants.toml" "$PANTS"; f "$1/3rdparty/python/app.lock" "$(lock "$(req waybill-fixture-app '["waybill-fixture-leaf","waybill-fixture-dev; extra == \"dev\"","waybill-fixture-both; extra == \"dev\" and python_version < \"3.11\""]'),$(req waybill-fixture-leaf '[]')")" ;;
esac; }
CASES="pypi-lock-marker-absent pypi-lock-missing pypi-lock-marker-present pypi-distinfo-marker-absent pypi-distinfo-missing deb-provides deb-alternative deb-missing opkg-provides opkg-alternative opkg-missing deb-two-providers deb-alt-provided opkg-alt-provided pypi-lock-extra-and-env control-deb"
H="$D/.home"; mkdir -p "$H"
for c in $CASES; do
  mk "$c"
  o="$D/$c.cdx.json"
  HOME="$H" WAYBILL_DEPS_DEV_CACHE_DIR="$H/none" "$W" --offline sbom scan --path "$D/$c" --no-deep-hash --format cyclonedx-json --output "cyclonedx-json=$o" >/dev/null 2>"$D/$c.err" || { echo "== $c: SCAN FAILED"; cat "$D/$c.err"; continue; }
  echo "== $c"
  jq -r '"  C104 " + ((.metadata.properties//[])[]|select(.name=="waybill:graph-completeness")|.value) ,
         ((.metadata.properties//[])[]|select(.name=="waybill:graph-completeness-reason")|"  reason " + .value),
         ([.. | objects | select(has("purl") and has("properties"))] | .[] | select(any(.properties[]; .name=="waybill:unresolved-declared-dep")) | "  C115 " + .name + ": " + (.properties[]|select(.name=="waybill:unresolved-declared-dep")|.value)),
         ([.. | objects | select(has("purl") and has("properties"))] | .[] | select(any(.properties[]; .name=="waybill:marker-excluded-deps")) | "  C349 " + .name + ": " + (.properties[]|select(.name=="waybill:marker-excluded-deps")|.value)),
         (.dependencies//[] | .[] | select((.dependsOn//[])|length>0) | "  edge " + (.ref|sub("\\?.*";"")) + " -> " + ([.dependsOn[]|sub("\\?.*";"")]|join(", ")))' "$o"
  jq -r '[.. | objects | select(has("purl"))|.name]|unique|"  components " + join(" ")' "$o"
done
