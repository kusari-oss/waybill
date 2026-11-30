"""Spec 1672: the artifact-field path from a closure's root to a derivation.

Same rule as waybill's reachability walk (`closure/walk.rs`): from the root,
follow only the store paths listed in buildInputs, propagatedBuildInputs,
depsHostHost, depsTargetTarget and depsTargetTargetPropagated, each resolved
to the derivation producing it. Reads the closure only. Run with `python3 -I -B`.

    artifact-path.py <drv.json> <pname> [<root drv basename>]
"""
import importlib.util, os, sys
from collections import deque

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ob", os.path.join(here, "os-string-builds.py"))
ob = importlib.util.module_from_spec(spec); spec.loader.exec_module(ob)

FIELDS = ["buildInputs", "propagatedBuildInputs", "depsHostHost", "depsTargetTarget", "depsTargetTargetPropagated"]

drvs = ob.load_drvs(sys.argv[1])
target = sys.argv[2]
producer = {o: k for k, d in drvs.items() for o in ob.outs(d)}
referenced = {i for d in drvs.values() for i in ob.input_drvs(d)}
roots = [sys.argv[3]] if len(sys.argv) > 3 else sorted(k for k in drvs if k not in referenced)
for root in roots:
    prev = {root: None}
    q = deque([root])
    while q:
        k = q.popleft()
        for f in FIELDS:
            for p in ob.field_paths(drvs[k], f):
                n = producer.get(ob.basename(p))
                if n and n not in prev:
                    prev[n] = (k, f)
                    q.append(n)
    hits = sorted(k for k in prev if (drvs[k].get("env") or {}).get("pname") == target)
    print(f"root {root}: reached {len(prev)}; {target} reached: {len(hits)}")
    for h in hits:
        chain, k = [], h
        while prev[k]:
            parent, f = prev[k]
            e = drvs[k].get("env") or {}
            chain.append(f"{e.get('pname')}@{e.get('version')} [{ob.compiler(drvs[k])}] via {f}")
            k = parent
        print("  " + "  <-  ".join(chain) + f"  <-  {root}")
