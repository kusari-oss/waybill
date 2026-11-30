"""Spec 1672 FR-001 (document side): relationship types of every SPDX 2.3 and
SPDX 3 edge into a bootstrap boot library (C218 ghc-binary-*, taken from the
CycloneDX golden). Run: python3 -I -B <this> <target-dir>..."""
import collections, json, sys
for d in sys.argv[1:]:
    cdx = json.load(open(f"{d}/cdx.json"))
    stack, boot = list(cdx["components"]), set()
    while stack:
        c = stack.pop(); stack.extend(c.get("components", []))
        if any(p["name"] == "waybill:boot-library-compiler" and p["value"].startswith("ghc-binary-") for p in c.get("properties", [])):
            boot.add(c["purl"])
    s = json.load(open(f"{d}/spdx-2.3.json"))
    ids = {p["SPDXID"]: next((r["referenceLocator"] for r in p.get("externalRefs", []) if r["referenceType"] == "purl"), None) for p in s["packages"]}
    t23 = collections.Counter()
    for r in s["relationships"]:
        a, b = ids.get(r["spdxElementId"]), ids.get(r["relatedSpdxElement"])
        ty = r["relationshipType"]
        if ty == "DEPENDS_ON" and b in boot: t23[ty] += 1
        if ty.endswith("_OF") and ty != "BUILD_TOOL_OF" and a in boot: t23[ty] += 1
    g = json.load(open(f"{d}/spdx-3.json"))["@graph"]
    iri = {e["spdxId"]: e.get("software_packageUrl") for e in g if "spdxId" in e}
    t3 = collections.Counter((e["relationshipType"], e.get("scope")) for e in g for t in e.get("to", []) if iri.get(t) in boot and e.get("relationshipType") == "dependsOn")
    print(d.split("/")[-1], "spdx23:", dict(t23), "spdx3:", {f"{k[0]}/{k[1]}": v for k, v in t3.items()})
