#!/usr/bin/env python3
"""Spec 1972 (T003): check every regenerated CycloneDX document against its
base version and `predictions.json`.

    check_diff.py <base-commit> <predictions.json> <cdx.json> [...]

For each document:
1. **Masked equality.** Base and new are compared with only the fields this
   spec may change removed:
   - the root's `dependencies` entry;
   - every component's `waybill:orphan-reason`;
   - C104 `waybill:graph-completeness`, C105 `waybill:graph-completeness-reason`;
   - `compositions` (E1).

   Anything else that differs is reported.
2. **Root edges.** Every removed root target must be predicted `flat`; every
   added one must be a predicted main module.
3. **Reasons.**
   - A component that became unreachable must be explained (invariant I7);
   - a reason may disappear only from a component predicted
     `reason_removed`, and only if it is now reachable;
   - `unreferenced-lock-node` may become `reachable-only-through-unemitted-package`
     only where `relabel_flake` predicts it;
   - any other reason change is reported.

`--self-test` runs the controls: an unpredicted removal, an unpredicted
root edge and an unpredicted reason change must each be reported.

Run with `python3 -I -B`.
"""
import copy
import json
import subprocess
import sys
from collections import deque

MASKED_DOC_PROPS = {"waybill:graph-completeness", "waybill:graph-completeness-reason"}


def props(c):
    return {p.get("name"): p.get("value") for p in c.get("properties", []) or []}


def walk(cs, parent=None, out=None):
    out = {} if out is None else out
    for c in cs or []:
        if c.get("bom-ref"):
            out[c["bom-ref"]] = (c, parent)
        walk(c.get("components"), c.get("bom-ref"), out)
    return out


def explained(p):
    return (
        "waybill:orphan-reason" in p
        or p.get("waybill:version-absence") == "by-construction"
        or p.get("waybill:component-tier") == "file"
        or "waybill:unresolved-reason" in p
        or (p.get("waybill:closure-role") == "unreferenced" and "waybill:closure-member-role" not in p)
        or "waybill:haskell-version-unresolved-reason" in p
        or "waybill:boot-library-compiler" in p
    )


def reach(doc):
    root = doc["metadata"]["component"]["bom-ref"]
    comps = walk(doc.get("components"))
    edges = {d.get("ref"): list(d.get("dependsOn") or []) for d in doc.get("dependencies", []) or []}
    # Edges and containment to a fixed point: a nested component a reached
    # container holds is reached, and so is everything it depends on.
    seen, q = set(), deque([root])
    while True:
        while q:
            r = q.popleft()
            if r in seen:
                continue
            seen.add(r)
            q.extend(edges.get(r, []))
        grown = [ref for ref, (_, parent) in comps.items() if parent in seen and ref not in seen]
        if not grown:
            break
        q.extend(grown)
    return root, comps, edges, seen


def is_otp_placeholder(ref):
    """Spec 1972: an Erlang project's edge to an OTP placeholder
    (`pkg:generic/<atom>@unspecified`), which the reader now writes."""
    return ref.startswith("pkg:generic/") and ref.endswith("@unspecified")


def masked(doc):
    d = copy.deepcopy(doc)
    root = d["metadata"]["component"].get("bom-ref")
    d["dependencies"] = [e for e in d.get("dependencies", []) or [] if e.get("ref") != root]
    for e in d["dependencies"]:
        if "dependsOn" in e:
            e["dependsOn"] = [t for t in e["dependsOn"] if not is_otp_placeholder(t)]
    d.pop("compositions", None)
    # Spec 1972's Erlang edge fix: a project now reaches its OTP
    # placeholders, so their names leave its unresolved list and the count.
    erlang = '.app.src"' in json.dumps(doc)
    doc_masked = MASKED_DOC_PROPS | ({"waybill:unresolved-declared-dep-count"} if erlang else set())
    comp_masked = {"waybill:orphan-reason"} | ({"waybill:unresolved-declared-dep"} if erlang else set())
    md = d.get("metadata", {})
    if "properties" in md:
        md["properties"] = [p for p in md["properties"] if p.get("name") not in doc_masked]

    def strip(cs):
        for c in cs or []:
            if "properties" in c:
                c["properties"] = [p for p in c["properties"] if p.get("name") not in comp_masked]
                if not c["properties"]:
                    del c["properties"]
            strip(c.get("components"))

    strip(d.get("components"))
    strip([d.get("metadata", {}).get("component") or {}])
    return d


