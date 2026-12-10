"""T013: check that a regenerated document differs from its base only by
spec 1714's containment.

Each document is reduced to a set of facts, keyed by PURL so that a nested
CycloneDX `bom-ref` (`<child>#<parent chain>`) and a moved SPDX element are
the same fact. Every fact that appears or disappears must be one of:

- moved:      a file component's container goes from none to an owner
              (CycloneDX nesting; SPDX `CONTAINS` / `contains` added);
- edge-gone:  the file -> owner `dependsOn` edge is removed (FR-018), and in
              SPDX 3 replaced by `dependsOn NoAssertionElement` when it was
              the file's only edge (SPDX 2.3 writes it inverted for a
              non-runtime owner: `<owner> TEST_DEPENDENCY_OF <file>`);
- reason:     `waybill:orphan-reason` removed, or changed to
              `contained-in-orphan`, on a contained component;
- root-retarget: a root with no edges of its own attaches every graph top;
              a contained file is no longer a top, and an owner reached only
              through the file's edge becomes one, so a root edge to a
              contained file goes and a root edge to an owner may come (also
              SPDX 2.3's inverted `*_DEPENDENCY_OF` and SPDX 3's
              `LifecycleScopedRelationship`);
- copy:       `cpe-coverage.unaddressable` grows by the number of added copies
              (one per further owner, as spec 1536's copies are counted);
- c225:       C225's `file-package-edges` renamed `file-package-containment`;
- completeness: only the graph-completeness reason's orphan clause changes;
- union:      `waybill:source-files` / evidence occurrences unioned across
              copies of one PURL (milestone 148's pass, extended);

anything else is printed as UNEXPLAINED and the exit status is 1.

Usage: python3 -I -B check_containment_diff.py <base doc> <new doc> [...pairs]
"""

import json
import re
import sys
from collections import Counter

REASON = "waybill:orphan-reason"
C225 = "waybill:installed-library-coverage"
COMPLETENESS = "waybill:graph-completeness-reason"
UNION_FIELDS = {"waybill:source-files", "evidence.occurrences"}


def strip_ref(ref):
    return ref.split("#", 1)[0] if isinstance(ref, str) else ref


def is_file(purl):
    return "?file-sha256=" in (purl or "")


def j(v):
    return json.dumps(v, sort_keys=True)


# ---------------------------------------------------------------- CycloneDX

def cdx_facts(doc):
    facts = Counter()
    meta = doc.get("metadata", {})

    def comp(c, parent):
        purl = c.get("purl") or c.get("bom-ref") or c.get("name")
        facts[("in", purl, parent)] += 1
        for p in c.get("properties", []):
            facts[("prop", purl, p["name"], p.get("value"))] = 1
        for k, v in c.items():
            if k in ("bom-ref", "components", "properties"):
                continue
            if k == "evidence":
                v = {kk: vv for kk, vv in v.items()}
                occ = v.pop("occurrences", None)
                if occ is not None:
                    for o in occ:
                        facts[("prop", purl, "evidence.occurrences", j(o))] = 1
            facts[("field", purl, k, j(v))] = 1
        for child in c.get("components", []):
            comp(child, purl)

    for c in doc.get("components", []):
        comp(c, None)
    mc = meta.get("component")
    if mc:
        # `dependencies` names the root by its bom-ref, not always its PURL.
        for r in {mc.get("purl"), strip_ref(mc.get("bom-ref"))} - {None}:
            facts[("isroot", r)] = 1
    for k, v in (mc or {}).items():
        if k not in ("bom-ref",):
            facts[("root", k, j(v))] = 1
    for p in meta.get("properties", []):
        facts[("doc", p["name"], p.get("value"))] = 1
    for k, v in meta.items():
        if k not in ("properties", "component"):
            facts[("meta", k, j(v))] = 1
    for d in doc.get("dependencies", []):
        for t in d.get("dependsOn", []):
            facts[("rel", "depends", strip_ref(d["ref"]), strip_ref(t))] = 1
    for c in doc.get("compositions", []):
        cc = dict(c)
        for key in ("assemblies", "dependencies"):
            if key in cc:
                cc[key] = sorted({strip_ref(r) for r in cc[key]})
        cc.pop("bom-ref", None)
        facts[("composition", j(cc))] = 1
    for k, v in doc.items():
        if k not in ("metadata", "components", "dependencies", "compositions", "serialNumber"):
            facts[("top", k, j(v))] = 1
    return facts


# ------------------------------------------------------------------ SPDX 2.3

def annotation_facts(subject, comment):
    try:
        env = json.loads(comment)
        return ("prop", subject, env.get("field"), j(env.get("value")))
    except (ValueError, TypeError, AttributeError):
        return ("prop", subject, "comment", comment)


def explode(fact):
    """An array-valued union field becomes one fact per element."""
    if fact[0] == "prop" and fact[2] in UNION_FIELDS:
        try:
            v = json.loads(fact[3])
        except (ValueError, TypeError):
            return [fact]
        if isinstance(v, str):
            try:
                v = json.loads(v)
            except ValueError:
                pass
        if isinstance(v, list):
            return [(fact[0], fact[1], fact[2], j(x)) for x in v]
    return [fact]


