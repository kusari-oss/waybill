#!/usr/bin/env bash
# Go host reads: what a Go scan's document takes from the scanning host.
#
#   bash go-host-probe.sh <waybill binary> <out dir>
#
# Builds, with no network:
# - a local module proxy (file://) holding three synthetic modules:
#   example.invalid/waybill-fixture-dep (imports -indirect),
#   example.invalid/waybill-fixture-indirect, example.invalid/waybill-fixture-unused;
# - a tree whose main package imports -dep, and whose go.mod also requires
#   -unused (imported by nothing), with go.sum lines for all three;
# - a warm module cache, filled by the real `go` toolchain from that proxy.
# Then scans the tree in several host configurations and prints, per row,
# C104, each fixture module's claim, its transitive source, build inclusion
# and its outgoing edges. Requires `go` on PATH and python3.
set -euo pipefail
WB=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
OUT=$2
GO=$(command -v go)
rm -rf "${OUT:?}"
mkdir -p "$OUT"
P=$OUT/proxy T=$OUT/tree W=$OUT/warm D=$OUT/docs
mkdir -p "$P" "$T" "$W" "$D" "$OUT/empty"

# 1. The proxy: each module's .mod, .info, list and zip.
python3 -I - "$P" <<'PY'
import sys, os, zipfile, json
P = sys.argv[1]
mods = {
  "waybill-fixture-dep": ("module example.invalid/waybill-fixture-dep\n\ngo 1.21\n\nrequire example.invalid/waybill-fixture-indirect v1.0.0\n",
                          {"dep.go": 'package dep\n\nimport _ "example.invalid/waybill-fixture-indirect"\n\nfunc Dep() {}\n'}),
  "waybill-fixture-indirect": ("module example.invalid/waybill-fixture-indirect\n\ngo 1.21\n", {"indirect.go": "package indirect\n"}),
  "waybill-fixture-unused": ("module example.invalid/waybill-fixture-unused\n\ngo 1.21\n", {"unused.go": "package unused\n"}),
}
for name, (gomod, files) in mods.items():
    d = os.path.join(P, "example.invalid", name, "@v"); os.makedirs(d, exist_ok=True)
    open(os.path.join(d, "list"), "w").write("v1.0.0\n")
    open(os.path.join(d, "v1.0.0.mod"), "w").write(gomod)
    open(os.path.join(d, "v1.0.0.info"), "w").write(json.dumps({"Version": "v1.0.0", "Time": "2026-01-01T00:00:00Z"}))
    prefix = f"example.invalid/{name}@v1.0.0/"
    with zipfile.ZipFile(os.path.join(d, "v1.0.0.zip"), "w") as z:
        z.writestr(prefix + "go.mod", gomod)
        for f, body in files.items():
            z.writestr(prefix + f, body)
PY

# 2. The tree.
cat > "$T/go.mod" <<'EOF'
module example.invalid/waybill-fixture-app

go 1.21

require (
	example.invalid/waybill-fixture-dep v1.0.0
	example.invalid/waybill-fixture-unused v1.0.0
)

require example.invalid/waybill-fixture-indirect v1.0.0 // indirect
EOF
cat > "$T/main.go" <<'EOF'
package main

import dep "example.invalid/waybill-fixture-dep"

func main() { dep.Dep() }
EOF

# 3. The warm cache and go.sum, from the proxy, with the real toolchain.
goenv() { env -i PATH="$(dirname "$GO"):/usr/bin:/bin" HOME="$OUT/gohome" GOMODCACHE="$W" \
  GOPROXY="file://$P" GOSUMDB=off GOFLAGS=-mod=mod GOTOOLCHAIN=local GONOSUMDB=example.invalid "$@"; }
mkdir -p "$OUT/gohome"
for m in dep indirect unused; do
  ( cd "$T" && goenv "$GO" mod download -json "example.invalid/waybill-fixture-$m@v1.0.0" ) \
    | python3 -I -c 'import json,sys; d=json.load(sys.stdin); print(d["Path"], d["Version"], d["Sum"]); print(d["Path"], d["Version"]+"/go.mod", d["GoModSum"])'
done | sort > "$T/go.sum"
( cd "$T" && goenv "$GO" list all >/dev/null )   # the cache holds what `go list all` needs
chmod -R u+w "$W"

# 4. Scans. Every row: --offline unless it says online; fresh HOME.
row() { # name, home, extra env (k=v ...), -- waybill args
  local name=$1 home=$2; shift 2
  local envs=()
  while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do envs+=("$1"); shift; done
  shift
  local paths="$(dirname "$GO"):/usr/bin:/bin"
  for e in "${envs[@]:-}"; do [ "$e" = "NOGO=1" ] && paths="/usr/bin:/bin"; done
  env -i PATH="$paths" HOME="$home" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z WAYBILL_DEPS_DEV_NO_CACHE=1 \
    ${envs[@]:+"${envs[@]}"} "$WB" "$@" --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$D/$name.cdx.json" --output "spdx-2.3-json=$D/$name.spdx.json" \
    --output "spdx-3-json=$D/$name.spdx3.json" >/dev/null 2>"$D/$name.err" || echo "$name: exit $?" >&2
}
warmhome=$OUT/warmhome; mkdir -p "$warmhome/go/pkg"; cp -R "$W" "$warmhome/go/pkg/mod"
gopath=$OUT/gopath; mkdir -p "$gopath/pkg"; cp -R "$W" "$gopath/pkg/mod"
cache=$OUT/gomodcache; cp -R "$W" "$cache"

