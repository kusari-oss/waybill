"""Spec 1713 T023: the SDK after-run against attribution_predicted.txt and the
base scan.

Usage: python3 -I -B sdk_check.py <sdk root> <base dir> <after dir> <predicted.txt>
Each dir holds waybill.{cdx,spdx,spdx3}.json.
"""
import copy, json, os, sys, urllib.parse

sdk, base, after, predicted = sys.argv[1:5]
load = lambda d, f: json.load(open(f"{d}/waybill.{f}.json"))

def walk(doc):
    out = []
    def rec(cs):
        for c in cs or []:
            out.append(c); rec(c.get("components"))
    rec(doc.get("components"))
    return out

P = lambda c: {p["name"]: p["value"] for p in c.get("properties", [])}

print("## Sizes (bytes)")
for f in ("cdx", "spdx", "spdx3"):
    a, b = os.path.getsize(f"{base}/waybill.{f}.json"), os.path.getsize(f"{after}/waybill.{f}.json")
    print(f"{f}: base {a:,}  after {b:,}  ({(b - a) / a:+.2%}, {b - a:+,} bytes)")

pred = {}
for line in open(predicted):
    if line.startswith("directories"):
        continue
    d, status, _ = line.rstrip("\n").split("\t")
    pred[d] = status.split()[1] if status.startswith("ATTACH") else status.split()[0]

ac = load(after, "cdx")
comps = walk(ac)
got = {}
entries = 0; forms = {"text": 0, "id": 0}; text_mismatch = 0
for c in comps:
    lf = P(c).get("waybill:licence-files")
    declared = [l["license"] for l in c.get("licenses", []) if "license" in l and l["license"].get("acknowledgement") == "declared" and l["license"].get("url")]
    for l in declared:
        entries += 1
        path = urllib.parse.unquote(l["url"])
        d = path.rsplit("/", 1)[0]
        got.setdefault(d, set()).add(c["purl"])
        if "text" in l:
            forms["text"] += 1
            with open(os.path.join(sdk, path), "rb") as fh:
                text_mismatch += fh.read().decode("utf-8").lstrip("\ufeff") != l["text"]["content"]
        else:
            forms["id"] += 1
print(f"\n## Attachments\ncomponents with a licence-file licence {sum(1 for c in comps if any('url' in (l.get('license') or {}) for l in c.get('licenses', [])))}")
print(f"licence entries {entries} {forms}; carried texts differing from their file {text_mismatch}")
ok = bad = 0
for d, p in sorted(pred.items()):
    want = p if p.startswith("pkg:") else None
    have = sorted(got.get(d, []))
    if (want and have == [want]) or (not want and not have):
        ok += 1
    else:
        bad += 1; print("MISMATCH", d, "predicted", p, "got", have)
extra = sorted(set(got) - set(pred))
print(f"directories matching prediction {ok}, mismatching {bad}, attached but not predicted {extra}")

cov = next((json.loads(p["value"]) for p in ac["metadata"].get("properties", []) if p["name"] == "waybill:licence-coverage"), None)
reasons = {}
for u in cov["unattributed"]:
    reasons[u["reason"]] = reasons.get(u["reason"], 0) + 1
print(f"\n## C264\nattached {cov['attached']}; unattributed {len(cov['unattributed'])} {reasons}; homebrew {cov.get('homebrew')}")

print("\n## Root")
mc = ac["metadata"]["component"]
print("root", mc.get("purl"), "refs", mc.get("externalReferences"))
print("heuristic", [p["value"] for p in ac["metadata"].get("properties", []) if p["name"] == "waybill:root-selection-heuristic"])
print("rocm depends", [d["dependsOn"] for d in ac.get("dependencies", []) if d["ref"] == mc.get("bom-ref")])

print("\n## No other component changed (CycloneDX)")
bc = load(base, "cdx")
def strip(c):
    c = copy.deepcopy(c)
    c.pop("components", None)
    if "licenses" in c:
        c["licenses"] = [l for l in c["licenses"] if not ("license" in l and l["license"].get("url"))]
        if not c["licenses"]:
            del c["licenses"]
    if "properties" in c:
        c["properties"] = [p for p in c["properties"] if p["name"] != "waybill:licence-files"]
    return c
before = {c["bom-ref"]: strip(c) for c in walk(bc)}
now = {c["bom-ref"]: strip(c) for c in walk(ac)}
added = sorted(set(now) - set(before)); removed = sorted(set(before) - set(now))
changed = sorted(k for k in set(now) & set(before) if now[k] != before[k])
print(f"components before {len(before)} after {len(now)}; added {added}; removed {removed}; changed {len(changed)} {changed[:5]}")

# What changed, by field (a property by name), counted over components.
def fields(c):
    out = {k: json.dumps(v, sort_keys=True) for k, v in c.items() if k != "properties"}
    for p in c.get("properties", []):
        out["property " + p["name"]] = out.get("property " + p["name"], "") + p["value"]
    return out
by_field = {}
for k in changed:
    b, n = fields(before[k]), fields(now[k])
    for f in sorted(set(b) | set(n)):
        if b.get(f) != n.get(f):
            by_field.setdefault(f, []).append(k)
for f, ks in sorted(by_field.items()):
    print(f"  {f}: {len(ks)}", ks[:3] if len(ks) <= 8 else "")
orphan = {}
for k in by_field.get("property waybill:orphan-reason", []):
    v = fields(now[k]).get("property waybill:orphan-reason", "(removed)")
    orphan[v] = orphan.get(v, 0) + 1
print("  orphan reasons now, on those:", orphan)
