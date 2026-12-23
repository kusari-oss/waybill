#!/usr/bin/env python3
"""Spec 1990: committed documents change only as predicted (from spec 1989's check.py).

    check.py [--controls | --survey]
    check.py --pair A B      # two documents, whole-document masked comparison
    check.py --subset A B    # B holds every component (by purl) and every edge of A

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file (MASK), and in it only the predicted kinds of change may differ.

Spec 1989's predicted kinds (research R2-R6), each taken out of every format
and reported as a note, never a failure, so each note is read and explained:
- a component's supplier changing (a person becoming a registry or `@scope`;
  an own package's registry supplier removed) and its authors added, with
  their emails (CycloneDX `supplier`/`authors`, SPDX 2.3 `supplier`/
  `originator`, SPDX 3 `suppliedBy`/`originatedBy` and only the `Organization`/
  `Person` elements those point to, with their `externalIdentifier`s);
- the operator's creators (CycloneDX `metadata.authors`/`metadata.manufacturer`
  and `creator` annotations; SPDX 2.3 `creationInfo.creators`; SPDX 3 the
  agents `CreationInfo.createdBy` points to). An SPDX 3 creator agent's IRI
  must not change (research R6), so a changed IRI is still a failure.

Spec 1988's kinds are the same family (a cargo supplier becoming `crates.io`).

Spec 1987's kinds, kept (research R8, contracts/dependency-claims.md):
- a component's dependency claim: CycloneDX `compositions[]` records and SPDX 3
  `dependsOn -> NoAssertionElement` leaves. Taken out and reported per
  component as a note, never a failure, so each note is read and explained;
- C104, C105 and C341 (document-level), reported as notes;
- C345's shape, an object becoming a one-element array (US4), normalized on
  both sides before comparing, so a changed `from` or `decided` still fails.

MASK maps a predicted file to purl prefixes whose components may differ in
other ways; it starts empty and each baseline is added with its explanation.

`--survey` compares every changed file with nothing masked, before it is
added to MASK.

`--controls` damages copies (another component's purl, a removed component, an
added edge, a changed C345 `from`) and each must be reported as a failure; a
moved claim must be reported as a note and not as a failure.

Adapted from spec 1987's check.py, itself from spec 1985's (masking, the relationship rule).
"""
import copy
import json
import subprocess
import sys

BASE = "924b71e41"
FIX = "waybill-cli/tests/fixtures"

# Predicted files: path -> purl prefixes masked (added as the suite finds them).
MASK = {}
CONSEQUENCE_FIELDS = {"waybill:graph-completeness", "waybill:graph-completeness-reason",
                      "waybill:unnamed-declarations",
                      # Spec 1987 (research R1): C147 loses its cache entry
                      # without --gradle-host-cache.
                      "waybill:gradle-fallback-reason",
                      # SPDX 2.3 and SPDX 3's E1 annotation, the projection of
                      # CycloneDX `compositions` (its `complete_ecosystems`).
                      "compositions"}
# Files that are not SBOMs, each read and explained by hand.
REVIEWED = {}
C345 = "waybill:management-source"


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def masked(purl, prefixes):
    if not isinstance(purl, str):
        return False
    return any(purl == p or purl.startswith((p + "@", p + "?")) for p in prefixes)


def masked_ids(doc, prefixes):
    ids = set()

    def walk_cdx(cs):
        for c in cs or []:
            if masked(c.get("purl"), prefixes):
                ids.add(c.get("bom-ref"))
            walk_cdx(c.get("components"))

    walk_cdx(doc.get("components"))
    for p in doc.get("packages") or []:
        for r in p.get("externalRefs") or []:
            if r.get("referenceType") == "purl" and masked(r.get("referenceLocator"), prefixes):
                ids.add(p.get("SPDXID"))
    for e in doc.get("@graph") or []:
        if masked(e.get("software_packageUrl"), prefixes):
            ids.add(e.get("spdxId"))
    ids.discard(None)
    return ids