def spdx_facts(doc):
    facts = Counter()
    by_id = {}
    for p in doc.get("packages", []):
        purl = next((r["referenceLocator"] for r in p.get("externalRefs", []) if r.get("referenceType") == "purl"), None)
        by_id[p["SPDXID"]] = purl or p.get("name")
    by_id[doc.get("SPDXID")] = "DOCUMENT"

    def name(i):
        return by_id.get(i, i)

    for p in doc.get("packages", []):
        s = by_id[p["SPDXID"]]
        for a in p.get("annotations", []):
            for f in explode(annotation_facts(s, a.get("comment"))):
                facts[f] = 1
        for k, v in p.items():
            if k in ("SPDXID", "annotations"):
                continue
            facts[("field", s, k, j(v))] = 1
    for a in doc.get("annotations", []):
        f = annotation_facts("DOCUMENT", a.get("comment"))
        facts[("doc", f[2], f[3])] = 1
    for d in doc.get("documentDescribes", []):
        facts[("isroot", name(d))] = 1
    for r in doc.get("relationships", []):
        if r["relationshipType"] == "DESCRIBES":
            facts[("isroot", name(r["relatedSpdxElement"]))] = 1
        t = {"CONTAINS": "contains", "DEPENDS_ON": "depends"}.get(r["relationshipType"], r["relationshipType"])
        facts[("rel", t, name(r["spdxElementId"]), name(r["relatedSpdxElement"]))] = 1
    for k, v in doc.items():
        if k not in ("packages", "relationships", "annotations", "documentNamespace", "SPDXID"):
            facts[("top", k, j(v))] = 1
    return facts


# -------------------------------------------------------------------- SPDX 3

def spdx3_facts(doc):
    facts = Counter()
    graph = doc.get("@graph", [])
    by_id = {}
    for e in graph:
        if e.get("type") in ("software_Package", "software_File"):
            by_id[e["spdxId"]] = e.get("software_packageUrl") or e.get("name")
        elif e.get("type") == "SpdxDocument":
            by_id[e["spdxId"]] = "DOCUMENT"
    doc_ids = {e["spdxId"] for e in graph if e.get("type") == "SpdxDocument"}

    def name(i):
        if isinstance(i, str) and i.endswith("NoAssertionElement"):
            return "NoAssertionElement"
        return by_id.get(i, i)

    for e in graph:
        t = e.get("type")
        if t in ("software_Package", "software_File"):
            s = by_id[e["spdxId"]]
            for k, v in e.items():
                if k != "spdxId":
                    facts[("field", s, k, j(v))] = 1
        elif t in ("Relationship", "LifecycleScopedRelationship"):
            rt = e.get("relationshipType")
            rt = {"dependsOn": "depends"}.get(rt, rt)
            extra = {k: v for k, v in e.items() if k not in ("spdxId", "from", "to", "relationshipType", "type", "creationInfo")}
            for to in e.get("to", []):
                facts[("rel", rt, name(e.get("from")), name(to))] = 1
            if extra:
                facts[("relextra", rt, name(e.get("from")), j(extra))] = 1
        elif t == "SpdxDocument":
            for r in e.get("rootElement", []):
                facts[("isroot", name(r))] = 1
            facts[("element", t, j({k: v for k, v in e.items() if k not in ("spdxId", "rootElement")}))] = 1
        elif t == "Annotation":
            subj = e.get("subject")
            f = annotation_facts(name(subj), e.get("statement"))
            if subj in doc_ids:
                facts[("doc", f[2], f[3])] = 1
            else:
                for g in explode(f):
                    facts[g] = 1
        else:
            facts[("element", t, j({k: v for k, v in e.items() if k != "spdxId"}))] = 1
    return facts


def facts_of(path):
    # SPDX 3 IRIs carry the per-scan document id; two scans of one tree
    # differ only there.
    doc = json.loads(re.sub(r"/doc-[A-Z0-9]{8,}/", "/doc-N/", open(path).read()))
    if "bomFormat" in doc:
        f = cdx_facts(doc)
        for k in list(f):
            if k[0] == "prop":
                for g in explode(k):
                    f[g] = 1
                if explode(k) != [k]:
                    del f[k]
        return f
    if "@graph" in doc:
        return spdx3_facts(doc)
    return spdx_facts(doc)


# ---------------------------------------------------------------- classifier

def decode(v):
    """A property value, JSON-decoded until it is not a string."""
    for _ in range(3):
        if not isinstance(v, str):
            return v
        try:
            v = json.loads(v)
        except ValueError:
            return v
    return v