row cold "$OUT/empty" -- --offline sbom scan --path "$T" --no-deep-hash
row cold-no-go "$OUT/empty" NOGO=1 -- --offline sbom scan --path "$T" --no-deep-hash
row warm-home "$warmhome" -- --offline sbom scan --path "$T" --no-deep-hash
row warm-gomodcache "$OUT/empty" GOMODCACHE="$cache" -- --offline sbom scan --path "$T" --no-deep-hash
row warm-gopath "$OUT/empty" GOPATH="$gopath" -- --offline sbom scan --path "$T" --no-deep-hash
row warm-home-no-go "$warmhome" NOGO=1 -- --offline sbom scan --path "$T" --no-deep-hash
# Online, with the network shut by GOPROXY=off and waybill's enrichers off.
ON=(sbom scan --path "$T" --no-deep-hash --no-deps-dev --no-clearly-defined --enrich-no-cache)
row online-cold "$OUT/empty" GOPROXY=off GOFLAGS=-mod=mod -- "${ON[@]}"
row online-warm-home "$warmhome" GOPROXY=off GOFLAGS=-mod=mod -- "${ON[@]}"
# The tree as a one-layer docker-save image at /app, scanned with a warm HOME.
python3 -I - "$T" "$OUT/image.tar" <<'PY'
import sys, tarfile, io, json, hashlib, os
tree, out = sys.argv[1], sys.argv[2]
layer = io.BytesIO()
with tarfile.open(fileobj=layer, mode="w", format=tarfile.GNU_FORMAT) as t:
    for root, dirs, files in os.walk(tree):
        dirs.sort()
        for f in sorted(files):
            p = os.path.join(root, f); arc = "app/" + os.path.relpath(p, tree)
            ti = t.gettarinfo(p, arc); ti.mtime = 0; ti.uid = ti.gid = 0; ti.uname = ti.gname = ""
            t.addfile(ti, open(p, "rb"))
b = layer.getvalue(); dig = hashlib.sha256(b).hexdigest()
cfg = json.dumps({"architecture": "amd64", "os": "linux", "rootfs": {"type": "layers", "diff_ids": ["sha256:" + dig]}}).encode()
cdig = hashlib.sha256(cfg).hexdigest()
man = json.dumps([{"Config": cdig + ".json", "RepoTags": ["waybill-fixture-app:1"], "Layers": [dig + "/layer.tar"]}]).encode()
with tarfile.open(out, "w") as t:
    for name, body in ((dig + "/layer.tar", b), (cdig + ".json", cfg), ("manifest.json", man)):
        ti = tarfile.TarInfo(name); ti.size = len(body); ti.mtime = 0; t.addfile(ti, io.BytesIO(body))
PY
row image-cold "$OUT/empty" -- --offline sbom scan --image "$OUT/image.tar" --no-deep-hash
row image-warm-home "$warmhome" -- --offline sbom scan --image "$OUT/image.tar" --no-deep-hash
# Spec 1990: the same with --go-host-cache (a binary without the flag fails
# these rows, which then print NO DOCUMENT).
row flag-cold "$OUT/empty" -- --offline sbom scan --path "$T" --no-deep-hash --go-host-cache
row flag-warm-home "$warmhome" -- --offline sbom scan --path "$T" --no-deep-hash --go-host-cache
row flag-warm-gomodcache "$OUT/empty" GOMODCACHE="$cache" -- --offline sbom scan --path "$T" --no-deep-hash --go-host-cache
row flag-warm-gopath "$OUT/empty" GOPATH="$gopath" -- --offline sbom scan --path "$T" --no-deep-hash --go-host-cache
row flag-online-warm-home "$warmhome" GOPROXY=off GOFLAGS=-mod=mod -- "${ON[@]}" --go-host-cache
row flag-image-warm-home "$warmhome" -- --offline sbom scan --image "$OUT/image.tar" --no-deep-hash --go-host-cache
# A Go configuration file (GOENV) naming the warm cache and -mod=vendor.
printf 'GOMODCACHE=%s\nGOFLAGS=-mod=vendor\n' "$cache" > "$OUT/goenv"
row goenv-file "$OUT/empty" GOENV="$OUT/goenv" -- --offline sbom scan --path "$T" --no-deep-hash
row flag-goenv-file "$OUT/empty" GOENV="$OUT/goenv" -- --offline sbom scan --path "$T" --no-deep-hash --go-host-cache