def only_masked_targets(x, ids):
    to = x.get("to")
    return isinstance(to, list) and to != [] and all(isinstance(t, str) and t in ids for t in to)


def strip(node, ids):
    """Remove every dict naming a masked id, and masked ids from lists."""
    if isinstance(node, list):
        out = []
        for x in node:
            if isinstance(x, str) and x in ids:
                continue
            if isinstance(x, dict) and any(isinstance(v, str) and v in ids for v in x.values()):
                continue
            if isinstance(x, dict) and only_masked_targets(x, ids):
                continue
            out.append(strip(x, ids))
        return out
    if isinstance(node, dict):
        return {k: strip(v, ids) for k, v in node.items()}
    return node


def normalize_c345(doc):
    """C345 as an array on both sides: an object becomes `[object]`."""
    def fix_value(v):
        try:
            parsed = json.loads(v)
        except (TypeError, ValueError):
            return v
        if isinstance(parsed, dict):
            return json.dumps([parsed], separators=(",", ":"))
        return json.dumps(parsed, separators=(",", ":"))

    def walk(cs):
        for c in cs or []:
            for p in c.get("properties") or []:
                if p.get("name") == C345:
                    p["value"] = fix_value(p["value"])
            walk(c.get("components"))

    walk(doc.get("components"))
    if isinstance((doc.get("metadata") or {}).get("component"), dict):
        walk([doc["metadata"]["component"]])

    def fix_annotation(text):
        try:
            a = json.loads(text)
        except (TypeError, ValueError):
            return text
        if isinstance(a, dict) and a.get("field") == C345 and isinstance(a.get("value"), dict):
            a["value"] = [a["value"]]
            return json.dumps(a, sort_keys=True)
        return text

    for a in doc.get("annotations") or []:
        if "comment" in a:
            a["comment"] = fix_annotation(a["comment"])
    for p in doc.get("packages") or []:
        for a in p.get("annotations") or []:
            if "comment" in a:
                a["comment"] = fix_annotation(a["comment"])
    for e in doc.get("@graph") or []:
        if e.get("type") == "Annotation" and "statement" in e:
            e["statement"] = fix_annotation(e["statement"])


def purl_of_ref(doc):
    out = {}

    def walk(cs):
        for c in cs or []:
            if c.get("bom-ref"):
                out[c["bom-ref"]] = c.get("purl") or c["bom-ref"]
            walk(c.get("components"))

    walk(doc.get("components"))
    mc = (doc.get("metadata") or {}).get("component")
    if isinstance(mc, dict) and mc.get("bom-ref"):
        out[mc["bom-ref"]] = mc.get("purl") or mc["bom-ref"]
    for e in doc.get("@graph") or []:
        if e.get("spdxId"):
            out[e["spdxId"]] = e.get("software_packageUrl") or e.get("name") or e["spdxId"]
    return out


def claims(doc):
    """Take the claim records out; return {purl: [(kind, aggregate)]}."""
    names = purl_of_ref(doc)
    taken = {}
    if "compositions" in doc:
        for rec in doc.pop("compositions"):
            for kind in ("assemblies", "dependencies"):
                for r in rec.get(kind) or []:
                    taken.setdefault(names.get(r, r), []).append((kind, rec.get("aggregate")))
    if "@graph" in doc:
        keep = []
        for e in doc["@graph"]:
            if e.get("type") == "Relationship" and e.get("to") == ["NoAssertionElement"]:
                taken.setdefault(names.get(e.get("from"), e.get("from")), []).append(("spdx3", "noAssertion"))
                continue
            keep.append(e)
        doc["@graph"] = keep
        for e in doc["@graph"]:
            if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
                e.pop("completeness", None)
    return {k: sorted(v) for k, v in taken.items()}