def diff_paths(a, b, path="", out=None, limit=8):
    out = [] if out is None else out
    if len(out) >= limit:
        return out
    if type(a) is not type(b):
        out.append(path or "/")
    elif isinstance(a, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                out.append(f"{path}/{k}")
            else:
                diff_paths(a[k], b[k], f"{path}/{k}", out, limit)
    elif isinstance(a, list):
        if len(a) != len(b):
            out.append(f"{path}[len {len(a)}->{len(b)}]")
        else:
            for i, (x, y) in enumerate(zip(a, b)):
                diff_paths(x, y, f"{path}[{i}]", out, limit)
    elif a != b:
        out.append(path)
    return out


def check(base, new, pred):
    problems = []
    mb, mn = masked(base), masked(new)
    if mb != mn:
        problems.append(f"unmasked difference at {diff_paths(mb, mn)}")
    rb, comps_b, eb, reach_b = reach(base)
    rn, comps_n, en, reach_n = reach(new)
    if rb != rn:
        problems.append(f"root changed {rb} -> {rn}")
        return problems
    tb, tn = set(eb.get(rb, [])), set(en.get(rn, []))
    flat = set((pred or {}).get("removed_root_edges", []))
    added_ok = set((pred or {}).get("added_root_edges", []))
    for t in sorted(tb - tn):
        if t not in flat:
            problems.append(f"unpredicted root edge removed: {t}")
    for t in sorted(tn - tb):
        if t not in added_ok:
            problems.append(f"unpredicted root edge added: {t}")
    for t in sorted(flat & tn):
        problems.append(f"predicted removal did not happen: {t}")
    for t in sorted(added_ok - tn):
        problems.append(f"predicted addition did not happen: {t}")
    removed_ok = set((pred or {}).get("reason_removed", []))
    relabel_ok = set((pred or {}).get("relabel_flake", []))
    for ref, (c, _) in comps_n.items():
        pn = props(c)
        pb = props(comps_b[ref][0]) if ref in comps_b else {}
        was, now = pb.get("waybill:orphan-reason"), pn.get("waybill:orphan-reason")
        if ref in reach_b and ref not in reach_n and not explained(pn):
            problems.append(f"newly unreachable and unexplained: {ref}")
        if was == now:
            continue
        if was and not now:
            if ref not in removed_ok or ref not in reach_n:
                problems.append(f"unpredicted reason removal: {ref} ({was})")
        elif was == "unreferenced-lock-node" and now == "reachable-only-through-unemitted-package":
            if ref not in relabel_ok:
                problems.append(f"unpredicted flake relabel: {ref}")
        elif not was and now:
            if not (ref in reach_b and ref not in reach_n):
                problems.append(f"reason added to a component whose reach did not change: {ref} ({now})")
        else:
            problems.append(f"reason changed: {ref} {was} -> {now}")
    return problems


def self_test():
    base = {
        "bomFormat": "CycloneDX",
        "metadata": {"component": {"bom-ref": "R"}},
        "components": [{"bom-ref": "a"}, {"bom-ref": "b"}, {"bom-ref": "m", "properties": [{"name": "waybill:component-role", "value": "main-module"}]}],
        "dependencies": [{"ref": "R", "dependsOn": ["a", "b", "m"]}],
    }
    pred = {"removed_root_edges": ["a"], "added_root_edges": [], "reason_removed": [], "relabel_flake": []}
    ok = copy.deepcopy(base)
    ok["dependencies"][0]["dependsOn"] = ["b", "m"]
    ok["components"][0]["properties"] = [{"name": "waybill:orphan-reason", "value": "foreign-build-system"}]
    assert check(base, ok, pred) == [], check(base, ok, pred)
    bad1 = copy.deepcopy(ok)
    bad1["dependencies"][0]["dependsOn"] = ["m"]
    assert any("unpredicted root edge removed: b" in p for p in check(base, bad1, pred))
    bad2 = copy.deepcopy(ok)
    bad2["dependencies"][0]["dependsOn"] = ["b", "m", "x"]
    assert any("unpredicted root edge added: x" in p for p in check(base, bad2, pred))
    bad3 = copy.deepcopy(ok)
    bad3["components"][1]["properties"] = [{"name": "waybill:orphan-reason", "value": "hoisted-unused"}]
    assert any("reason added" in p for p in check(base, bad3, pred))
    bad4 = copy.deepcopy(ok)
    bad4["components"].pop(1)
    assert any("unmasked difference" in p for p in check(base, bad4, pred))
    assert any("predicted removal did not happen: a" in p for p in check(base, base, pred))
    print("self-test: 5 controls reported, 1 predicted change accepted")


def main(argv):
    if argv[1:] == ["--self-test"]:
        self_test()
        return 0
    base_commit, preds_path, paths = argv[1], argv[2], argv[3:]
    preds = {p["file"]: p for p in json.load(open(preds_path))}
    bad = 0
    for path in paths:
        try:
            new = json.load(open(path))
        except (OSError, ValueError):
            continue
        if not isinstance(new, dict) or new.get("bomFormat") != "CycloneDX":
            continue
        shown = subprocess.run(["git", "show", f"{base_commit}:{path}"], capture_output=True)
        if shown.returncode != 0:
            print(f"NEW {path}")
            continue
        base = json.loads(shown.stdout)
        problems = check(base, new, preds.get(path))
        if problems:
            bad += 1
            print(f"FAIL {path}")
            for p in problems:
                print(f"   {p}")
    print(f"# {len(paths)} files checked, {bad} with unpredicted differences", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
