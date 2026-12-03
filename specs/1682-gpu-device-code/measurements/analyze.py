#!/usr/bin/env python3
"""Spec 1682 FR-001: tables from the device-code census, joined with a scan.

    python3 -I -B analyze.py <devicecode.json> <branch.cdx.json> [<ELF.h>]

<devicecode.json> comes from `census/devicecode.py` (census-devicecode in the
TheRock fixture repository). <branch.cdx.json> is a `measure-full` CycloneDX
document of the same tree. <ELF.h> is LLVM's `llvm/include/llvm/BinaryFormat/ELF.h`;
when given, the census's MACH-to-target pairs are checked against its
`AMDGPU_MACH_LIST`.

A component is joined to a file by its occurrence paths. Nested components
are walked (CycloneDX components nest).
"""
import collections
import json
import re
import sys

C = collections.Counter


def walk(cs, depth=0):
    for c in cs:
        yield c, depth
        yield from walk(c.get("components", []), depth + 1)


def category(v):
    if v.get("device"):
        return "device-elf"
    if v.get("embedded"):
        return "host-embedding"
    return v["kind"]


def main():
    census = json.load(open(sys.argv[1]))
    files = census["files"]
    cdx = json.load(open(sys.argv[2]))

    print("## (a) Kinds\n")
    print(dict(sorted(C(category(v) for v in files.values()).items())))

    dev = {k: v for k, v in files.items() if v.get("device")}
    print("\n## (a) Device ELF\n")
    print("e_machine:", dict(C(v["e_machine"] for v in dev.values())))
    print("e_type:", dict(C(v["e_type"] for v in dev.values())))
    print("EI_ABIVERSION:", dict(C(v.get("abi_version") for v in dev.values())))
    print("feature bits (e_flags & 0xf00):", dict(C(hex(v["e_flags"] & 0xF00) for v in dev.values())))
    print("generic version (e_flags >> 24):", dict(C(v["e_flags"] >> 24 for v in dev.values())))
    print("target strings per file:", dict(C(len(v.get("targets", [])) for v in dev.values())))
    print("by extension:", dict(C(k.rsplit(".", 1)[-1] for k in dev)))
    print("by directory:", C("/".join(k.split("/")[:2]) for k in dev).most_common(10))

    if len(sys.argv) > 3:
        src = open(sys.argv[3]).read()
        rows = re.findall(r'X\((0x[0-9a-fA-F]+),\s*(EF_AMDGPU_MACH_[A-Z0-9_]+),\s*"([^"]*)"\)', src)
        table = {int(v, 16): s for v, _, s in rows}
        pairs = [(int(k), t) for k, v in census["mach_to_target"].items() for t in v]
        agree = [p for p in pairs if table.get(p[0]) == p[1]]
        print(f"\nLLVM AMDGPU_MACH_LIST: {len(rows)} rows; observed pairs {len(pairs)}, agreeing {len(agree)}")
        print("not in the current list:", [(hex(m), t) for m, t in pairs if table.get(m) != t])

    print("\n## (b) Offload bundles\n")
    b = {k: v for k, v in files.items() if v["kind"] == "offload-bundle"}
    print("uncompressed:", len(b), "by extension:", dict(C(k.rsplit(".", 1)[-1] for k in b)))
    print("entries per bundle:", sorted(C(len((v.get("bundle") or {}).get("entries", [])) for v in b.values()).items()))
    print("entry triple prefixes:", C(e["triple"].split("--")[0] for v in b.values() for e in (v.get("bundle") or {}).get("entries", [])).most_common())
    cb = {k: v for k, v in files.items() if v["kind"] == "offload-bundle-compressed"}
    print("compressed:", len(cb), "header (version, method):", dict(C((v["compressed"]["version"], v["compressed"]["method"]) for v in cb.values() if v.get("compressed"))))
    print("compressed by directory:", dict(C("/".join(k.split("/")[:2]) for k in cb)))

    print("\n## (a, d) LLVM bitcode\n")
    bc = {k: v for k, v in files.items() if v["kind"].startswith("bitcode")}
    print("files:", len(bc), "kinds:", dict(C(v["kind"] for v in bc.values())))
    print("llvm-bcanalyzer triple:", dict(C(v.get("bcanalyzer_triple") for v in bc.values())))
    print("llvm-dis triple:", dict(C(v.get("llvm_dis_triple") for v in bc.values())))
    print("plain-byte amdgcn triple seen:", dict(C(bool(v.get("triples_seen")) for v in bc.values())))

    print("\n## (c) Host ELF embedding device code\n")
    e = {k: v for k, v in files.items() if v.get("embedded")}
    secs = [s for v in e.values() for s in v["embedded"]]
    print("hosts:", len(e), "e_type:", dict(C(v["e_type"] for v in e.values())))
    print("sections:", dict(C(s["section"] for s in secs)), "per host:", dict(C(len(v["embedded"]) for v in e.values())))
    print("form:", dict(C("bundle" if s["bundle"] else "compressed v%d m%d" % (s["compressed"]["version"], s["compressed"]["method"]) if s["compressed"] else "neither" for s in secs)))
    print("device entries per uncompressed section:", sorted(C(sum(1 for x in s["bundle"]["entries"] if not x["triple"].startswith("host")) for s in secs if s["bundle"]).items()))
    sz = sorted(s["size"] for s in secs)
    print(f"section bytes: total {sum(sz)}, min {sz[0]}, median {sz[len(sz) // 2]}, max {sz[-1]}")

    print("\n## (e) CTestTestfile.cmake references to device code\n")
    refs = census.get("ctest_refs", {})
    print("files:", len(refs), "naming device code:", {k: len(v) for k, v in refs.items() if v})

    print("\n## (d) Emitted today\n")
    by_path = {}
    for c, depth in walk(cdx["components"]):
        for o in c.get("evidence", {}).get("occurrences", []):
            by_path.setdefault(o.get("location", "").lstrip("./"), []).append((c, depth))
    rows = C()
    for k, v in files.items():
        cat = category(v)
        if cat in ("elf", "other"):
            continue
        hits = by_path.get(k.lstrip("./"), [])
        c0 = hits[0][0] if hits else {}
        props = {p["name"]: p["value"] for p in c0.get("properties", [])}
        rows[(cat, "present" if hits else "absent", c0.get("type", "-"), props.get("waybill:linkage-kind", "-"), c0.get("scope", "-"))] += 1
    print("(category, present, type, linkage-kind, scope): count")
    for k, n in sorted(rows.items()):
        print(f"  {k}: {n}")


if __name__ == "__main__":
    main()
