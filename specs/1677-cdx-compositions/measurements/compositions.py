#!/usr/bin/env python3
"""Spec 1677 (#1765, #1766), US1: CycloneDX compositions against what the document knows.

Run as `python3 -I -B compositions.py CORPUS_DIR [TARGET_DIR ...]`.
Standard library only; no network. CORPUS_DIR holds `<target>/{cdx,spdx-2.3,spdx-3}.json`
(the committed goldens); each TARGET_DIR is one more such directory (a fixture scan).

Everything read from a document is **waybill output** and is labelled so.

Per document and per group (PURL type; file-tier components apart) it reports:
  - components, project components (root, `main-module` role, demoted main modules);
  - every `compositions[]` record covering the group, and members in no record;
  - the graph-completeness reason codes naming the group, and for
    `transitive-edges-unresolvable` whether a design-tier component without a
    same-package source/deployed/build twin is behind it (D1) or only analyzed (D5);
  - versionless non-design components (spec FR-004's conditional case);
  - the SPDX 2.3 and SPDX 3 E1 `complete_ecosystems`;
  - research R3/R4's PREDICTED `assemblies` aggregate and `dependencies` claim,
    and the predicted E1 list, beside what is emitted.

The prediction is computed from the document alone. Inventory evidence for the nine
ecosystems covered today is approximated as "emitted as covered today AND a
non-project component of the tier that ecosystem's rule names exists"; the code's
rule reads `db_entries` (`source_path` for deb/apk), which a document does not carry.
"""

import datetime
import hashlib
import json
import os
import re
import sys

NINE = {"deb", "apk", "pypi", "npm", "golang", "cargo", "gem", "maven", "rpm"}
# scan_fs/mod.rs:776-849, by tier; deb/apk/rpm accept any entry of the type.
EVIDENCE_TIERS = {
    "pypi": {"deployed", "source"}, "npm": {"deployed", "source"},
    "golang": {"analyzed", "source"}, "cargo": {"source"}, "gem": {"source"},
    "maven": {"source"}, "deb": None, "apk": None, "rpm": None,
}
DEFAULT_EVIDENCE = {"source", "deployed", "build"}
SAFE = {"source", "deployed", "build"}
RESOLVED = {"source", "deployed", "build", "analyzed"}
FILE = "file-tier"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def props(c):
    return {p.get("name"): p.get("value") for p in c.get("properties", []) or []}


def ptype(purl):
    m = re.match(r"pkg:([^/]+)/", purl or "")
    return m.group(1) if m else None


def versionless(purl):
    return (purl or "").split("@", 1)[0]


def walk(cs, parent=None):
    for c in cs or []:
        yield c, parent
        yield from walk(c.get("components"), c.get("bom-ref"))


def reason_codes(doc_props):
    """`waybill:graph-completeness-reason` → [(code, detail)]; codes joined by '; '."""
    s = doc_props.get("waybill:graph-completeness-reason") or ""
    out = []
    for part in [p for p in s.split("; ") if p]:
        code, _, detail = part.partition(": ")
        out.append((code, detail))
    return out


def named(code, detail):
    """Ecosystems a reason code names (reason_codes.rs to_reason_string)."""
    if code in ("transitive-edges-unresolvable", "multi-ecosystem-partial-root"):
        return [e for e in detail.split(", ") if e]
    if code == "manifest-unread":
        m = re.match(r"\d+ (.+?) manifest\(s\)", detail)
        return [e for e in m.group(1).split(", ")] if m else []
    if code == "project-discovery-scope":
        m = re.match(r"\d+ project\(s\) dropped from (.+)$", detail)
        return [e for e in m.group(1).split(", ")] if m else []
    if code == "go-transitive-coverage-degraded":
        return ["golang"]
    if code == "boot-library-edges-incomplete":
        return ["hackage"]
    return []


def e1(path, spdx3):
    if not os.path.exists(path):
        return None
    d = json.load(open(path))
    items = [n.get("statement", "") for n in d.get("@graph", []) if n.get("type") == "Annotation"] if spdx3 \
        else [a.get("comment", "") for a in d.get("annotations", []) or []]
    for s in items:
        if '"field":"compositions"' in s:
            return json.loads(s)["value"]["complete_ecosystems"]
    return None


