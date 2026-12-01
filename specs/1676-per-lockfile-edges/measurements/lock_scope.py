#!/usr/bin/env python3
"""Spec 1676 (#1761), US1: dependency names resolved within their own lockfile.

Run as `python3 -I -B lock_scope.py --target NAME CLONE DOC [--target ...]`.
Standard library only; no network.

For each target it parses every `Cargo.lock`, `package-lock.json` (v2/v3) and
`yarn.lock` (v1) under CLONE (skipping `.git`, `node_modules` and the corpus
cache's `emitted/`), and resolves each entry's dependency names **within that
lockfile**: what the package manager itself would install. It then reports:

  conflicts   names two or more lockfiles of one ecosystem pin at different
              versions;
  edges       for every dependent of a conflicting name, the version its own
              lockfile resolves, and the targets the document gives that
              dependent for that name;
  wrong       dependents whose document edge goes to a version their own
              lockfile does not resolve (#1761 shape 1), or that miss their
              own lockfile's version (shape 2).

DOC is a CycloneDX document of CLONE: a committed golden, or a waybill scan
with no golden filter (the hpack goldens keep `pkg:hackage/*` only, #1677).
Either way its edges are **waybill output**, and the report labels them so.
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import sys
import urllib.parse

SKIP = {".git", "node_modules", "emitted"}


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


# ---- lockfile parsers: entries {(name, version): {dep name: dep version}} ----

def parse_cargo_lock(text):
    pkgs, cur = [], None
    for line in text.splitlines():
        s = line.strip()
        if s == "[[package]]":
            cur = {"deps": []}
            pkgs.append(cur)
        elif cur is not None and (m := re.match(r'(name|version) = "([^"]*)"', s)):
            cur[m.group(1)] = m.group(2)
        elif cur is not None and s.startswith('"') and "deps_open" in cur:
            cur["deps"].append(s.strip('",'))
        elif cur is not None and s.startswith("dependencies = ["):
            cur["deps_open"] = True
            inline = s[len("dependencies = ["):]
            for d in re.findall(r'"([^"]+)"', inline):
                cur["deps"].append(d)
            if inline.rstrip().endswith("]"):
                cur.pop("deps_open")
        elif cur is not None and s == "]":
            cur.pop("deps_open", None)
    versions = {}
    for p in pkgs:
        versions.setdefault(p.get("name"), set()).add(p.get("version"))
    out = {}
    for p in pkgs:
        deps = {}
        for d in p["deps"]:
            parts = d.split(" ")
            name = parts[0]
            if len(parts) > 1:
                deps[name] = parts[1]
            elif len(versions.get(name, ())) == 1:
                deps[name] = next(iter(versions[name]))
        out[(p.get("name"), p.get("version"))] = deps
    return out


def parse_package_lock(text):
    doc = json.loads(text)
    pkgs = doc.get("packages") or {}
    out = {}

    def resolve(path, dep):
        # node's lookup: nearest node_modules/<dep> walking up from `path`.
        base = path
        while True:
            cand = (base + "/node_modules/" + dep) if base else ("node_modules/" + dep)
            if cand in pkgs:
                return pkgs[cand].get("version")
            if not base:
                return None
            idx = base.rfind("/node_modules/")
            base = base[:idx] if idx >= 0 else ""

    for path, meta in pkgs.items():
        if not path:
            name, version = doc.get("name"), doc.get("version")
        else:
            name = meta.get("name") or path.rsplit("node_modules/", 1)[-1]
            version = meta.get("version")
        deps = {}
        for field in ("dependencies", "optionalDependencies"):
            for dep in (meta.get(field) or {}):
                v = resolve(path, dep)
                if v:
                    deps[dep] = v
        out[(name, version)] = deps
    return out


def parse_yarn_v1(text):
    blocks, cur = [], None
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith(" "):
            specs = [s.strip().strip('"') for s in line.rstrip(":").split(",")]
            cur = {"specs": specs, "deps": {}, "in_deps": False}
            blocks.append(cur)
        elif cur is not None:
            s = line.strip()
            if line.startswith("    ") and cur["in_deps"]:
                m = re.match(r'"?([^"\s]+)"?\s+"?([^"]+)"?', s)
                if m:
                    cur["deps"][m.group(1)] = m.group(2)
            else:
                cur["in_deps"] = s in ("dependencies:", "optionalDependencies:")
                if s.startswith("version "):
                    cur["version"] = s.split(" ", 1)[1].strip('"')
    by_spec = {}
    for b in blocks:
        for sp in b["specs"]:
            by_spec[sp] = b
    out = {}
    for b in blocks:
        name = b["specs"][0].rsplit("@", 1)[0]
        deps = {}
        for dn, rng in b["deps"].items():
            t = by_spec.get(f"{dn}@{rng}")
            if t and t.get("version"):
                deps[dn] = t["version"]
        out[(name, b.get("version"))] = deps
    return out


PARSERS = {"Cargo.lock": ("cargo", parse_cargo_lock), "package-lock.json": ("npm", parse_package_lock), "yarn.lock": ("npm", parse_yarn_v1)}


def lockfiles(root):
    for d, dirs, files in os.walk(root):
        dirs[:] = sorted(x for x in dirs if x not in SKIP)
        for f in sorted(files):
            if f in PARSERS:
                p = os.path.join(d, f)
                if f == "yarn.lock" and "# yarn lockfile v1" not in open(p, encoding="utf-8", errors="replace").read(400):
                    continue
                yield p, PARSERS[f]


# ---- the document's edges (waybill output) ----

def purl_key(purl):
    """(ecosystem, name, version) of a PURL, decoded, qualifiers dropped."""
    m = re.match(r"pkg:([^/]+)/(.+)@([^?#]+)", purl or "")
    if not m:
        return None
    return m.group(1), urllib.parse.unquote(m.group(2)), urllib.parse.unquote(m.group(3))


def document_edges(path):
    d = json.load(open(path))

    def walk(cs):
        for c in cs:
            yield c
            yield from walk(c.get("components", []))
    ref = {c.get("bom-ref"): c.get("purl") for c in walk(d.get("components", []))}
    mc = d.get("metadata", {}).get("component") or {}
    ref[mc.get("bom-ref")] = mc.get("purl")
    edges = {}
    for e in d.get("dependencies", []):
        f = purl_key(ref.get(e.get("ref")))
        if not f:
            continue
        for t in e.get("dependsOn", []):
            tk = purl_key(ref.get(t))
            if tk:
                edges.setdefault(f, set()).add(tk)
    return edges


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target", nargs=3, action="append", metavar=("NAME", "CLONE", "DOC"), required=True)
    a = ap.parse_args()
    report = {"run_date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
              "probe_sha256": sha256(os.path.abspath(__file__)), "targets": []}
    for name, clone, doc in a.target:
        locks = {}
        for p, (eco, parse) in lockfiles(clone):
            locks[os.path.relpath(p, clone)] = (eco, parse(open(p, encoding="utf-8", errors="replace").read()))
        pinned = {}
        for rel, (eco, entries) in locks.items():
            for (n, v) in entries:
                pinned.setdefault((eco, n), {}).setdefault(v, []).append(rel)
        # #1761's population: a name whose versions differ BETWEEN lockfiles.
        # A name several versions of which one lockfile holds (npm nesting,
        # Cargo's `"name version"`) is resolved inside that lockfile already
        # and is reported apart, as context.
        conflicts, within = {}, {}
        for (e, n), vs in pinned.items():
            files = {f for ls in vs.values() for f in ls}
            if len(vs) > 1 and len(files) > 1 and any(set(ls) != files for ls in vs.values()):
                conflicts[f"{e}:{n}"] = {v: sorted(ls) for v, ls in vs.items()}
            elif len(vs) > 1:
                within[f"{e}:{n}"] = {v: sorted(ls) for v, ls in vs.items()}
        edges = document_edges(doc) if doc != "-" and os.path.exists(doc) else {}
        # A golden filtered to another ecosystem (#1677) says nothing about this one.
        in_doc = {k[0] for k in edges} | {t[0] for ts in edges.values() for t in ts}
        rows, wrong = [], 0
        for rel, (eco, entries) in sorted(locks.items()):
            for (n, v), deps in sorted(entries.items(), key=lambda x: (str(x[0][0]), str(x[0][1]))):
                for dn, dv in sorted(deps.items()):
                    if f"{eco}:{dn}" not in conflicts:
                        continue
                    got = sorted(t[2] for t in edges.get((eco, n, v), ()) if t[0] == eco and t[1] == dn)
                    if eco not in in_doc:
                        bad = None
                    else:
                        bad = dv not in got or any(g != dv for g in got)
                    wrong += bool(bad)
                    rows.append({"lockfile": rel, "dependent": f"{n}@{v}", "dependency": dn, "own_lockfile_resolves": dv,
                                 "document_edges_waybill_output": got, "wrong": bad})
        report["targets"].append({
            "target": name, "doc_sha256": sha256(doc) if doc != "-" and os.path.exists(doc) else None,
            "lockfiles": {rel: {"ecosystem": eco, "sha256": sha256(os.path.join(clone, rel)), "entries": len(ent)} for rel, (eco, ent) in sorted(locks.items())},
            "conflicts": conflicts, "within_one_lockfile_context": len(within),
            "ecosystems_in_document": sorted(in_doc),
            "dependents_of_conflicting_names": rows, "wrong_edges": wrong,
        })
    json.dump(report, sys.stdout, indent=1, sort_keys=True)
    print()


if __name__ == "__main__":
    main()
