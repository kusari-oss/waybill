"""corpus.py <golden-root> <out.tsv>: case-only-differing PURL name pairs per target (CDX), with edge counts into each."""
import json, os, sys, re, collections
root, out = sys.argv[1], sys.argv[2]
rows = []
for t in sorted(os.listdir(root)):
    f = os.path.join(root, t, "cdx.json")
    if not os.path.exists(f): continue
    doc = json.load(open(f))
    refs = {}
    def walk(cs):
        for c in cs:
            if "purl" in c: refs[c["bom-ref"]] = c["purl"]
            walk(c.get("components", []))
    walk(doc.get("components", []))
    m = doc["metadata"].get("component")
    if m and "purl" in m: refs[m["bom-ref"]] = m["purl"]
    indeg = collections.Counter(refs.get(d, d) for x in doc.get("dependencies", []) for d in x.get("dependsOn", []))
    groups = collections.defaultdict(set)
    for p in refs.values():
        base = re.split(r"[@?#]", p, 1)[0]
        head, _, name = base.rpartition("/")
        groups[(head, name.lower())].add(base)
    for (head, _), names in sorted(groups.items()):
        if len(names) > 1:
            for n in sorted(names):
                full = [p for p in refs.values() if re.split(r"[@?#]", p, 1)[0] == n]
                rows.append(f"{t}\t{n}\t{len(full)}\t{sum(indeg[p] for p in full)}")
open(out, "w").write("target\tname\tcomponents\tin_edges\n" + "\n".join(rows) + ("\n" if rows else ""))
print(len(rows), "rows")
