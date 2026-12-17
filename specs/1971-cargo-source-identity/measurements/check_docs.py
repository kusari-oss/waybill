#!/usr/bin/env python3
"""Spec 1971 (T001): does a regenerated document differ from main's copy only
as research R10 predicts?

    check_docs.py <base.json> <branch.json>            exit 0 when they agree
    check_docs.py --predict <base.json> <out.json>     write the prediction alone

The base is main's committed document. The script classifies each `pkg:cargo`
component from the base alone:

- git crate (`waybill:source-type` `git`): the package URL gains `vcs_url`
  (the value is read from the branch document: the base does not hold the git
  URL), a `vcs` reference with that value appears, crates.io references and
  supplier `crates.io` go;
- workspace or path crate: crates.io references and supplier `crates.io` go;
- binary crate `?source=crates.io`: the qualifier and C272 go;
- binary crate with any other `?source=`: crates.io references and supplier go.

Then the transformed base and the branch are compared whole, after masking
serials and timestamps and replacing SPDX element identifiers (which derive
from a package URL) by the package URL. Lists are compared as multisets.
Run with `python3 -I -B`.
"""
import copy
import json
import re
import sys
import urllib.parse

CRATES_IO = "https://crates.io/"
C272 = "waybill:cargo-auditable-source"
SOURCE_TYPE = "waybill:source-type"
DOC_PREFIX = re.compile(r"https://waybill\.kusari\.dev/spdx3/doc-[^/\"]+")


def fmt(doc):
    if doc.get("bomFormat") == "CycloneDX":
        return "cdx"
    if "spdxVersion" in doc:
        return "spdx2"
    if "@graph" in doc:
        return "spdx3"
    raise SystemExit("not an SBOM")


def walk_dicts(x):
    if isinstance(x, dict):
        yield x
        for v in x.values():
            yield from walk_dicts(v)
    elif isinstance(x, list):
        for v in x:
            yield from walk_dicts(v)


def annotation_field(text):
    try:
        j = json.loads(text)
    except (TypeError, ValueError):
        return None, None
    if not isinstance(j, dict):
        return None, None
    return j.get("field"), j.get("value")


# --- per-format views: package URL of each package, and its source type -----

def cdx_packages(doc):
    """(component dict, purl) for every component, nested and metadata included."""
    for d in walk_dicts(doc):
        p = d.get("purl")
        if isinstance(p, str) and ("bom-ref" in d or "type" in d):
            yield d, p


def cdx_source_type(comp):
    for prop in comp.get("properties", []) or []:
        if prop.get("name") == SOURCE_TYPE:
            return prop.get("value")
    return None


def spdx2_purl(pkg):
    for r in pkg.get("externalRefs", []) or []:
        if r.get("referenceType") == "purl":
            return r.get("referenceLocator")
    return None


def spdx2_packages(doc):
    for pkg in doc.get("packages", []) or []:
        p = spdx2_purl(pkg)
        if p:
            yield pkg, p


def spdx2_source_type(pkg):
    for a in pkg.get("annotations", []) or []:
        f, v = annotation_field(a.get("comment"))
        if f == SOURCE_TYPE:
            return v
    return None


def spdx3_packages(doc):
    for el in doc.get("@graph", []):
        if el.get("type") == "software_Package" and el.get("software_packageUrl"):
            yield el, el["software_packageUrl"]


def spdx3_source_types(doc):
    out = {}
    for el in doc.get("@graph", []):
        if el.get("type") == "Annotation":
            f, v = annotation_field(el.get("statement"))
            if f == SOURCE_TYPE:
                out[el.get("subject")] = v
    return out


def packages(doc):
    f = fmt(doc)
    if f == "cdx":
        return [(c, p, cdx_source_type(c)) for c, p in cdx_packages(doc)]
    if f == "spdx2":
        return [(c, p, spdx2_source_type(c)) for c, p in spdx2_packages(doc)]
    st = spdx3_source_types(doc)
    return [(c, p, st.get(c.get("spdxId"))) for c, p in spdx3_packages(doc)]


# --- classification and renames ---------------------------------------------

def split(purl):
    """The URL before `?`, and its qualifiers decoded. Package-URL qualifier
    values are percent-encoded only: `+` is literal, so no form decoding."""
    head, _, query = purl.partition("?")
    query = query.split("#", 1)[0]
    quals = {}
    for pair in filter(None, query.split("&")):
        k, _, v = pair.partition("=")
        quals.setdefault(k, []).append(urllib.parse.unquote(v))
    return head, quals