def consequences(doc):
    taken = {}
    if isinstance(doc.get("metadata"), dict):
        props = doc["metadata"].get("properties") or []
        taken.update({p["name"]: p["value"] for p in props if p.get("name") in CONSEQUENCE_FIELDS})
        doc["metadata"]["properties"] = [p for p in props if p.get("name") not in CONSEQUENCE_FIELDS]

    def keep_annotation(a):
        text = a.get("comment") or a.get("statement") or ""
        try:
            parsed = json.loads(text)
            field = parsed.get("field")
        except (ValueError, AttributeError):
            return True
        if field in CONSEQUENCE_FIELDS:
            taken[field] = parsed.get("value")
            return False
        return True

    if "annotations" in doc:
        doc["annotations"] = [a for a in doc["annotations"] if keep_annotation(a)]
    if "@graph" in doc:
        doc["@graph"] = [e for e in doc["@graph"] if e.get("type") != "Annotation" or keep_annotation(e)]
    return taken


def as_multiset(doc):
    if "@graph" in doc:
        items = []
        for e in doc["@graph"]:
            if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
                e = {k: v for k, v in e.items() if k != "spdxId"}
            items.append(json.dumps(e, sort_keys=True))
        doc["@graph"] = sorted(items)
    if "relationships" in doc:
        doc["relationships"] = sorted(json.dumps(r, sort_keys=True) for r in doc["relationships"])
    return doc


def contact(name, email):
    return f"{name} <{email}>" if email else name


def ids_email(e):
    return next((x.get("identifier") for x in e.get("externalIdentifier") or []
                 if x.get("externalIdentifierType") == "email"), None)


def authorship(doc):
    """Take supplier and author fields out; return {purl: (supplier, authors)}."""
    taken = {}

    def walk(cs):
        for c in cs or []:
            sup = (c.pop("supplier", None) or {}).get("name")
            auth = [contact(a.get("name"), a.get("email")) for a in c.pop("authors", None) or []]
            c.pop("author", None)
            if c.get("purl") and (sup or auth):
                taken[c["purl"]] = (sup, auth)
            walk(c.get("components"))

    walk(doc.get("components"))
    # Spec 1989: the subject promoted to `metadata.component` carries a
    # supplier and authors too.
    if isinstance((doc.get("metadata") or {}).get("component"), dict):
        walk([doc["metadata"]["component"]])
    for p in doc.get("packages") or []:
        purl = next((r.get("referenceLocator") for r in p.get("externalRefs") or []
                     if r.get("referenceType") == "purl"), p.get("SPDXID"))
        sup, orig = p.pop("supplier", None), p.pop("originator", None)
        if sup or orig:
            taken[purl] = (sup, [orig] if orig else [])
    if "@graph" in doc:
        agents = {e["spdxId"]: contact(e.get("name"), ids_email(e)) for e in doc["@graph"]
                  if e.get("type") in ("Organization", "Person") and e.get("spdxId")}
        referenced = set()
        for e in doc["@graph"]:
            if e.get("suppliedBy"):
                referenced.add(e["suppliedBy"])
            referenced.update(e.get("originatedBy") or [])
        keep = []
        for e in doc["@graph"]:
            if e.get("type") in ("Organization", "Person") and e.get("spdxId") in referenced:
                continue
            if "suppliedBy" in e or "originatedBy" in e:
                sup = agents.get(e.pop("suppliedBy", None))
                auth = sorted(agents.get(i) for i in e.pop("originatedBy", None) or [])
                taken[e.get("software_packageUrl") or e.get("spdxId")] = (sup, auth)
            keep.append(e)
        doc["@graph"] = keep
    return taken


