#!/usr/bin/env python3
"""Spec 1974 (T003, T014): the four public repositories, laid out at their
real paths from manifests fetched at the pins, predicted from the manifests
alone, then scanned with a given waybill binary.

    public_repos.py <downloads> <work> predict
    public_repos.py <downloads> <work> scan <binary> <label>

`<downloads>` holds what the spot check fetched (spotcheck-go/dl-*) plus
`grafana-root/` (grafana's root go.mod/go.sum at e555f0b2). Scans run
offline, with no `go` on PATH, an empty module cache and an empty HOME.
Run with `python3 -I -B`.
"""
import json
import os
import re
import shutil
import subprocess
import sys

PINS = {
    "grafana": "e555f0b2",
    "newrelic": "ca833510",
    "argocd": "d8e3800c",
    "kubernetes": "0a80eebe",
}


def layout(dl, work):
    """Copy each repository's manifests to their paths in the repository."""
    if os.path.exists(work):
        shutil.rmtree(work)
    os.makedirs(work)
    g = os.path.join(work, "grafana")
    for f in ("go.mod", "go.sum"):
        os.makedirs(g, exist_ok=True)
        shutil.copy(os.path.join(dl, "grafana-root", f), os.path.join(g, f))
    for name in sorted(os.listdir(os.path.join(dl, "dl-grafana"))):
        src = os.path.join(dl, "dl-grafana", name)
        if not os.path.isdir(src):
            continue
        dst = os.path.join(g, ".citools", "src", name)
        os.makedirs(dst)
        for f in ("go.mod", "go.sum"):
            if os.path.exists(os.path.join(src, f)):
                shutil.copy(os.path.join(src, f), os.path.join(dst, f))
    shutil.copytree(os.path.join(dl, "dl-newrelic", "repo"), os.path.join(work, "newrelic"))
    os.makedirs(os.path.join(work, "argocd"))
    for f in ("go.mod", "go.sum"):
        shutil.copy(os.path.join(dl, "dl-argocd", "repo", f), os.path.join(work, "argocd", f))
    k = os.path.join(work, "kubernetes", "staging", "src", "k8s.io", "kms", "internal", "plugins", "_mock")
    os.makedirs(k)
    for f in ("go.mod", "go.sum", "go.work"):
        shutil.copy(os.path.join(dl, "dl-k8s", f), os.path.join(k, f))


def go_sum_modules(path):
    """(module, version) pairs of a go.sum's module lines (not `/go.mod`)."""
    out = set()
    for line in open(path, errors="replace"):
        parts = line.split()
        if len(parts) >= 3 and not parts[1].endswith("/go.mod"):
            out.add((parts[0], parts[1]))
    return out


REQ = re.compile(r"^\s*(?:require\s+)?([A-Za-z0-9][^\s()]*\.[^\s()]+)\s+(v[0-9][^\s]*)", re.M)


def requires(go_mod):
    body = re.sub(r"//[^\n]*", "", open(go_mod, errors="replace").read())
    body = re.sub(r"\b(replace|exclude|retract)\s*\([^)]*\)", "", body)
    body = re.sub(r"^\s*(replace|exclude|retract)\b.*$", "", body, flags=re.M)
    return set(REQ.findall(body))


def module_path(go_mod):
    m = re.search(r"^module\s+(\S+)", open(go_mod, errors="replace").read(), re.M)
    return m.group(1) if m else None