def classify(purl, source_type):
    if not purl.startswith("pkg:cargo/"):
        return None
    _, q = split(purl)
    src = q.get("source", [None])[0]
    if src == "crates.io":
        return "binary-crates-io"
    if src is not None:
        return "binary-other"
    if source_type == "git":
        return "git"
    if source_type in ("workspace", "path"):
        return "workspace"
    return None


def renames(base, branch):
    """Old package URL -> (new URL, class, vcs value or None)."""
    branch_purls = {p for _, p, _ in packages(branch)}
    out = {}
    for _, p, st in packages(base):
        cls = classify(p, st)
        if cls is None or p in out:
            continue
        if cls == "binary-crates-io":
            out[p] = (split(p)[0], cls, None)
        elif cls == "git":
            head = split(p)[0]
            cands = [b for b in branch_purls if split(b)[0] == head and "vcs_url" in split(b)[1]]
            if len(cands) != 1:
                print(f"git crate {p}: {len(cands)} qualified URLs in the branch", file=sys.stderr)
                out[p] = (p, cls, None)
                continue
            vcs = split(cands[0])[1]["vcs_url"][0]
            out[p] = (cands[0], cls, vcs)
        else:
            out[p] = (p, cls, None)
    return out


def replace_strings(x, table):
    """Replace a string equal to a key, or a nested CycloneDX `bom-ref`
    (`<url>#<parent bom-ref>`) whose parts are keys."""
    if isinstance(x, dict):
        return {k: replace_strings(v, table) for k, v in x.items()}
    if isinstance(x, list):
        return [replace_strings(v, table) for v in x]
    if isinstance(x, str):
        if x in table:
            return table[x]
        if "#" in x and table:
            parts = x.split("#")
            if any(p in table for p in parts):
                return "#".join(table.get(p, p) for p in parts)
        return x
    return x


# --- the predicted edits -----------------------------------------------------

def drop_crates_io_refs_cdx(comp):
    refs = comp.get("externalReferences")
    if refs is None:
        return
    keep = [r for r in refs if not str(r.get("url", "")).startswith(CRATES_IO)]
    if keep:
        comp["externalReferences"] = keep
    else:
        del comp["externalReferences"]


def predict(base, branch):
    doc = copy.deepcopy(base)
    table = renames(base, branch)
    by_new = {new: (cls, vcs) for _, (new, cls, vcs) in table.items()}
    doc = replace_strings(doc, {old: new for old, (new, _, _) in table.items() if old != new})
    f = fmt(doc)
    if f == "cdx":
        for comp, p in list(cdx_packages(doc)):
            cls, vcs = by_new.get(p, (None, None))
            if cls in ("git", "workspace", "binary-other"):
                drop_crates_io_refs_cdx(comp)
                if comp.get("supplier") == {"name": "crates.io"}:
                    del comp["supplier"]
            if cls == "git" and vcs:
                comp.setdefault("externalReferences", []).append({"type": "vcs", "url": vcs})
            if cls == "binary-crates-io":
                props = [x for x in comp.get("properties", []) if not (x.get("name") == C272 and x.get("value") == "crates.io")]
                comp["properties"] = props
    elif f == "spdx2":
        for pkg, p in list(spdx2_packages(doc)):
            cls, vcs = by_new.get(p, (None, None))
            if cls in ("git", "workspace", "binary-other"):
                pkg["externalRefs"] = [r for r in pkg.get("externalRefs", []) if not str(r.get("referenceLocator", "")).startswith(CRATES_IO)]
                if pkg.get("supplier") == "Organization: crates.io":
                    del pkg["supplier"]
            if cls == "git" and vcs:
                pkg.setdefault("externalRefs", []).append({"referenceCategory": "OTHER", "referenceLocator": vcs, "referenceType": "vcs"})
            if cls == "binary-crates-io":
                pkg["annotations"] = [a for a in pkg.get("annotations", []) if annotation_field(a.get("comment")) != (C272, "crates.io")]
                if not pkg["annotations"]:
                    del pkg["annotations"]
    else:
        orgs = {el["spdxId"]: el.get("name") for el in doc["@graph"] if el.get("type") == "Organization"}
        drop_subjects = set()
        for el, p in list(spdx3_packages(doc)):
            cls, vcs = by_new.get(p, (None, None))
            if cls in ("git", "workspace", "binary-other"):
                for k in ("software_homePage", "software_downloadLocation"):
                    if str(el.get(k, "")).startswith(CRATES_IO):
                        del el[k]
                if orgs.get(el.get("suppliedBy")) == "crates.io":
                    del el["suppliedBy"]
            if cls == "git" and vcs:
                el["software_sourceInfo"] = vcs
            if cls == "binary-crates-io":
                drop_subjects.add(el["spdxId"])
        doc["@graph"] = [
            el for el in doc["@graph"]
            if not (el.get("type") == "Annotation" and el.get("subject") in drop_subjects
                    and annotation_field(el.get("statement")) == (C272, "crates.io"))
        ]
        text = json.dumps(doc)
        doc["@graph"] = [
            el for el in doc["@graph"]
            if not (el.get("type") == "Organization" and el.get("name") == "crates.io"
                    and text.count(json.dumps(el["spdxId"])) == 1)
        ]
    return doc, table