# cargo (#2134): the committed optional_dep/cargo fixture, online.
REPO=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
CT=$OUT/cargo-tree; cp -R "$REPO/waybill-cli/tests/fixtures/optional_dep/cargo" "$CT"
CON=(sbom scan --path "$CT" --no-deep-hash --no-deps-dev --no-clearly-defined --enrich-no-cache)
crow() { # name, home, cargo_home or "", extra args...
  local name=$1 home=$2 ch=$3; shift 3
  local envs=(PATH="$PATH" HOME="$home" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z WAYBILL_DEPS_DEV_NO_CACHE=1)
  [ -n "$ch" ] && envs+=(CARGO_HOME="$ch")
  env -i "${envs[@]}" "$WB" "${CON[@]}" "$@" --format cyclonedx-json \
    --output "cyclonedx-json=$D/$name.cdx.json" >/dev/null 2>"$D/$name.err" || echo "$name: exit $?" >&2
}
CARGO_REAL_HOME=${CARGO_PROBE_HOME:-$HOME}
crow cargo-online-empty "$OUT/empty" ""
crow cargo-online-warm "$CARGO_REAL_HOME" ""
crow cargo-online-warm-flag "$CARGO_REAL_HOME" "" --cargo-host-cache

# 5. The rows.
python3 -I - "$D" <<'PY'
import json, sys, os
d = sys.argv[1]
rows = ["cold", "cold-no-go", "warm-home", "warm-gomodcache", "warm-gopath", "warm-home-no-go",
        "online-cold", "online-warm-home", "image-cold", "image-warm-home",
        "flag-cold", "flag-warm-home", "flag-warm-gomodcache", "flag-warm-gopath", "flag-online-warm-home",
        "flag-image-warm-home", "goenv-file", "flag-goenv-file"]
def comps(doc):
    out = []
    def walk(cs):
        for c in cs or []:
            out.append(c); walk(c.get("components"))
    walk(doc.get("components"))
    if doc.get("metadata", {}).get("component"):
        out.append(doc["metadata"]["component"])
    return out
for r in rows:
    p = f"{d}/{r}.cdx.json"
    if not os.path.exists(p):
        print(f"{r}\tNO DOCUMENT"); continue
    doc = json.load(open(p))
    props = {x["name"]: x["value"] for x in doc["metadata"].get("properties", [])}
    c104 = props.get("waybill:graph-completeness", "-")
    reason = props.get("waybill:graph-completeness-reason", "")
    ref = {c.get("bom-ref"): c.get("name") for c in comps(doc)}
    edges = {x["ref"]: sorted(ref.get(t, t).replace("example.invalid/", "") for t in x.get("dependsOn", [])) for x in doc.get("dependencies", [])}
    claims = {}
    for rec in doc.get("compositions", []):
        for kind in ("dependencies",):
            for b in rec.get(kind, []):
                claims[b] = rec.get("aggregate")
    cells = []
    for c in sorted(comps(doc), key=lambda c: c.get("purl", "")):
        purl = c.get("purl", "")
        if "waybill-fixture" not in purl:
            continue
        cp = {x["name"]: x["value"] for x in c.get("properties", [])}
        short = c["name"].replace("example.invalid/", "")
        c345 = cp.get("waybill:management-source")
        c345 = ";".join(f'{e["source"]}:{e["from"]}:{"+".join(e["decided"])}' for e in json.loads(c345)) if c345 else "-"
        cells.append(f'{short}[claim={claims.get(c.get("bom-ref"), "-")} src={cp.get("waybill:go-transitive-source", "-")} incl={cp.get("waybill:build-inclusion", "-")} c345={c345} -> {",".join(edges.get(c.get("bom-ref"), [])) or "-"}]')
    err = open(f"{d}/{r}.err").read() if os.path.exists(f"{d}/{r}.err") else ""
    warned = "warn=yes" if "--go-host-cache to use it" in err else "warn=no"
    print(f"{r}\tC104={c104}{(' ('+reason+')') if reason else ''}\t{warned}\t" + " ".join(cells))
for r in ["cargo-online-empty", "cargo-online-warm", "cargo-online-warm-flag"]:
    p = f"{d}/{r}.cdx.json"
    if not os.path.exists(p):
        print(f"{r}\tNO DOCUMENT"); continue
    doc = json.load(open(p))
    cells = []
    for c in sorted(comps(doc), key=lambda c: c.get("name", "")):
        if not str(c.get("purl", "")).startswith("pkg:cargo/"):
            continue
        cp = {x["name"]: x["value"] for x in c.get("properties", [])}
        c345 = cp.get("waybill:management-source")
        c345 = ";".join(f'{e["source"]}:{e["from"]}:{"+".join(e["decided"])}' for e in json.loads(c345)) if c345 else "-"
        cells.append(f'{c["name"]}[scope={c.get("scope", "-")} life={cp.get("waybill:lifecycle-scope", "-")} c199={cp.get("waybill:cargo-activation-evidence", "-")} c345={c345}]')
    err = open(f"{d}/{r}.err").read() if os.path.exists(f"{d}/{r}.err") else ""
    warned = "warn=yes" if "--cargo-host-cache to use it" in err else "warn=no"
    print(f"{r}\t{warned}\t" + " ".join(cells))
PY