def creators(doc):
    """Take the operator's creators out; return a sorted list of descriptions."""
    out = []
    md = doc.get("metadata") if isinstance(doc.get("metadata"), dict) else None
    if md is not None:
        for a in md.pop("authors", None) or []:
            out.append("cdx author " + contact(a.get("name"), a.get("email")))
        m = md.pop("manufacturer", None)
        if m:
            out.append("cdx manufacturer " + json.dumps(m, sort_keys=True))
    if "annotations" in doc and isinstance(doc["annotations"], list) and doc["annotations"] \
            and isinstance(doc["annotations"][0], dict) and "annotator" in doc["annotations"][0]:
        keep = []
        for a in doc["annotations"]:
            if a.get("text") == "creator":
                out.append("cdx creator annotation " + json.dumps(a.get("annotator"), sort_keys=True))
                continue
            keep.append(a)
        doc["annotations"] = keep
    ci = doc.get("creationInfo") if isinstance(doc.get("creationInfo"), dict) else None
    if ci is not None and "creators" in ci:
        out += ["spdx2 " + c for c in ci.pop("creators")]
    if "@graph" in doc:
        created_by = set()
        for e in doc["@graph"]:
            if e.get("type") == "CreationInfo":
                created_by.update(e.get("createdBy") or [])
        for e in doc["@graph"]:
            if e.get("spdxId") in created_by and e.get("type") in ("Organization", "Person"):
                out.append("spdx3 " + e["spdxId"] + " " + contact(e.get("name"), ids_email(e))
                           + "".join(" url=" + x.get("identifier") for x in e.get("externalIdentifier") or []
                                     if x.get("externalIdentifierType") == "urlScheme"))
                for k in ("name", "externalIdentifier"):
                    e.pop(k, None)
    return sorted(out)


# Spec 1990: per-component properties whose change is a predicted kind,
# reported as notes. A changed edge is not among them: no committed edge is
# predicted to change.
OWN_SOURCES = {"go-module-cache", "cargo-home"}
# Spec 1991: C340 is an array (it was one object), and gains a `deps-dev`
# element. The object-to-array change is a note when the elements are equal;
# a `deps-dev` element is a note; any other change to an element fails.
C340 = "waybill:host-cache-facts"
OWN_CACHES = {"deps-dev"}
NOTED_PROPS = {"waybill:cargo-activation-evidence",
               "waybill:go-transitive-source", "waybill:build-inclusion", "waybill:lifecycle-scope"}


def noted(doc):
    """Take NOTED_PROPS out of every component and package annotation;
    return {(owner, key): value}."""
    taken = {}

    def split_c345(value):
        """This spec's C345 elements (noted) and the rest (compared)."""
        try:
            els = json.loads(value)
        except (TypeError, ValueError):
            return None, value
        if not isinstance(els, list):
            return None, value
        mine = [e for e in els if e.get("source") in OWN_SOURCES]
        rest = [e for e in els if e.get("source") not in OWN_SOURCES]
        return (json.dumps(mine, sort_keys=True) if mine else None,
                json.dumps(rest, separators=(",", ":")) if rest else None)

    def split_c340(value, owner):
        """Normalise C340 to an array; note its shape and this spec's
        elements; return the rest, canonical, or None."""
        if isinstance(value, str):
            try:
                value = json.loads(value)
            except ValueError:
                return value
        if isinstance(value, dict):
            taken[(owner, C340 + " shape")] = "object"
            value = [value]
        elif isinstance(value, list):
            taken[(owner, C340 + " shape")] = "array"
        else:
            return json.dumps(value)
        mine = [e for e in value if e.get("cache") in OWN_CACHES]
        rest = sorted((e for e in value if e.get("cache") not in OWN_CACHES), key=lambda e: e.get("cache", ""))
        if mine:
            taken[(owner, C340)] = json.dumps(mine, sort_keys=True)
        return json.dumps(rest, sort_keys=True) if rest else None

    def walk(cs):
        for c in cs or []:
            props = c.get("properties") or []
            out = []
            for x in props:
                name, owner = x.get("name"), c.get("purl") or c.get("bom-ref")
                if name == C340:
                    rest = split_c340(x.get("value"), owner)
                    if rest:
                        out.append(dict(x, value=rest))
                elif name == C345:
                    mine, rest = split_c345(x.get("value"))
                    if mine:
                        taken[(owner, name)] = mine
                    if rest:
                        out.append(dict(x, value=rest))
                elif name in NOTED_PROPS:
                    taken[(owner, name)] = x.get("value")
                else:
                    out.append(x)
            if props:
                c["properties"] = out
            walk(c.get("components"))

    walk(doc.get("components"))
    if isinstance((doc.get("metadata") or {}).get("component"), dict):
        walk([doc["metadata"]["component"]])

    def keep(a, owner):
        text = a.get("comment") or a.get("statement") or ""
        try:
            parsed = json.loads(text)
            field = parsed.get("field")
        except (ValueError, AttributeError):
            return True
        if field in NOTED_PROPS:
            taken[(owner, field)] = json.dumps(parsed.get("value"), sort_keys=True)
            return False
        if field == C340:
            rest = split_c340(parsed.get("value"), owner)
            if rest is None:
                return False
            parsed["value"] = json.loads(rest)
            key = "comment" if "comment" in a else "statement"
            a[key] = json.dumps(parsed, sort_keys=True)
        if field == C345 and isinstance(parsed.get("value"), list):
            mine = [e for e in parsed["value"] if e.get("source") in OWN_SOURCES]
            rest = [e for e in parsed["value"] if e.get("source") not in OWN_SOURCES]
            if mine:
                taken[(owner, field)] = json.dumps(mine, sort_keys=True)
                if not rest:
                    return False
                parsed["value"] = rest
                if "comment" in a:
                    a["comment"] = json.dumps(parsed, sort_keys=True)
                else:
                    a["statement"] = json.dumps(parsed, sort_keys=True)
        return True

    for pk in doc.get("packages") or []:
        if "annotations" in pk:
            pk["annotations"] = [a for a in pk["annotations"] if keep(a, pk.get("SPDXID"))]
    if "@graph" in doc:
        doc["@graph"] = [e for e in doc["@graph"]
                         if e.get("type") != "Annotation" or keep(e, e.get("subject"))]
    return taken