def analyse(name, tdir, filtered):
    cdx_path = os.path.join(tdir, "cdx.json")
    d = json.load(open(cdx_path))
    md = d.get("metadata", {})
    root = (md.get("component") or {}).get("bom-ref")
    dprops = props(md)
    comps = []
    for c, parent in walk(d.get("components")):
        p = props(c)
        purl = c.get("purl")
        group = FILE if p.get("waybill:component-tier") == "file" else (ptype(purl) or "(no purl)")
        comps.append({
            "ref": c.get("bom-ref"), "purl": purl, "parent": parent, "group": group,
            "tier": p.get("waybill:sbom-tier"),
            "project": c.get("bom-ref") == root or p.get("waybill:component-role") == "main-module"
            or p.get("waybill:demoted-from-main-module") == "true",
            "versionless": "@" not in (purl or "@") or bool(p.get("waybill:unresolved-reason")),
        })
    by_ref = {c["ref"]: c for c in comps}

    # Reachability: BFS from the root over dependsOn, plus containment (graph_completeness add_containment_edges).
    adj = {}
    for e in d.get("dependencies", []) or []:
        adj.setdefault(e.get("ref"), []).extend(e.get("dependsOn", []) or [])
    for c in comps:
        if c["parent"]:
            adj.setdefault(c["parent"], []).append(c["ref"])
    seen, stack = set(), [root]
    while stack:
        r = stack.pop()
        if r in seen:
            continue
        seen.add(r)
        stack.extend(adj.get(r, []))

    # compositions as emitted
    records = d.get("compositions", []) or []
    in_assemblies, in_dependencies = {}, {}
    for i, rec in enumerate(records):
        for r in rec.get("assemblies", []) or []:
            in_assemblies.setdefault(r, []).append((i, rec.get("aggregate")))
        for r in rec.get("dependencies", []) or []:
            in_dependencies.setdefault(r, []).append((i, rec.get("aggregate")))
    covered_today = set()
    for rec in records:
        if rec.get("aggregate") == "complete":
            for r in rec.get("assemblies", []) or []:
                if r in by_ref:
                    covered_today.add(by_ref[r]["group"])

    codes = reason_codes(dprops)
    closure_gap = any(c in ("closure-declarations-unconsulted", "closure-contents-unread") for c, _ in codes)
    named_by = {}
    for code, detail in codes:
        for e in named(code, detail):
            named_by.setdefault(e, set()).add(code)

    # transitive-edges-unresolvable's two causes, as graph_completeness/mod.rs:670 computes them.
    safe = set()
    for c in comps:
        if c["group"] != FILE and c["tier"] in SAFE:
            safe.add((c["group"], versionless(c["purl"])))
    design_cause, analyzed_cause = set(), set()
    for c in comps:
        if c["group"] == FILE or (c["group"], versionless(c["purl"])) in safe:
            continue
        if c["tier"] == "design":
            design_cause.add(c["group"])
        elif c["tier"] == "analyzed":
            analyzed_cause.add(c["group"])

    groups = sorted({c["group"] for c in comps if c["ref"] != root})
    rows = []
    predicted_e1 = []
    for g in groups:
        members = [c for c in comps if c["group"] == g and c["ref"] != root]
        others = [c for c in members if not c["project"]]
        codes_g = sorted(named_by.get(g, set()))
        teu = "transitive-edges-unresolvable" in codes_g
        inv_degraded = (teu and g in design_cause) or "manifest-unread" in codes_g or "project-discovery-scope" in codes_g \
            or closure_gap  # decided at T006: the closure read-gap codes name no ecosystem and degrade every one
        degraded = bool(set(codes_g) & {"transitive-edges-unresolvable", "go-transitive-coverage-degraded",
                                         "manifest-unread", "project-discovery-scope", "boot-library-edges-incomplete"})
        if g == FILE:
            assemblies, deps_complete = "unknown", False
        else:
            if g in NINE:
                tiers = EVIDENCE_TIERS[g]
                evidence = g in covered_today and any(tiers is None or c["tier"] in tiers for c in others)
            else:
                evidence = any(c["tier"] in DEFAULT_EVIDENCE for c in others)
            if not inv_degraded and (not others or evidence):
                assemblies = "complete"
            elif any(c["tier"] in RESOLVED for c in others):
                assemblies = "incomplete"
            else:
                assemblies = "unknown"
            deps_complete = all(c["ref"] in seen for c in members) and not degraded and not closure_gap
        if assemblies == "complete":
            predicted_e1.append(g)
        emitted_a = sorted({a for c in members for _, a in in_assemblies.get(c["ref"], [])})
        emitted_d = sorted({a for c in members for _, a in in_dependencies.get(c["ref"], [])})
        rows.append({
            "group": g, "components": len(members), "project": len(members) - len(others),
            "tiers": {t: sum(1 for c in members if c["tier"] == t) for t in sorted({str(c["tier"]) for c in members})},
            "versionless_not_design": sum(1 for c in others if c["versionless"] and c["tier"] != "design"),
            "emitted_assemblies_aggregates": emitted_a,
            "emitted_dependencies_aggregates": emitted_d,
            "in_no_assemblies": sum(1 for c in members if c["ref"] not in in_assemblies),
            "in_no_dependencies": sum(1 for c in members if c["ref"] not in in_dependencies),
            "reason_codes_naming": codes_g,
            "teu_design_cause": g in design_cause, "teu_analyzed_cause": g in analyzed_cause,
            "D1": "complete" in emitted_a and teu and g in design_cause,
            "D2": "complete" in emitted_a and bool({"manifest-unread", "project-discovery-scope"} & set(codes_g)),
            "D3": not emitted_a,
            "D5": "complete" in emitted_a and teu and g in analyzed_cause and g not in design_cause,
            "predicted_assemblies": assemblies,
            "predicted_dependencies_complete": deps_complete,
            "emitted_dependencies_complete": emitted_d == ["complete"],
        })
    e23 = e1(os.path.join(tdir, "spdx-2.3.json"), False)
    e3 = e1(os.path.join(tdir, "spdx-3.json"), True)
    return {
        "target": name, "filtered": filtered,
        "sha256": {f: sha256(os.path.join(tdir, f)) for f in ("cdx.json", "spdx-2.3.json", "spdx-3.json")
                   if os.path.exists(os.path.join(tdir, f))},
        "graph_completeness_waybill_output": dprops.get("waybill:graph-completeness"),
        "reason_waybill_output": dprops.get("waybill:graph-completeness-reason"),
        "compositions_records_waybill_output": len(records),
        "e1_spdx23_waybill_output": e23, "e1_spdx3_waybill_output": e3,
        # A filtered golden keeps one PURL prefix, so the other ecosystems' share of E1 is unpredictable here.
        "e1_predicted": None if filtered else sorted(predicted_e1),
        "groups": rows,
    }


