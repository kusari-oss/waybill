import json, sys, pathlib, collections
from jsonschema.validators import validator_for
from referencing import Registry, Resource
schema_dir = pathlib.Path(sys.argv[1]); main = sys.argv[2]; as_version = sys.argv[3]; files = [pathlib.Path(l.strip()) for l in open(sys.argv[4]) if l.strip()]
def res(p): return Resource.from_contents(json.loads(p.read_text()))
reg = Registry()
for f in schema_dir.glob("*.json"):
    r = res(f); reg = reg.with_resource(f.name, r)
    sid = json.loads(f.read_text()).get("$id")
    if sid: reg = reg.with_resource(sid, r)
schema = json.loads((schema_dir/main).read_text())
V = validator_for(schema); v = V(schema, registry=reg)
bad = collections.Counter(); nbad = 0; n = 0; examples = {}
for f in files:
    try: doc = json.loads(f.read_text())
    except Exception: continue
    if doc.get("bomFormat") != "CycloneDX": continue
    n += 1
    doc["specVersion"] = as_version
    if isinstance(doc.get("serialNumber"), str) and not doc["serialNumber"].startswith("urn:uuid:"):
        doc["serialNumber"] = "urn:uuid:00000000-0000-4000-8000-000000000000"
    errs = list(v.iter_errors(doc))
    if errs:
        nbad += 1
        for e in errs:
            key = (e.validator, "/".join(str(x) for x in e.absolute_schema_path)[-90:])
            bad[key] += 1; examples.setdefault(key, (str(f).split("tests/fixtures/")[-1], "/".join(str(x) for x in e.absolute_path)[:80], e.message[:160]))
print(f"{main} as {as_version}: {n} documents, {nbad} invalid")
for k, c in bad.most_common(20):
    print(f"  {c:5d} {k[0]} at {k[1]}\n        e.g. {examples[k]}")