def compare_masked(base, new, prefixes):
    ids = masked_ids(base, prefixes) | masked_ids(new, prefixes)
    a, b = copy.deepcopy(base), copy.deepcopy(new)
    normalize_c345(a)
    normalize_c345(b)
    wa, wb = authorship(a), authorship(b)
    ra, rb = creators(a), creators(b)
    na, nb = noted(a), noted(b)
    ka, kb = claims(a), claims(b)
    a, b = strip(a, ids), strip(b, ids)
    ca, cb = consequences(a), consequences(b)
    a, b = as_multiset(a), as_multiset(b)
    problems = [] if a == b else [f"differs outside the predicted kinds ({len(ids)} masked ids)"]
    notes = [f"{k}: {ca.get(k)!r} -> {cb.get(k)!r}" for k in sorted(set(ca) | set(cb)) if ca.get(k) != cb.get(k)]
    notes += [f"claim {p}: {ka.get(p)} -> {kb.get(p)}" for p in sorted(set(ka) | set(kb)) if ka.get(p) != kb.get(p)]
    notes += [f"authorship {p}: {wa.get(p)} -> {wb.get(p)}" for p in sorted(set(wa) | set(wb), key=str)
              if wa.get(p) != wb.get(p)]
    if ra != rb:
        notes.append(f"creators: {ra} -> {rb}")
    notes += [f"{k[1]} {k[0]}: {na.get(k)} -> {nb.get(k)}" for k in sorted(set(na) | set(nb), key=str)
              if na.get(k) != nb.get(k)]
    return problems, notes


def changed_files():
    out = git("diff", "--name-only", "--diff-filter=M", BASE, "--", FIX)
    return [p for p in out.split() if p.endswith(".json")]


