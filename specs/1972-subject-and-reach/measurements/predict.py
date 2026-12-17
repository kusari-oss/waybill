#!/usr/bin/env python3
"""Spec 1972 (T002): predict, from the committed CycloneDX documents before
any source change, how each one's root edges, reachability and orphan
reasons change.

    predict.py <out.json> --trace flat_gate_open_roots.txt <cdx.json> [...]

The new rule (research R4): the root reaches its own relationships, every
main module, its anchors and lockfile-resolve components; the graph-tops
too only when the scan has no main module (or is an image, of which no
committed document holds a main module). Main modules are components with
`waybill:component-role = main-module`, or `waybill:demoted-from-main-module`
under a named root.

A document's edges do not say which root edges were synthesized, so a root
target is classified by shape:
- `main-module`: one of the main modules;
- `anchor-like`: carries a marker of spec 1537's anchors (git submodule,
  requirements at the scan root, CMake declaration, workspace root,
  supplement) or is a lockfile-resolve component: kept;
- `flat`: a graph-top (no other component depends on it) that is neither:
  removed, when the base gate was open.

The base gate was open when the root is not a main module and no main
module was demoted (an unnamed placeholder or coordinate root). For a
main-module root the document cannot tell its own dependencies from flat
edges, so the trace decides: `flat_gate_open_roots.txt` lists every root
whose gate was open in some scan of the base suite (`flat_trace.patch`).

Control: the base reachable set computed here must agree with the base
document's own explanations (invariant I7): `reason_mismatch` lists every
reachable component carrying a reason (FR-013's population) and every
unreachable one I7 would call unexplained.

Run with `python3 -I -B`.
"""
import json
import sys
from collections import deque

FILE_TIER = ("waybill:component-tier", "file")


def props(c):
    return {p.get("name"): p.get("value") for p in c.get("properties", []) or []}


def walk(cs, parent=None, out=None):
    out = {} if out is None else out
    for c in cs or []:
        ref = c.get("bom-ref")
        if ref:
            out[ref] = (c, parent)
        walk(c.get("components"), ref, out)
    return out


def is_main(p):
    return p.get("waybill:component-role") == "main-module" or p.get("waybill:demoted-from-main-module") == "true"


def explained(p):
    """Invariant I7's `is_explained` (corpus_harness_195/invariants/checks/orphan_explained.rs)."""
    return (
        "waybill:orphan-reason" in p
        or p.get("waybill:version-absence") == "by-construction"
        or p.get("waybill:component-tier") == "file"
        or "waybill:unresolved-reason" in p
        or (p.get("waybill:closure-role") == "unreferenced" and "waybill:closure-member-role" not in p)
        or "waybill:haskell-version-unresolved-reason" in p
        or "waybill:boot-library-compiler" in p
    )


def installed(c, p):
    """root_edges::is_installed_package: the root reaches these whatever
    the gate (spec 1972, plan-session clarification)."""
    purl = c.get("purl") or ""
    if p.get("waybill:evidence-kind") in ("rpmdb-sqlite", "alpm-local-db", "opkg-status-db",
                                          "brew-install-receipt", "brew-cask-metadata"):
        return True
    return (purl.startswith("pkg:deb/") or purl.startswith("pkg:apk/")) and p.get("waybill:sbom-tier") == "deployed"


def anchor_like(c, p):
    if installed(c, p):
        return "installed"
    mech = p.get("waybill:source-mechanism") or ""
    files = p.get("waybill:source-files") or ""
    if p.get("waybill:component-kind") == "lockfile-resolve":
        return "resolve"
    if mech == "git-submodule":
        return "git-submodule"
    if mech.startswith("cmake") or "cmake" in mech:
        return "cmake:" + mech
    if p.get("waybill:component-role") == "workspace-root":
        return "workspace-root"
    if any(k.startswith("waybill:supplement") for k in p):
        return "supplement"
    if (c.get("purl") or "").startswith("pkg:pypi/") and '"requirements.txt"' in files:
        return "root-requirements"
    return None


def reach(root, edges, comps):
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
    return seen