# --- normalisation and comparison -------------------------------------------

MASK_KEYS = {"serialNumber", "timestamp", "created", "documentNamespace", "annotationDate"}


def normalise(doc):
    f = fmt(doc)
    doc = copy.deepcopy(doc)
    ids = {}
    if f == "spdx2":
        for pkg, p in spdx2_packages(doc):
            ids[pkg["SPDXID"]] = "PKG:" + p
    elif f == "spdx3":
        for el, p in spdx3_packages(doc):
            ids[el["spdxId"]] = "PKG:" + p
    doc = replace_strings(doc, ids)
    if f == "spdx3":
        for el in doc["@graph"]:
            if el.get("type") in ("Annotation", "Relationship", "LifecycleScopedRelationship"):
                el.pop("spdxId", None)
    text = DOC_PREFIX.sub("DOC", json.dumps(doc))
    doc = json.loads(text)

    def mask(x):
        if isinstance(x, dict):
            return {k: ("<masked>" if k in MASK_KEYS else mask(v)) for k, v in x.items()}
        if isinstance(x, list):
            return sorted((mask(v) for v in x), key=lambda v: json.dumps(v, sort_keys=True))
        return x
    return mask(doc)


def diff(a, b, path="$", out=None):
    out = [] if out is None else out
    if type(a) is not type(b):
        out.append(f"{path}: {json.dumps(a)[:200]} != {json.dumps(b)[:200]}")
    elif isinstance(a, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a:
                out.append(f"{path}.{k}: only in branch: {json.dumps(b[k])[:200]}")
            elif k not in b:
                out.append(f"{path}.{k}: only in prediction: {json.dumps(a[k])[:200]}")
            else:
                diff(a[k], b[k], f"{path}.{k}", out)
    elif isinstance(a, list):
        sa = [json.dumps(v, sort_keys=True) for v in a]
        sb = [json.dumps(v, sort_keys=True) for v in b]
        for v in sorted(set(sa) - set(sb)):
            out.append(f"{path}[]: only in prediction: {v[:300]}")
        for v in sorted(set(sb) - set(sa)):
            out.append(f"{path}[]: only in branch: {v[:300]}")
        if sorted(sa) != sorted(sb) and set(sa) == set(sb):
            out.append(f"{path}[]: multiplicity differs")
    elif a != b:
        out.append(f"{path}: {json.dumps(a)[:200]} != {json.dumps(b)[:200]}")
    return out


def main(argv):
    if argv[:1] == ["--predict"]:
        base = json.load(open(argv[1]))
        branch = json.load(open(argv[2])) if len(argv) > 3 else base
        doc, _ = predict(base, branch)
        json.dump(doc, open(argv[-1], "w"), indent=2, sort_keys=True)
        return 0
    base = json.load(open(argv[0]))
    branch = json.load(open(argv[1]))
    predicted, table = predict(base, branch)
    changed = {k: v for k, v in table.items()}
    differences = diff(normalise(predicted), normalise(branch))
    print(f"{argv[1]}: {len(changed)} cargo components predicted to change, {len(differences)} differences")
    for d in differences:
        print("  " + d)
    return 1 if differences else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