def main(survey=False):
    bad = 0
    files = changed_files()
    for path in files:
        if survey and path not in MASK and path not in REVIEWED:
            # `--survey`: compare a not-yet-predicted file with nothing
            # masked, to explain it before it joins MASK.
            MASK[path] = ()
        if path in REVIEWED:
            print(f"ok   {path}: reviewed: {REVIEWED[path]}")
            continue
        if path not in MASK:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        base, new = json.loads(git("show", f"{BASE}:{path}")), json.load(open(path))
        problems, notes = compare_masked(base, new, MASK[path])
        print(f"{'FAIL' if problems else 'ok  '} {path}{': ' + '; '.join(problems) if problems else ''}")
        for note in notes:
            print(f"       {note}")
        bad += bool(problems)
    missing = sorted(set(MASK) - set(files))
    for path in missing:
        print(f"NOT CHANGED (predicted) {path}")
    print(f"# {len(files)} changed files, {bad} with unpredicted differences, {len(missing)} predicted but unchanged",
          file=sys.stderr)
    return 1 if bad or missing else 0


def controls():
    ok = True

    def report(label, found):
        nonlocal ok
        print(f"control {label}: {'reported' if found else 'MISSED'}")
        ok &= found

    path = f"{FIX}/catalog_facts/merged-archive.cdx.json"
    doc = json.loads(git("show", f"{BASE}:{path}"))
    cs = [c for c in doc["components"] if c.get("purl")]
    d = copy.deepcopy(doc)
    next(c for c in d["components"] if c["bom-ref"] == cs[1]["bom-ref"])["purl"] = "pkg:generic/x@1"
    report("another component's purl", bool(compare_masked(doc, d, ())[0]))
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != cs[-1]["bom-ref"]]
    report("removed component", bool(compare_masked(doc, d, ())[0]))
    d = copy.deepcopy(doc)
    dep = next(x for x in d["dependencies"] if x.get("ref") == cs[0]["bom-ref"])
    dep.setdefault("dependsOn", []).append(cs[1]["bom-ref"])
    report("added edge", bool(compare_masked(doc, d, ())[0]))
    # A moved claim is a note, not a failure.
    d = copy.deepcopy(doc)
    moved = cs[0]["bom-ref"]
    for rec in d.get("compositions") or []:
        if rec.get("aggregate") == "complete" and moved in (rec.get("dependencies") or []):
            rec["dependencies"] = [r for r in rec["dependencies"] if r != moved]
    d.setdefault("compositions", []).append({"aggregate": "unknown", "dependencies": [moved]})
    problems, notes = compare_masked(doc, d, ())
    report("a moved claim is a note", not problems and any(n.startswith("claim ") for n in notes))
    # C345: an object and its one-element array are the same; a changed `from` is not.
    obj = {"source": "host-repository", "from": "a/b/1/b-1.pom", "decided": ["version"]}
    d1, d2, d3 = copy.deepcopy(doc), copy.deepcopy(doc), copy.deepcopy(doc)
    d1["components"][0].setdefault("properties", []).append({"name": C345, "value": json.dumps(obj)})
    d2["components"][0].setdefault("properties", []).append({"name": C345, "value": json.dumps([obj])})
    d3["components"][0].setdefault("properties", []).append(
        {"name": C345, "value": json.dumps([dict(obj, **{"from": "a/b/2/b-2.pom"})])})
    report("C345 object and array agree", not compare_masked(d1, d2, ())[0])
    report("a changed C345 from", bool(compare_masked(d1, d3, ())[0]))
    # Spec 1988: a changed supplier or added authors is a note; a changed
    # licence is not.
    d = copy.deepcopy(doc)
    d["components"][0]["supplier"] = {"name": "Someone Else"}
    d["components"][0]["authors"] = [{"name": "An Author"}]
    problems, notes = compare_masked(doc, d, ())
    report("a changed supplier is a note", not problems and any(n.startswith("authorship ") for n in notes))
    d = copy.deepcopy(doc)
    d["components"][0]["licenses"] = [{"license": {"id": "WTFPL"}}]
    report("a changed licence", bool(compare_masked(doc, d, ())[0]))
    # Spec 1989: an author's email and a creator's email are notes.
    d = copy.deepcopy(doc)
    d["components"][0]["authors"] = [{"name": "An Author", "email": "a@example.invalid"}]
    d.setdefault("metadata", {}).setdefault("authors", []).append({"name": "Ada", "email": "ada@example.invalid"})
    problems, notes = compare_masked(doc, d, ())
    report("an author's and a creator's email are notes",
           not problems and any("a@example.invalid" in n for n in notes) and any(n.startswith("creators") for n in notes))
    # Spec 1989: in SPDX 3, a creator agent's changed IRI fails; its changed
    # name is a note; an Organization no package points to is not masked.
    s3 = {"@graph": [
        {"type": "CreationInfo", "@id": "_:ci", "createdBy": ["urn:x/person/ada-1"]},
        {"type": "Person", "spdxId": "urn:x/person/ada-1", "name": "Ada <ada@example.invalid>"},
        {"type": "Organization", "spdxId": "urn:x/org/other", "name": "Other"}]}
    t = copy.deepcopy(s3)
    t["@graph"][1]["name"] = "Ada"
    t["@graph"][1]["externalIdentifier"] = [{"type": "ExternalIdentifier", "externalIdentifierType": "email",
                                             "identifier": "ada@example.invalid"}]
    # The same contact, re-spelled (email out of the name), is equal; a
    # changed email is a note.
    report("an SPDX 3 creator's re-spelled contact is equal", compare_masked(s3, t, ()) == ([], []))
    t["@graph"][1]["externalIdentifier"][0]["identifier"] = "other@example.invalid"
    problems, notes = compare_masked(s3, t, ())
    report("an SPDX 3 creator's changed email is a note", not problems and any(n.startswith("creators") for n in notes))
    t = copy.deepcopy(s3)
    t["@graph"][0]["createdBy"] = ["urn:x/person/ada-2"]
    t["@graph"][1]["spdxId"] = "urn:x/person/ada-2"
    report("an SPDX 3 creator's changed IRI", bool(compare_masked(s3, t, ())[0]))
    t = copy.deepcopy(s3)
    t["@graph"][2]["name"] = "Changed"
    report("an unreferenced Organization's change", bool(compare_masked(s3, t, ())[0]))
    # Spec 1990: C345, C199, transitive source, build inclusion and lifecycle
    # scope are notes; an edge is not.
    for key, val in (("waybill:management-source", '[{"decided":["dependencies"],"from":"x.mod","source":"go-module-cache"}]'),
                     ("waybill:cargo-activation-evidence", "absent-no-cargo-host-cache"),
                     ("waybill:go-transitive-source", "module-cache"),
                     ("waybill:build-inclusion", "not-needed"),
                     ("waybill:lifecycle-scope", "build")):
        d = copy.deepcopy(doc)
        d["components"][0].setdefault("properties", []).append({"name": key, "value": val})
        problems, notes = compare_masked(doc, d, ())
        report(f"{key} is a note", not problems and any(n.startswith(key) for n in notes))
    d = copy.deepcopy(doc)
    d["dependencies"].append({"ref": cs[0]["bom-ref"], "dependsOn": ["pkg:golang/x@v1"]})
    report("a new edge still fails", bool(compare_masked(doc, d, ())[0]))
    # Spec 1991: C340's shape change and a deps-dev element are notes; a
    # changed element is not.
    obj = {"cache": "cargo-registry-src", "fields": ["authors"]}
    a = copy.deepcopy(doc)
    a["components"][0].setdefault("properties", []).append({"name": C340, "value": json.dumps(obj)})
    b = copy.deepcopy(doc)
    b["components"][0].setdefault("properties", []).append({"name": C340, "value": json.dumps([obj])})
    problems, notes = compare_masked(a, b, ())
    report("C340 object to array is a note", not problems and any("shape" in n for n in notes))
    c = copy.deepcopy(doc)
    c["components"][0].setdefault("properties", []).append({"name": C340, "value": json.dumps(
        [obj, {"cache": "deps-dev", "fields": ["licenses"], "fetched": "2026-12-22T00:00:00Z"}])})
    problems, notes = compare_masked(b, c, ())
    report("a deps-dev C340 element is a note", not problems and any(n.startswith(C340 + " ") for n in notes))
    e = copy.deepcopy(doc)
    e["components"][0].setdefault("properties", []).append({"name": C340, "value": json.dumps(
        [{"cache": "cargo-registry-src", "fields": ["authors", "licenses"]}])})
    report("a changed C340 element still fails", bool(compare_masked(b, e, ())[0]))
    f = copy.deepcopy(c)
    for x in f["components"][0]["properties"]:
        if x["name"] == C340:
            x["value"] = x["value"].replace("2026-12-22T00:00:00Z", "2026-12-23T00:00:00Z")
    problems, notes = compare_masked(c, f, ())
    report("a changed deps-dev fetched is a note, not silent", not problems and any(n.startswith(C340 + " ") for n in notes))
    return 0 if ok else 1


