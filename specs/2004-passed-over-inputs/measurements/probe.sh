#!/usr/bin/env bash
# Spec 2004 probe: what a scan passes over (#2040, #2077, #2164, #2156 Helm template).
# Usage: probe.sh <waybill binary> <work dir>
set -u
W=${1:?binary}; D=${2:?workdir}
rm -rf "$D"; mkdir -p "$D"
npmlock() { mkdir -p "$1"; cat > "$1/package.json" <<'E'
{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}}
E
cat > "$1/package-lock.json" <<'E'
{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}},"node_modules/is-number":{"version":"7.0.0","resolved":"https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz","integrity":"sha512-41Cifkg6e8TylSpdtTpeLVMqvSBEVzTttHvERD741+pnZ8ANv0004MRL43QKPDlK9cGvNp6NZWZUBlbGXYxxng=="}}}
E
}
mk() { case $1 in
  skip-build-npm) npmlock "$D/$1/build/app" ;;
  skip-dist-pip) mkdir -p "$D/$1/dist/app"; echo 'requests==2.32.3' > "$D/$1/dist/app/requirements.txt" ;;
  skip-target-pip) mkdir -p "$D/$1/target/app"; echo 'requests==2.32.3' > "$D/$1/target/app/requirements.txt" ;;
  ctl-tools-npm) npmlock "$D/$1/tools/app" ;;
  ctl-build-cargo) mkdir -p "$D/$1/build/x/src"; printf '[package]\nname = "waybill-fixture-x"\nversion = "0.1.0"\nedition = "2021"\n' > "$D/$1/build/x/Cargo.toml"; echo 'fn main(){}' > "$D/$1/build/x/src/main.rs" ;;
  nr-deno) mkdir -p "$D/$1"; echo '{"imports":{"std/":"jsr:@std/path@1.0.8"}}' > "$D/$1/deno.json"; echo '{"version":"4","specifiers":{"jsr:@std/path@1.0.8":"1.0.8"}}' > "$D/$1/deno.lock" ;;
  nr-conda) mkdir -p "$D/$1"; printf 'name: waybill-fixture-env\ndependencies:\n  - numpy=1.26.4\n  - pip:\n    - requests==2.32.3\n' > "$D/$1/environment.yml"; echo 'requests==2.32.3' > "$D/$1/requirements.txt" ;;
  nr-setuppy) mkdir -p "$D/$1"; printf 'from setuptools import setup\nsetup(name="waybill-fixture-sp", version="1.0", install_requires=["requests==2.32.3"])\n' > "$D/$1/setup.py" ;;
  nr-pipfile) mkdir -p "$D/$1"; printf '[packages]\nrequests = "==2.32.3"\n' > "$D/$1/Pipfile" ;;
  nr-autotools) mkdir -p "$D/$1"; printf 'AC_INIT([waybill-fixture-c],[1.0])\nPKG_CHECK_MODULES([ZLIB],[zlib])\nAC_OUTPUT\n' > "$D/$1/configure.ac"; echo 'bin_PROGRAMS = app' > "$D/$1/Makefile.am"; echo 'int main(void){return 0;}' > "$D/$1/main.c" ;;
  nr-compose) mkdir -p "$D/$1"; printf 'services:\n  db:\n    image: postgres:16\n' > "$D/$1/docker-compose.yml" ;;
  pip-e-vcs) mkdir -p "$D/$1"; printf -- '-e git+https://github.com/example/waybill-fixture-vcs.git#egg=waybill-fixture-vcs\nrequests==2.32.3\n' > "$D/$1/requirements.txt" ;;
  pip-plain-vcs) mkdir -p "$D/$1"; printf 'git+https://github.com/example/waybill-fixture-vcs.git#egg=waybill-fixture-vcs\nrequests==2.32.3\n' > "$D/$1/requirements.txt" ;;
  helm-unreadable) mkdir -p "$D/$1/templates"; printf 'apiVersion: v2\nname: waybill-fixture-chart\nversion: 0.1.0\n' > "$D/$1/Chart.yaml"; printf 'apiVersion: v1\nkind: Pod\nspec:\n  containers:\n    - image: docker.io/library/busybox:1.36\n' > "$D/$1/templates/pod.yaml"; chmod 000 "$D/$1/templates/pod.yaml" ;;
  helm-readable) mkdir -p "$D/$1/templates"; printf 'apiVersion: v2\nname: waybill-fixture-chart\nversion: 0.1.0\n' > "$D/$1/Chart.yaml"; printf 'apiVersion: v1\nkind: Pod\nspec:\n  containers:\n    - image: docker.io/library/busybox:1.36\n' > "$D/$1/templates/pod.yaml" ;;
esac; }
for t in skip-build-npm skip-dist-pip skip-target-pip ctl-tools-npm ctl-build-cargo nr-deno nr-conda nr-setuppy nr-pipfile nr-autotools nr-compose pip-e-vcs pip-plain-vcs helm-unreadable helm-readable; do
  mk $t
  out="$D/$t.cdx.json"
  HOME="$D/home" "$W" sbom scan --offline --path "$D/$t" --format cyclonedx-json --output "cyclonedx-json=$out" >"$D/$t.log" 2>&1
  rc=$?
  echo "== $t (exit $rc)"
  python3 -I - "$out" <<'PY'
import json,sys
try: d=json.load(open(sys.argv[1]))
except Exception as e: print("  no document:",e); sys.exit()
def walk(cs):
    for c in cs or []:
        yield c; yield from walk(c.get('components'))
cs=[c.get('purl') or c.get('name') for c in walk(d.get('components'))]
print("  subject:", (d.get("metadata",{}).get("component") or {}).get("purl"))
print("  components:", sorted(cs))
P={p['name']:p['value'] for p in d.get('metadata',{}).get('properties',[])}
for k in ["waybill:graph-completeness","waybill:graph-completeness-reason","waybill:cataloger-failures","waybill:inputs-without-reader","waybill:file-inventory-skipped-build-dirs"]:
    if k in P: print(f"  {k.split(':')[1]}={P[k][:300]}")
PY
  grep -iE 'WARN' "$D/$t.log" | sed 's/^.*WARN/  WARN/' | cut -c1-200
done
chmod -R u+rwX "$D" 2>/dev/null