def predict(work):
    p = {}
    g = os.path.join(work, "grafana")
    root = go_sum_modules(os.path.join(g, "go.sum"))
    tools = set()
    for dp, _, fns in os.walk(os.path.join(g, ".citools")):
        if "go.sum" in fns:
            tools |= go_sum_modules(os.path.join(dp, "go.sum"))
    p["grafana"] = {
        "citools_module_versions": len(tools),
        "citools_not_in_root": len(tools - root),
        "citools_also_in_root": len(tools & root),
    }
    nr = os.path.join(work, "newrelic")
    own = set()
    reqs = set()
    for dp, _, fns in os.walk(nr):
        if "go.mod" in fns:
            mp = module_path(os.path.join(dp, "go.mod"))
            if mp:
                own.add(mp)
            reqs |= requires(os.path.join(dp, "go.mod"))
    p["newrelic"] = {
        "go_mod_files": sum(1 for dp, _, fns in os.walk(nr) if "go.mod" in fns),
        "distinct_requirements": len(reqs),
        "distinct_non_own_requirements": len({r for r in reqs if r[0] not in own}),
    }
    a = requires(os.path.join(work, "argocd", "go.mod"))
    paths = {x for x, _ in a}
    inc = sorted(f"{x}@{v}" for x, v in a if v.endswith("+incompatible") and any(re.fullmatch(re.escape(x) + r"/v\d+", q) for q in paths))
    p["argocd"] = {"required_incompatible_beside_vN": inc}
    km = [d for d, _, f in os.walk(os.path.join(work, "kubernetes")) if "go.sum" in f][0]
    p["kubernetes"] = {"mock_go_sum_module_versions": len(go_sum_modules(os.path.join(km, "go.sum")))}
    return p


def scan(binary, target, out):
    home = out + ".home"
    cache = out + ".modcache"
    os.makedirs(home, exist_ok=True)
    os.makedirs(cache, exist_ok=True)
    env = {k: v for k, v in os.environ.items() if k not in ("RUST_LOG", "GOFLAGS", "GOWORK")}
    env.update(HOME=home, GOMODCACHE=cache, PATH="/usr/bin:/bin", WAYBILL_FIXED_TIMESTAMP="2026-01-01T00:00:00Z")
    subprocess.run([binary, "--offline", "sbom", "scan", "--path", target, "--no-deep-hash", "--no-deps-dev",
                    "--no-clearly-defined", "--format", "cyclonedx-json", "--output", out],
                   env=env, check=True, capture_output=True)
    return json.load(open(out))


def props(c):
    return {p["name"]: p.get("value") for p in c.get("properties") or []}


def summarize(doc):
    comps = []

    def walk(cs):
        for c in cs or []:
            comps.append(c)
            walk(c.get("components"))
    walk(doc.get("components"))
    go = [c for c in comps if (c.get("purl") or "").startswith("pkg:golang/")]
    tiers, scopes, deriv = {}, {}, {}
    for c in go:
        pr = props(c)
        tiers[pr.get("waybill:sbom-tier")] = tiers.get(pr.get("waybill:sbom-tier"), 0) + 1
        scopes[c.get("scope", "required")] = scopes.get(c.get("scope", "required"), 0) + 1
        d = pr.get("waybill:lifecycle-scope-derivation")
        if d:
            deriv[d] = deriv.get(d, 0) + 1
    gc = {p["name"]: p.get("value") for p in doc["metadata"].get("properties", [])}
    return {
        "golang_components": len(go),
        "tiers": tiers,
        "scopes": scopes,
        "derivations": deriv,
        "graph_completeness": gc.get("waybill:graph-completeness"),
        "purls": sorted(c["purl"] for c in go),
    }


def main(argv):
    dl, work, mode = argv[0], argv[1], argv[2]
    layout(dl, work)
    if mode == "predict":
        print(json.dumps(predict(work), indent=1))
        return 0
    binary, label = argv[3], argv[4]
    result = {}
    out = os.path.join(os.path.dirname(work.rstrip("/")), f"out-{label}")
    os.makedirs(out, exist_ok=True)
    for repo in PINS:
        doc = scan(binary, os.path.join(work, repo), os.path.join(out, f"{repo}.cdx.json"))
        result[repo] = summarize(doc)
    json.dump(result, open(os.path.join(os.path.dirname(work.rstrip("/")), f"public.{label}.json"), "w"), indent=1)
    for repo, s in result.items():
        print(repo, {k: v for k, v in s.items() if k != "purls"})
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