def unmask(doc):
    doc = copy.deepcopy(doc)
    doc.pop("serialNumber", None)
    if isinstance(doc.get("metadata"), dict):
        doc["metadata"].pop("timestamp", None)
    # Spec 1989: only the timestamp; `creationInfo.creators` is compared.
    if isinstance(doc.get("creationInfo"), dict):
        doc["creationInfo"].pop("created", None)
    return doc


def purls_and_edges(doc):
    """CycloneDX only: the set of component purls and of (purl, purl) edges."""
    names = purl_of_ref(doc)
    purls = set(names.values())
    edges = {(names.get(d.get("ref"), d.get("ref")), names.get(t, t))
             for d in doc.get("dependencies") or [] for t in d.get("dependsOn") or []}
    return purls, edges


def subset(a, b):
    pa, ea = purls_and_edges(a)
    pb, eb = purls_and_edges(b)
    missing = sorted(pa - pb) + [f"{x} -> {y}" for x, y in sorted(ea - eb)]
    added = sorted(pb - pa) + [f"{x} -> {y}" for x, y in sorted(eb - ea)]
    return missing, added


def pair(pa, pb):
    a, b = unmask(json.load(open(pa))), unmask(json.load(open(pb)))
    problems, notes = compare_masked(a, b, ())
    print(f"{'DIFFERS' if problems else 'equal'} {pa} {pb}{': ' + '; '.join(problems) if problems else ''}")
    for n in notes:
        print(f"       {n}")
    return 1 if problems else 0


