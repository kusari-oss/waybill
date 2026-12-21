#!/usr/bin/env bash
# Spec 1987 (T003, research R7): a Gradle cache built for a real tree from its
# own declarations, with no network. Scans TREE offline with an empty HOME;
# writes, for each exact pkg:maven component of the Gradle reader, a cached POM
# under OUT/home/.gradle/caches/modules-2/files-2.1/ declaring one synthetic
# leaf; then scans TREE with an empty HOME (empty.cdx.json), the warm HOME
# (warm.cdx.json) and the warm HOME with --gradle-host-cache (optin.cdx.json;
# that scan fails on a binary without the flag, which is expected).
# Usage: synthetic-cache.sh WAYBILL TREE OUT
set -euo pipefail
B=$1; T=$2; O=$3
rm -rf "${O:?}"; mkdir -p "$O/empty" "$O/home"
scan() { # HOME OUTPUT [ARGS...]
  local h=$1 out=$2; shift 2
  env -u GRADLE_USER_HOME -u M2_REPO -u MAVEN_HOME -u CARGO_HOME -u WAYBILL_TEST_GRADLE_CACHE \
    HOME="$h" GOMODCACHE="$h/gomod" GOPATH="$h/gopath" "$B" --offline sbom scan --path "$T" --no-deep-hash \
    --format cyclonedx-json --output "cyclonedx-json=$out" "$@" >/dev/null 2>"$out.err"
}
scan "$O/empty" "$O/empty.cdx.json"
python3 -I - "$O/empty.cdx.json" "$O/home/.gradle/caches/modules-2/files-2.1" <<'PY'
import json, os, sys, urllib.parse, hashlib
doc = json.load(open(sys.argv[1])); root = sys.argv[2]
def comps(cs):
    for c in cs or []:
        yield c; yield from comps(c.get("components"))
def pom(g, a, v, deps):
    d = "".join(f"<dependency><groupId>{dg}</groupId><artifactId>{da}</artifactId><version>{dv}</version></dependency>" for dg, da, dv in deps)
    return f"<project><modelVersion>4.0.0</modelVersion><groupId>{g}</groupId><artifactId>{a}</artifactId><version>{v}</version><dependencies>{d}</dependencies></project>\n"
def write(g, a, v, deps):
    sha = hashlib.sha1(f"{g}:{a}:{v}".encode()).hexdigest()
    d = os.path.join(root, g, a, v, sha); os.makedirs(d, exist_ok=True)
    open(os.path.join(d, f"{a}-{v}.pom"), "w").write(pom(g, a, v, deps))
n = 0
for c in comps(doc.get("components")):
    p = c.get("purl") or ""
    props = {x["name"]: x["value"] for x in c.get("properties") or []}
    if not p.startswith("pkg:maven/") or "waybill:gradle-subproject-tier" not in props:
        continue
    body = p[len("pkg:maven/"):].split("?")[0].split("#")[0]
    if "@" not in body:
        continue
    path, v = body.rsplit("@", 1)
    v = urllib.parse.unquote(v)
    if not v or any(ch in v for ch in "[](),${}+*") or "/" not in path:
        continue
    g, a = (urllib.parse.unquote(x) for x in path.split("/", 1))
    n += 1
    leaf = ("org.waybill.fixture.synthetic", f"waybill-fixture-leaf-{n}", "1.0.0")
    write(g, a, v, [leaf]); write(*leaf, [])
print(f"cached {n} declared coordinates", file=sys.stderr)
PY
scan "$O/home" "$O/warm.cdx.json"
scan "$O/home" "$O/optin.cdx.json" --gradle-host-cache || echo "optin scan failed (expected on a binary without --gradle-host-cache)"