def classify(base, new):
    gone = base - new
    came = new - base
    owners = {}  # file purl -> owners it moved under
    for k in came:
        if k[0] == "in" and k[2] is not None:
            owners.setdefault(k[1], set()).add(k[2])
        if k[0] == "rel" and k[1] == "contains":
            owners.setdefault(k[3], set()).add(k[2])
    contained = set(owners)
    lost_edge = {k[2] for k in gone if k[0] == "rel" and k[1] == "depends" and k[3] in owners.get(k[2], ())}
    all_owners = set().union(*owners.values()) if owners else set()
    roots = {k[1] for k in base | new if k[0] == "isroot"}

    def root_edge(k):
        """(root, target) for an edge from a document root, in any form."""
        if k[0] != "rel":
            return None
        if k[1] == "depends" and k[2] in roots:
            return k[2], k[3]
        if k[1].endswith("_DEPENDENCY_OF") and k[3] in roots:
            return k[3], k[2]
        return None
    # One copy per owner after the first; SPDX shows them as one package with
    # several `CONTAINS`, CycloneDX as several nested components.
    copies = sum(len(o) - 1 for o in owners.values())
    kinds = Counter()
    unexplained = []

    def ok(kind):
        kinds[kind] += 1

    for k in list(gone) + list(came):
        added = k in came
        if k[0] == "in":
            if not added and k[2] is None and k[1] in contained:
                ok("moved")
            elif added and k[2] is not None:
                ok("moved")
            else:
                unexplained.append(("+" if added else "-", k))
        elif k[0] == "rel" and k[1] == "contains" and added:
            ok("moved")
        elif k[0] == "rel" and k[1] == "depends" and not added and k[3] in owners.get(k[2], ()):
            ok("edge-gone")
        elif k[0] == "rel" and k[1] == "depends" and added and k[3] == "NoAssertionElement" and k[2] in lost_edge:
            ok("edge-gone")
        elif k[0] == "relextra" and k[1] == "depends" and k[2] in lost_edge:
            ok("edge-gone")
        elif k[0] == "rel" and k[1].endswith("_DEPENDENCY_OF") and not added and k[2] in owners.get(k[3], ()):
            # SPDX 2.3 writes a file's edge to a non-runtime-scoped owner
            # inverted: `<owner> TEST_DEPENDENCY_OF <file>`.
            ok("edge-gone")
        elif root_edge(k) and ((not added and root_edge(k)[1] in contained) or (added and root_edge(k)[1] in all_owners)):
            ok("root-retarget")
        elif k[0] == "doc" and k[1] == "waybill:cpe-coverage":
            ok("copy")
        elif k[0] == "prop" and k[2] == REASON:
            if (not added) or k[3] in ('"contained-in-orphan"', "contained-in-orphan"):
                ok("reason")
            else:
                unexplained.append(("+", k))
        elif k[0] == "prop" and k[2] in UNION_FIELDS:
            ok("union")
        elif k[0] == "doc" and k[1] == C225:
            ok("c225")
        elif k[0] == "isroot":
            unexplained.append(("+" if added else "-", k))
        elif k[0] == "doc" and k[1] == COMPLETENESS:
            ok("completeness")
        elif k[0] == "composition":
            ok("composition")
        else:
            unexplained.append(("+" if added else "-", k))
    # C225: the only change allowed is the key rename.
    c225 = [[k for k in s if k[0] == "doc" and k[1] == C225] for s in (gone, came)]
    if c225[0] or c225[1]:
        def parse(v):
            v = json.loads(v) if isinstance(v, str) else v
            return json.loads(v) if isinstance(v, str) else v
        try:
            a = parse(c225[0][0][2])
            b = parse(c225[1][0][2])
            if "file-package-edges" in a:
                a["file-package-containment"] = a.pop("file-package-edges")
            if a != b:
                unexplained.append(("c225", (j(a), j(b))))
        except (IndexError, ValueError, TypeError) as e:
            unexplained.append(("c225", repr(e)))
    comp_changes = [k for k in gone | came if k[0] == "doc" and k[1] == COMPLETENESS]
    if comp_changes:
        clause = r"orphaned-components-detected: \d+ component\(s\) not reachable from root(; )?"
        norms = {re.sub(clause, "", str(decode(k[2]))) for k in comp_changes}
        if len(norms) != 1:
            unexplained.append(("completeness", sorted(str(k[2]) for k in comp_changes)))
    cpe = [[k for k in s if k[0] == "doc" and k[1] == "waybill:cpe-coverage"] for s in (gone, came)]
    if cpe[0] or cpe[1]:
        try:
            a, b = decode(cpe[0][0][2]), decode(cpe[1][0][2])
            grown = b.pop("unaddressable") - a.pop("unaddressable")
            if a != b or grown != copies:
                unexplained.append(("cpe-coverage", f"grew {grown}, copies {copies}, rest equal {a == b}"))
        except (IndexError, ValueError, TypeError, KeyError) as e:
            unexplained.append(("cpe-coverage", repr(e)))
    return kinds, unexplained


def main():
    args = sys.argv[1:]
    status = 0
    for base, new in zip(args[0::2], args[1::2]):
        kinds, unexplained = classify(facts_of(base), facts_of(new))
        summary = ", ".join(f"{k} {n}" for k, n in sorted(kinds.items())) or ("identical" if not unexplained else "no allowed change")
        print(f"{new}: {summary}")
        for u in unexplained:
            status = 1
            print(f"  UNEXPLAINED {u[0]} {u[1]}")
    sys.exit(status)


if __name__ == "__main__":
    main()