def subset_cmd(pa, pb):
    missing, added = subset(json.load(open(pa)), json.load(open(pb)))
    for m in missing:
        print(f"MISSING {m}")
    for x in added:
        print(f"added   {x}")
    print(f"# {len(missing)} missing, {len(added)} added", file=sys.stderr)
    return 1 if missing else 0


def subset_controls():
    ok = True
    path = f"{FIX}/catalog_facts/merged-archive.cdx.json"
    doc = json.loads(git("show", f"{BASE}:{path}"))
    cs = [c for c in doc["components"] if c.get("purl")]
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != cs[-1]["bom-ref"]]
    found = bool(subset(doc, d)[0])
    print(f"control subset: a removed component: {'reported' if found else 'MISSED'}")
    ok &= found
    d = copy.deepcopy(doc)
    d["components"].append({"bom-ref": "x", "purl": "pkg:generic/x@1", "name": "x"})
    found = not subset(doc, d)[0] and bool(subset(doc, d)[1])
    print(f"control subset: an added component is not missing: {'reported' if found else 'MISSED'}")
    ok &= found
    return ok


if __name__ == "__main__":
    if "--pair" in sys.argv:
        i = sys.argv.index("--pair")
        sys.exit(pair(sys.argv[i + 1], sys.argv[i + 2]))
    if "--subset" in sys.argv:
        i = sys.argv.index("--subset")
        sys.exit(subset_cmd(sys.argv[i + 1], sys.argv[i + 2]))
    if "--controls" in sys.argv:
        rc = controls()
        sys.exit(rc if subset_controls() else 1)
    sys.exit(main(survey="--survey" in sys.argv))
