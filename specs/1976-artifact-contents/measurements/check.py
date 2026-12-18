#!/usr/bin/env python3
"""Spec 1976 (T003, T024): a regenerated document may differ from its base
version only in what this feature changes, and only for cargo:

- a `pkg:cargo` component's scope: CycloneDX `scope` and the properties
  `waybill:lifecycle-scope` (C42), `waybill:lifecycle-scope-derivation`
  (C62), `waybill:build-inclusion` (C60) and
  `waybill:build-inclusion-derivation` (C61); the same keys as SPDX
  annotations on its package;
- the type and direction of a dependency relationship touching a `pkg:cargo`
  package (SPDX 2.3 `DEPENDS_ON` / `*_DEPENDENCY_OF`; SPDX 3 `dependsOn`
  with or without a lifecycle scope). The set of cargo pairs must not change.

Everything else must be identical. Run from the repository root:

    python3 -I -B check.py <base-commit> <file> [...]
    python3 -I -B check.py --controls <base-commit> <file>

`--controls` damages one copy of the base document three ways (a non-cargo
change, a cargo version change, a removed cargo component) and exits 0 only
if every damage is reported.
"""
import copy
import json
import subprocess
import sys

SCOPE_KEYS = {
    "waybill:lifecycle-scope",
    "waybill:lifecycle-scope-derivation",
    "waybill:build-inclusion",
    "waybill:build-inclusion-derivation",
}
SPDX2_DEP_TYPES = {
    "DEPENDS_ON", "DEV_DEPENDENCY_OF", "BUILD_DEPENDENCY_OF", "TEST_DEPENDENCY_OF",
    "OPTIONAL_DEPENDENCY_OF", "RUNTIME_DEPENDENCY_OF",
}


def is_cargo(purl):
    return isinstance(purl, str) and purl.startswith("pkg:cargo/")


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def mask_cdx(doc):
    for c in list(walk(doc.get("components"))) + [doc.get("metadata", {}).get("component") or {}]:
        if is_cargo(c.get("purl")):
            c.pop("scope", None)
            if c.get("properties"):
                c["properties"] = [p for p in c["properties"] if p.get("name") not in SCOPE_KEYS]
    return doc, set()


def spdx2_purl(pkg):
    for r in pkg.get("externalRefs") or []:
        if r.get("referenceType") == "purl":
            return r.get("referenceLocator")
    return None


def mask_spdx2(doc):
    cargo_ids = {p["SPDXID"] for p in doc.get("packages", []) if is_cargo(spdx2_purl(p))}
    for p in doc.get("packages", []):
        if p["SPDXID"] in cargo_ids and p.get("annotations"):
            p["annotations"] = [a for a in p["annotations"]
                                if not any(k in (a.get("comment") or "") for k in SCOPE_KEYS)]
    pairs = set()
    kept = []
    for r in doc.get("relationships", []):
        a, b, t = r.get("spdxElementId"), r.get("relatedSpdxElement"), r.get("relationshipType")
        if t in SPDX2_DEP_TYPES and (a in cargo_ids or b in cargo_ids):
            # `X DEPENDS_ON Y` and `Y *_DEPENDENCY_OF X` state the same pair.
            pairs.add((a, b) if t == "DEPENDS_ON" else (b, a))
        else:
            kept.append(r)
    doc["relationships"] = kept
    return doc, pairs


def mask_spdx3(doc):
    graph = doc.get("@graph", [])
    cargo_ids = set()
    for e in graph:
        for ident in e.get("externalIdentifier") or []:
            if is_cargo(ident.get("identifier")):
                cargo_ids.add(e.get("spdxId"))
        if is_cargo(e.get("software_packageUrl")):
            cargo_ids.add(e.get("spdxId"))
    pairs = set()
    kept = []
    for e in graph:
        if e.get("relationshipType") == "dependsOn" and (e.get("from") in cargo_ids or
                                                        any(t in cargo_ids for t in e.get("to") or [])):
            for t in e.get("to") or []:
                pairs.add((e.get("from"), t))
            continue
        if e.get("type") == "Annotation" and e.get("subject") in cargo_ids and \
                any(k in (e.get("statement") or "") for k in SCOPE_KEYS):
            continue
        kept.append(e)
    doc["@graph"] = kept
    return doc, pairs


def mask(doc):
    if "bomFormat" in doc:
        return mask_cdx(doc)
    if "spdxVersion" in doc:
        return mask_spdx2(doc)
    return mask_spdx3(doc)


def problems(base, new):
    b, bp = mask(copy.deepcopy(base))
    n, np_ = mask(copy.deepcopy(new))
    out = []
    if bp != np_:
        out.append(f"cargo dependency pairs differ: -{len(bp - np_)} +{len(np_ - bp)}")
    if b != n:
        out.append("documents differ outside the masked cargo scope fields")
    return out


def base_of(commit, path):
    shown = subprocess.run(["git", "show", f"{commit}:{path}"], capture_output=True)
    return json.loads(shown.stdout) if shown.returncode == 0 else None


def controls(commit, path):
    base = base_of(commit, path)
    damaged = []
    d1 = copy.deepcopy(base)
    d2 = copy.deepcopy(base)
    d3 = copy.deepcopy(base)
    if "bomFormat" in base:
        comps = list(walk(d1.get("components")))
        other = next((c for c in comps if not is_cargo(c.get("purl"))), None)
        if other is not None:
            other["name"] = other.get("name", "") + "-damaged"
            damaged.append(("non-cargo change", d1))
        cargo = next((c for c in walk(d2.get("components")) if is_cargo(c.get("purl"))), None)
        if cargo is not None:
            cargo["version"] = "0.0.0-damaged"
            damaged.append(("cargo version change", d2))
        for holder in [d3] + list(walk(d3.get("components"))):
            cs = holder.get("components") or []
            idx = next((i for i, c in enumerate(cs) if is_cargo(c.get("purl"))), None)
            if idx is not None:
                del cs[idx]
                damaged.append(("removed cargo component", d3))
                break
    failures = 0
    for name, doc in damaged:
        reported = bool(problems(base, doc))
        print(f"control {name}: {'reported' if reported else 'NOT REPORTED'}")
        failures += not reported
    print(f"control unchanged copy: {'clean' if not problems(base, copy.deepcopy(base)) else 'REPORTED'}")
    return 1 if failures or not damaged else 0


def main(args):
    if args and args[0] == "--controls":
        return controls(args[1], args[2])
    commit, paths = args[0], args[1:]
    bad = 0
    for path in paths:
        base = base_of(commit, path)
        if base is None:
            print(f"NEW {path}")
            continue
        out = problems(base, json.load(open(path)))
        if out:
            bad += 1
            print(f"FAIL {path}")
            for p in out:
                print(f"   {p}")
    print(f"# {len(paths)} files checked, {bad} with differences outside the cargo scope fields", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
