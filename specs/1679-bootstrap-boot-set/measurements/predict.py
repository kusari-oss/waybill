#!/usr/bin/env python3
"""Spec 1679 T001: exact predictions for the closure goldens, written before
any code change.

    python3 -I -B predict.py <public_corpus dir> <ghc_boot_libraries.tsv> \
        <ghc_boot_dependencies.tsv> > predictions.json

Reads committed files only (stdlib). It does not run waybill or reuse its
code: the rules come from the spec and the contracts, written independently.

For each closure golden (C219 present, no `source` key):
- **Added**: each bootstrap compiler's (`ghc-binary-*`, not C219 `project`)
  table libraries for `all` plus the system's family, whose purl no
  component holds (FR-001, FR-003).
- **C247** for each added library: its table dependencies at its release.
  Resolution, as spec 1653 does it: first a component with the same C218
  label and name; otherwise any component holding
  `pkg:hackage/<dep>@<version its release ships>`. Both are evaluated over
  the golden's components plus every component added to that golden.
  A dependency resolving nowhere is `absent`; with no dependency row, the
  library is `unknown`.
- **Edges**: each added library depends on the purls its dependencies
  resolve to. No present component gains an edge (spec 1655 closed
  reachability over what was present; FR-004).
- **Document scope (CycloneDX)**:
  - The orphan count in C190 rises by the number of added components that
    are unreachable from the root. That is all of them, because no
    reachable component gains an edge to one.
  - `boot-library-edges-incomplete` appears, or its counts change, by the
    number of added libraries that are incomplete or unknown.
  - The Hackage composition's `assemblies` grows by exactly the added
    bom-refs.
  - The `dependencies` composition, which lists every component, grows by
    the same.
"""

import hashlib
import json
import os
import sys

C218 = "waybill:boot-library-compiler"
C219 = "waybill:ghc-boot-libraries"
C190 = "waybill:graph-completeness-reason"


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(x):
    return {p["name"]: p["value"] for p in x.get("properties", [])}


def family(system):
    return {"linux": "linux", "darwin": "darwin"}.get(system.split("-", 1)[-1], system)


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def load_versions(path):
    out = {}
    for line in open(path, encoding="utf-8"):
        if line.startswith("#") or line.startswith("ghc\t"):
            continue
        ghc, lib, ver, _src, plat = line.rstrip("\n").split("\t")
        out.setdefault(ghc, {}).setdefault(plat, {})[lib] = ver
    return out


def load_deps(path):
    out, header = {}, None
    for line in open(path, encoding="utf-8"):
        if line.startswith("#"):
            continue
        f = line.rstrip("\n").split("\t")
        if header is None:
            header = f
            continue
        out.setdefault(f[0], {})[f[1]] = [] if f[3] == "-" else [d for d in f[3].split(" ") if d]
    return out


def version_of(versions, release, name, fam):
    rows = versions.get(release, {})
    return rows.get(fam, {}).get(name) or rows.get("all", {}).get(name)


def reason_parts(s):
    return [p for p in (s or "").split("; ") if p]


def main():
    corpus, vtsv, dtsv = sys.argv[1:4]
    versions, deps = load_versions(vtsv), load_deps(dtsv)
    result = {"inputs": {"ghc_boot_libraries.tsv": sha(vtsv), "ghc_boot_dependencies.tsv": sha(dtsv)}, "targets": {}}
    for target in sorted(os.listdir(corpus)):
        f = os.path.join(corpus, target, "cdx.json")
        if not os.path.isfile(f):
            continue
        doc = json.load(open(f, encoding="utf-8"))
        dp = props(doc.get("metadata", {}))
        if C219 not in dp:
            continue
        c219 = json.loads(dp[C219])
        if "source" in c219:
            continue
        fam = family(c219.get("system") or "")
        project = c219.get("project")
        boot = sorted(k for k in c219.get("compilers", {}) if k.startswith("ghc-binary-") and k != project)
        comps = list(walk(doc.get("components", [])))
        held = {(c.get("purl") or "").split("?")[0] for c in comps}
        by_label = {}
        for c in comps:
            lab = props(c).get(C218)
            if lab:
                by_label.setdefault(lab, {})[c["name"]] = c["purl"].split("?")[0]
        added = []
        for label in boot:
            release = label[len("ghc-binary-"):]
            if c219["compilers"].get(label) != "in-table":
                continue
            for name in sorted(deps.get(release, {})):
                ver = version_of(versions, release, name, fam)
                if not ver:
                    continue
                purl = f"pkg:hackage/{name}@{ver}"
                if purl in held:
                    continue
                held.add(purl)
                by_label.setdefault(label, {})[name] = purl
                added.append({"purl": purl, "label": label, "release": release, "name": name})
        incomplete = unknown = 0
        for a in added:
            row = deps.get(a["release"], {}).get(a["name"])
            if row is None:
                a["c247"] = {"reason": "library-not-in-table"}
                unknown += 1
                a["edges"] = []
                continue
            edges, absent = [], []
            for dep in row:
                to = by_label.get(a["label"], {}).get(dep)
                if to is None:
                    v = version_of(versions, a["release"], dep, fam)
                    cand = f"pkg:hackage/{dep}@{v}" if v else None
                    to = cand if cand in held else None
                if to is None:
                    absent.append(dep)
                else:
                    edges.append(to)
            a["edges"] = sorted(set(edges))
            a["c247_absent"] = sorted(set(absent))
            if absent:
                incomplete += 1
        parts = reason_parts(dp.get(C190))
        orphan_prefix = "orphaned-components-detected: "
        if added and not any(p.startswith(orphan_prefix) for p in parts):
            # No orphans before: the added ones are the first. The reason
            # leads the list when present (graph_completeness::compute).
            parts = [f"{orphan_prefix}0 component(s) not reachable from root"] + parts
        new_parts = []
        for p in parts:
            if p.startswith("orphaned-components-detected: "):
                n = int(p.split(": ", 1)[1].split(" ", 1)[0])
                new_parts.append(f"orphaned-components-detected: {n + len(added)} component(s) not reachable from root")
            else:
                new_parts.append(p)
        bl = [p for p in parts if p.startswith("boot-library-edges-incomplete: ")]
        if incomplete + unknown and not bl:
            new_parts.insert(
                1,
                f"boot-library-edges-incomplete: {incomplete + unknown} hackage boot librar(ies), "
                f"{incomplete} with dependencies not in the document, {unknown} without dependency data",
            )
        elif bl:
            new_parts.append("UNPREDICTED: existing boot-library-edges-incomplete would change")
        hackage_comp = [c for c in doc.get("compositions", []) if any(r.startswith("pkg:hackage/") for r in c.get("assemblies", []))]
        dep_comp = [c for c in doc.get("compositions", []) if c.get("dependencies")]
        result["targets"][target] = {
            "cdx_sha256": sha(f),
            "bootstrap": boot,
            "added": added,
            "c190_before": dp.get(C190),
            "c190_after": "; ".join(new_parts),
            "hackage_assemblies": [len(hackage_comp[0]["assemblies"]) if hackage_comp else None, (len(hackage_comp[0]["assemblies"]) + len(added)) if hackage_comp else None],
            "dependencies_composition": [len(dep_comp[0]["dependencies"]) if dep_comp else None, (len(dep_comp[0]["dependencies"]) + len(added)) if dep_comp else None],
        }
    json.dump(result, sys.stdout, indent=1, sort_keys=True)
    print()


if __name__ == "__main__":
    main()