FILTERED = {"pants-example-javascript", "hpack-hs-opentelemetry", "hpack-hs-opentelemetry-no-generated-cabal",
            "hpack-lootbox", "hpack-lootbox-no-generated-cabal", "hpack-hs-temporal-sdk",
            "hpack-ogmios", "hpack-ogmios-no-generated-cabal"}


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    corpus = sys.argv[1]
    dirs = [(t, os.path.join(corpus, t)) for t in sorted(os.listdir(corpus))
            if os.path.exists(os.path.join(corpus, t, "cdx.json"))]
    dirs += [(os.path.basename(os.path.normpath(p)), p) for p in sys.argv[2:]]
    report = {
        "run_date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "probe_sha256": sha256(os.path.abspath(__file__)),
        "documents": [analyse(t, p, t in FILTERED) for t, p in dirs],
    }
    docs = report["documents"]
    allg = [g for doc in docs for g in doc["groups"]]
    report["totals"] = {
        "documents": len(docs),
        "documents_with_D1": sum(1 for doc in docs if any(g["D1"] for g in doc["groups"])),
        "documents_with_D2": sum(1 for doc in docs if any(g["D2"] for g in doc["groups"])),
        "documents_with_D3": sum(1 for doc in docs if any(g["D3"] for g in doc["groups"])),
        "documents_with_D5": sum(1 for doc in docs if any(g["D5"] for g in doc["groups"])),
        "components_in_no_assemblies": sum(g["in_no_assemblies"] for g in allg),
        "versionless_not_design": sum(g["versionless_not_design"] for g in allg),
        "groups_complete_withdrawn": sum(1 for g in allg if "complete" in g["emitted_assemblies_aggregates"]
                                         and g["predicted_assemblies"] != "complete"),
        "today_covered_dependencies_prediction_mismatches": sum(
            1 for g in allg if g["emitted_assemblies_aggregates"] == ["complete"]
            and g["predicted_dependencies_complete"] != g["emitted_dependencies_complete"]),
        "documents_e1_changes": sum(1 for doc in docs if doc["e1_predicted"] is not None
                                    and sorted(doc["e1_spdx23_waybill_output"] or []) != doc["e1_predicted"]),
        "documents_e1_reorder_only": sum(1 for doc in docs if doc["e1_predicted"] is not None
                                         and (doc["e1_spdx23_waybill_output"] or []) != doc["e1_predicted"]
                                         and sorted(doc["e1_spdx23_waybill_output"] or []) == doc["e1_predicted"]),
        "groups_newly_assemblies_complete": sum(1 for g in allg if g["predicted_assemblies"] == "complete"
                                                and "complete" not in g["emitted_assemblies_aggregates"]),
        "groups_newly_dependencies_complete": sum(1 for g in allg if g["predicted_dependencies_complete"]
                                                  and not g["emitted_dependencies_complete"]),
        "groups_newly_complete_in_closure_documents": sum(
            1 for doc in docs if doc["target"].startswith("nix-closure-") for g in doc["groups"]
            if g["predicted_assemblies"] == "complete" and "complete" not in g["emitted_assemblies_aggregates"]),
    }
    json.dump(report, sys.stdout, indent=1, sort_keys=True)
    print()


if __name__ == "__main__":
    main()
