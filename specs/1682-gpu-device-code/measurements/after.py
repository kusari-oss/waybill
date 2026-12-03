#!/usr/bin/env python3
"""Spec 1682 T032: waybill's SDK output checked file by file against the census.

    python3 -I -B after.py <devicecode.json> <measure-full dir>

<devicecode.json> comes from census-devicecode. <measure-full dir> holds
`base*.json` (main) and `branch*.json` (this branch), as `measure-full`
uploads them. The ground truth is the census, read from file bytes; waybill
is never modelled here.

- **SC-001:** every AMDGPU ELF carries C250 whose single target's processor
  equals the census target string (or the MACH pair for the file without
  one).
- **SC-002:** every bitcode file carries C250 with the census
  `llvm-bcanalyzer` triple; every bundle carries C250 with the census entries
  or compressed header.
- **SC-003:** no C250 component has `waybill:linkage-kind` or a version.
- **C251:** every host with `.hip_fatbin` carries it, with the census
  entries or header.
- **SC-005:** every `base` component is in `branch` with the same JSON once
  C251, and C250 and C12 on code objects, are removed; every new component
  is device code; `dependencies` agree for every `base` ref.
- **SC-006:** the three `branch-run*` CycloneDX documents are identical once
  serial number and timestamps are removed.
"""
import collections
import json
import os
import sys

C250, C251, C12 = "waybill:device-code", "waybill:embedded-device-code", "waybill:linkage-kind"


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def by_path(cdx):
    """Path to the binary-file component at it. Other components can share a
    path (spec 1531's installed-library records name the library file), so
    the one carrying `waybill:binary-class` is preferred."""
    out = {}
    for c in walk(cdx["components"]):
        for o in c.get("evidence", {}).get("occurrences", []):
            k = o.get("location", "").lstrip("./")
            if k not in out or ("waybill:binary-class" in props(c) and "waybill:binary-class" not in props(out[k])):
                out[k] = c
    return out


def strip(c, drop):
    c = json.loads(json.dumps(c))
    c["properties"] = [p for p in c.get("properties", []) if p["name"] not in drop]
    if not c["properties"]:
        del c["properties"]
    return c


def masked(doc):
    d = json.loads(json.dumps(doc))
    d.pop("serialNumber", None)
    d.get("metadata", {}).pop("timestamp", None)
    return json.dumps(d, sort_keys=True)


def main():
    census = json.load(open(sys.argv[1]))
    files = census["files"]
    mach_target = {int(k): next(iter(v)) for k, v in census["mach_to_target"].items()}
    d = sys.argv[2]
    load = lambda n: json.load(open(os.path.join(d, n)))
    base, branch = load("base.cdx.json"), load("branch.cdx.json")
    at = by_path(branch)
    bad = collections.defaultdict(list)
    n = collections.Counter()

    for path, f in sorted(files.items()):
        c = at.get(path.lstrip("./"))
        pr = props(c) if c else {}
        v = json.loads(pr[C250]) if C250 in pr else None
        if f.get("device"):
            n["code-object"] += 1
            want = f["targets"][0] if f.get("targets") else mach_target[f["mach"]]
            got = (v or {}).get("targets", [])
            if v is None or v.get("kind") != "code-object" or len(got) != 1 or got[0].split(":")[0] != want:
                bad["SC-001"].append((path, want, v))
        elif f["kind"].startswith("bitcode"):
            n["bitcode"] += 1
            if v is None or v.get("triple") != f.get("bcanalyzer_triple"):
                bad["SC-002 bitcode"].append((path, f.get("bcanalyzer_triple"), v))
        elif f["kind"] == "offload-bundle":
            n["bundle"] += 1
            want = [e["triple"] for e in f["bundle"]["entries"]]
            if v is None or v.get("entries") != want:
                bad["SC-002 bundle"].append((path, v))
        elif f["kind"] == "offload-bundle-compressed":
            n["bundle-compressed"] += 1
            h = (v or {}).get("compressed", {})
            if v is None or h.get("version") != f["compressed"]["version"] or v.get("entries-read") is not False:
                bad["SC-002 compressed"].append((path, v))
        elif f.get("embedded"):
            n["host"] += 1
            w = json.loads(pr[C251]) if C251 in pr else None
            s = f["embedded"][0]
            if w is None or w.get("size") != s["size"]:
                bad["C251"].append((path, w))
            elif s["bundle"] and w.get("entries") != [e["triple"] for e in s["bundle"]["entries"]]:
                bad["C251 entries"].append(path)
            elif s["compressed"] and w.get("entries-read") is not False:
                bad["C251 compressed"].append(path)

    for c in walk(branch["components"]):
        pr = props(c)
        if C250 in pr and (C12 in pr or c.get("version")):
            bad["SC-003"].append(c.get("name"))

    base_c = {c["bom-ref"]: c for c in walk(base["components"])}
    branch_c = {c["bom-ref"]: c for c in walk(branch["components"])}
    for ref, c in base_c.items():
        b = branch_c.get(ref)
        if b is None:
            bad["SC-005 missing"].append(ref)
            continue
        drop = {C251}
        if C250 in props(b):
            drop |= {C250, C12}
        if strip(c, drop | {C12} if C250 in props(b) else drop) != strip(b, drop):
            bad["SC-005 changed"].append(ref)
    new = [r for r in branch_c if r not in base_c]
    bad["SC-005 new non-device"] = [r for r in new if C250 not in props(branch_c[r])]
    bd = {x["ref"]: sorted(x.get("dependsOn", [])) for x in base.get("dependencies", [])}
    rd = {x["ref"]: sorted(x.get("dependsOn", [])) for x in branch.get("dependencies", [])}
    # An edge may be added only to a new device-code component (the document
    # root lists every top-level component); none may be removed.
    newset = set(new)
    for r in bd:
        added = set(rd.get(r, [])) - set(bd[r])
        removed = set(bd[r]) - set(rd.get(r, []))
        if removed or added - newset:
            bad["SC-005 edges"].append((r, sorted(removed)[:3], sorted(added - newset)[:3]))
        elif added:
            n["edges-to-new-device-code"] += len(added)

    runs = [masked(load(f"branch-run{i}.cdx.json")) for i in range(3)]
    if not (runs[0] == runs[1] == runs[2]):
        bad["SC-006"].append("branch runs differ")

    print("## Spec 1682 after-measurement\n")
    print("census files checked:", dict(n))
    print(f"components: base {len(base_c)}, branch {len(branch_c)}, new {len(new)} (all device code: {not bad['SC-005 new non-device']})")
    kinds = collections.Counter(json.loads(props(branch_c[r])[C250])["kind"] for r in new)
    print("new components by kind:", dict(kinds))
    print("hosts with C251:", sum(1 for c in branch_c.values() if C251 in props(c)))
    print("scope of code objects under share/rocrtst:", dict(collections.Counter(at[p].get("scope", "-") for p, f in files.items() if f.get("device") and p.startswith("share/rocrtst"))))
    print("failures:", {k: len(v) for k, v in bad.items() if v} or "none")
    for k, v in bad.items():
        for x in v[:3]:
            print(f"  {k}: {x}")
    sys.exit(1 if any(bad.values()) else 0)


if __name__ == "__main__":
    main()
