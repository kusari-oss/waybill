import json, sys, re
def walk(v):
    if isinstance(v, dict):
        return {k: walk(x) for k, x in v.items() if k not in ("serialNumber","timestamp","created","supplier","suppliedBy","spdxId","@id","documentNamespace","SPDXID","spdxElementId","relatedSpdxElement")}
    if isinstance(v, list):
        out=[walk(x) for x in v]
        # drop SPDX 3 Organization agents and SPDX 2.3 supplier-derived nothing else
        out=[x for x in out if not (isinstance(x, dict) and x.get("type")=="Organization")]
        return sorted(out, key=lambda x: json.dumps(x, sort_keys=True))
    return v
print(json.dumps(walk(json.load(open(sys.argv[1]))), sort_keys=True))