def predict(path):
    doc = json.load(open(path))
    if not isinstance(doc, dict) or doc.get("bomFormat") != "CycloneDX":
        return None
    mc = doc.get("metadata", {}).get("component") or {}
    root = mc.get("bom-ref")
    if not root:
        return None
    comps = walk(doc.get("components"))
    edges = {d.get("ref"): list(d.get("dependsOn") or []) for d in doc.get("dependencies", []) or []}
    T = edges.get(root, [])
    pr = {ref: props(c) for ref, (c, _) in comps.items()}
    main = {ref for ref in comps if is_main(pr[ref])}
    named = any(p.get("waybill:demoted-from-main-module") == "true" for p in pr.values())
    subject_mm = props(mc).get("waybill:component-role") == "main-module"
    has_project = bool(main) or subject_mm
    incoming = set()
    for ref, ts in edges.items():
        if ref != root:
            incoming.update(ts)
    tops = {ref for ref, (_, parent) in comps.items() if parent is None and ref not in incoming}

    base_reach = reach(root, edges, comps)
    mismatch = []
    for ref, (c, _) in comps.items():
        p = pr[ref]
        if p.get(FILE_TIER[0]) == FILE_TIER[1]:
            continue
        has_reason = "waybill:orphan-reason" in p
        if ref in base_reach and has_reason:
            mismatch.append({"ref": ref, "reachable": True, "reason": p.get("waybill:orphan-reason")})
        elif ref not in base_reach and not explained(p):
            mismatch.append({"ref": ref, "reachable": ref in base_reach, "reason": p.get("waybill:orphan-reason")})

    kind, gate_open, classes = "unchanged", False, {}
    if not has_project:
        kind = "no-project"
    elif named:
        kind = "named"
    else:
        nonmain_tops = tops - main - {root}
        if subject_mm:
            # The trace (flat_trace.patch) is the ground truth for a
            # main-module root: its gate was open exactly when it was logged.
            gate_open = root in OPEN_ROOTS
            kind = "promoted-open" if gate_open else "promoted-closed"
        else:
            gate_open = True
            kind = "placeholder-open"
    removed, added = [], []
    if has_project and not named:
        for t in T:
            if t in main:
                classes[t] = "main-module"
            elif t in comps and anchor_like(comps[t][0], pr[t]):
                classes[t] = "anchor-like:" + anchor_like(comps[t][0], pr[t])
            elif t in tops and gate_open:
                classes[t] = "flat"
                removed.append(t)
            else:
                classes[t] = "own"
        added = sorted(m for m in main if m != root and m not in T)
    new_edges = dict(edges)
    new_edges[root] = [t for t in T if t not in removed] + added
    new_reach = reach(root, new_edges, comps)

    def nonfile(refs):
        return sorted(r for r in refs if r in comps and pr[r].get(FILE_TIER[0]) != FILE_TIER[1])

    newly_unreachable = nonfile(base_reach - new_reach)
    newly_reachable = nonfile(new_reach - base_reach)
    reason_removed = nonfile(r for r in new_reach if "waybill:orphan-reason" in pr.get(r, {}))
    relabel_flake = sorted(
        r for r in comps
        if r not in new_reach and pr[r].get("waybill:orphan-reason") == "unreferenced-lock-node"
    )
    return {
        "file": path,
        "kind": kind,
        "root": root,
        "classes": classes,
        "removed_root_edges": sorted(removed),
        "added_root_edges": added,
        "newly_unreachable": newly_unreachable,
        "newly_reachable": newly_reachable,
        "reason_removed": reason_removed,
        "relabel_flake": relabel_flake,
        "reason_mismatch": mismatch,
    }


OPEN_ROOTS = set()


def main(out, paths):
    if paths and paths[0] == "--trace":
        OPEN_ROOTS.update(l.strip() for l in open(paths[1]) if l.strip())
        paths = paths[2:]
    preds, skipped = [], 0
    for p in paths:
        try:
            r = predict(p)
        except (ValueError, AttributeError, TypeError, KeyError):
            skipped += 1
            continue
        if r:
            preds.append(r)
    json.dump(preds, open(out, "w"), indent=1, sort_keys=True)
    kinds = {}
    for r in preds:
        kinds[r["kind"]] = kinds.get(r["kind"], 0) + 1
    changing = [r for r in preds if r["removed_root_edges"] or r["added_root_edges"] or r["reason_removed"] or r["relabel_flake"]]
    print(f"# {len(paths)} files, {skipped} unreadable, {len(preds)} CycloneDX documents", file=sys.stderr)
    print(f"# kinds: {kinds}", file=sys.stderr)
    print(f"# predicted to change: {len(changing)}", file=sys.stderr)
    print(f"# base reachability disagrees with base reasons in {sum(1 for r in preds if r['reason_mismatch'])} documents", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
