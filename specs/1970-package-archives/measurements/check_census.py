"""Spec 1970 (T031): compare census-1963 documents at main and at the branch.

Usage: python3 -I -B check_census.py <main-dir> <branch-dir> <cellar_predictions.json>

Each directory holds the census artifacts (`macos/`, `linux/`, `windows/`), one
CycloneDX document per scanned root. The Homebrew Cellar document
(`macos/waybill-brew-cellar.cdx.json`) must differ from main's exactly as
T002 predicted; every other document must equal main's apart from its serial
number and timestamps. Before checking, five controls are applied to the
branch's Cellar document and each must be reported.
"""
import copy, json, pathlib, re, sys

CELLAR = "macos/waybill-brew-cellar.cdx.json"


def walk(doc):
    stack = [doc.get("metadata", {}).get("component")] + list(doc.get("components", []))
    while stack:
        c = stack.pop()
        if not c:
            continue
        yield c
        stack.extend(c.get("components", []))


def prop(c, name):
    return next((p["value"] for p in c.get("properties", []) if p["name"] == name), None)


def own(c):
    return {k: v for k, v in c.items() if k != "components"}


def by_ref(doc):
    return {c["bom-ref"]: own(c) for c in walk(doc) if "bom-ref" in c}


def masked(doc):
    d = copy.deepcopy(doc)
    d.pop("serialNumber", None)
    d.get("metadata", {}).pop("timestamp", None)
    return d


def licence_ids(c):
    return [l.get("license", {}).get("id") or l.get("expression") or l.get("license", {}).get("name")
            for l in c.get("licenses", [])]


def check_cellar(main, branch, pred):
    problems = []
    removed = set(pred["removed"])
    gem_rows = {r["installed"]: r for r in pred["gems"]}
    m, b = by_ref(main), by_ref(branch)
    m_root, b_root = main["metadata"]["component"]["bom-ref"], branch["metadata"]["component"]["bom-ref"]

    # Removed, and nothing else removed or added (the root aside).
    for r in removed:
        if r in b:
            problems.append(f"predicted removed, still present: {r}")
    extra_gone = set(m) - set(b) - removed - {m_root}
    if extra_gone:
        problems.append(f"removed but not predicted: {sorted(extra_gone)[:5]}")
    added = set(b) - set(m) - {b_root}
    if added:
        problems.append(f"added: {sorted(added)[:5]}")

    # The root.
    props = {p["name"]: p["value"] for p in branch["metadata"].get("properties", [])}
    h = json.loads(props.get("waybill:root-selection-heuristic", "{}"))
    if h.get("heuristic") != pred["root"]["after_heuristic"]:
        problems.append(f"root heuristic {h}")
    if b_root.startswith("pkg:gem/") or b_root in m:
        problems.append(f"root is {b_root}")
    deps = {d["ref"]: d.get("dependsOn", []) for d in branch["dependencies"]}
    if sorted(deps.get(b_root, [])) != pred["root_depends_on_after"]:
        got, want = set(deps.get(b_root, [])), set(pred["root_depends_on_after"])
        problems.append(f"root targets differ: +{sorted(got - want)[:5]} -{sorted(want - got)[:5]}")

    # The merged gems.
    for purl, row in gem_rows.items():
        c = b.get(purl)
        if c is None:
            problems.append(f"missing {purl}")
            continue
        files = json.loads(prop(c, "waybill:source-files") or "[]")
        if not any(f.endswith(row["cache_path"].split("!")[0]) for f in files):
            problems.append(f"{purl}: no .gem source in {files}")
        hashes = [(h["alg"], h["content"]) for h in c.get("hashes", [])]
        if hashes != [("SHA-256", row["sha256"]), ("SHA-512", row["sha512"])]:
            problems.append(f"{purl}: hashes {hashes}")
        if licence_ids(c) != row["licenses"]:
            problems.append(f"{purl}: licences {licence_ids(c)} != {row['licenses']}")
        skip = ("hashes", "licenses", "properties", "evidence") + (("type",) if purl == "pkg:gem/resolv-replace@0.1.1" else ())
        rest = {k: v for k, v in c.items() if k not in skip}
        main_rest = {k: v for k, v in m[purl].items() if k not in skip}
        if purl == "pkg:gem/resolv-replace@0.1.1" and c.get("type") != "library":
            problems.append(f"{purl}: type {c.get('type')}, not library")
        if rest != main_rest:
            problems.append(f"{purl}: other fields changed")
        props_b = {p["name"]: p["value"] for p in c.get("properties", []) if p["name"] != "waybill:source-files"}
        props_m = {p["name"]: p["value"] for p in m[purl].get("properties", []) if p["name"] != "waybill:source-files"}
        if purl == "pkg:gem/resolv-replace@0.1.1":
            props_m.pop("waybill:component-role", None)
            props_m.pop("waybill:workspace-member", None)
        if props_b != props_m:
            problems.append(f"{purl}: properties {set(props_b.items()) ^ set(props_m.items())}")

    # No other component names a cached gem (Strict Boundary 5).
    gem_files = {r["archive"] for r in pred["gems"]}
    for ref, c in b.items():
        if ref in gem_rows:
            continue
        text = json.dumps(c)
        hit = [g for g in gem_files if g in text]
        if hit:
            problems.append(f"{ref} names {hit[:2]}")

    # Every other component unchanged, edges included (refs to removed dropped).
    for ref, c in b.items():
        if ref in gem_rows or ref == b_root:
            continue
        if m.get(ref) != c:
            problems.append(f"changed: {ref}")
    m_deps = {d["ref"]: [x for x in d.get("dependsOn", []) if x not in removed] for d in main["dependencies"]
              if d["ref"] not in removed and d["ref"] != m_root}
    b_deps = {d["ref"]: d.get("dependsOn", []) for d in branch["dependencies"] if d["ref"] != b_root}
    for ref in set(m_deps) | set(b_deps):
        if sorted(m_deps.get(ref, [])) != sorted(b_deps.get(ref, [])):
            problems.append(f"edges of {ref}")

    # Graph completeness: the verdict and every reason but the unreachable count.
    mp = {p["name"]: p["value"] for p in main["metadata"].get("properties", [])}
    if props.get("waybill:graph-completeness") != pred["graph_completeness"]:
        problems.append(f"graph completeness {props.get('waybill:graph-completeness')}")
    count = re.compile(r"(\d+) component\(s\) not reachable")
    got = count.search(props.get("waybill:graph-completeness-reason", ""))
    lo, hi = pred["unreachable_after_bounds"]
    if not got or not lo <= int(got.group(1)) <= hi:
        problems.append(f"unreachable count {got and got.group(1)} outside [{lo}, {hi}]")
    if count.sub("N", props.get("waybill:graph-completeness-reason", "")) != count.sub("N", pred["graph_completeness_reason"]):
        problems.append("graph completeness reasons other than the count changed")

    # Compositions, with removed refs and the roots dropped.
    def norm(comps, root):
        out = []
        for c in comps or []:
            c = copy.deepcopy(c)
            for k in ("assemblies", "dependencies"):
                if k in c:
                    c[k] = sorted(x for x in c[k] if x not in removed and x not in (root, m_root, b_root))
            out.append(c)
        return sorted(out, key=json.dumps)
    if norm(main.get("compositions"), m_root) != norm(branch.get("compositions"), b_root):
        problems.append("compositions changed beyond the removed components")
    return problems


def check_other(main, branch):
    return [] if masked(main) == masked(branch) else ["differs beyond serial and timestamps"]


def controls(branch, pred):
    """Each mutation of the branch's Cellar document must be reported."""
    row = pred["gems"][0]
    out = {}
    d = copy.deepcopy(branch)
    d["components"] = [c for c in d["components"] if c.get("bom-ref") != pred["root"]["losers"][0]]
    out["an unpredicted removal"] = d
    d = copy.deepcopy(branch)
    for c in walk(d):
        if c.get("bom-ref") == row["installed"]:
            for p in c["properties"]:
                if p["name"] == "waybill:source-files":
                    p["value"] = json.dumps([f for f in json.loads(p["value"]) if not f.endswith(".gem")])
    out["a merged gem without its .gem source"] = d
    d = copy.deepcopy(branch)
    for c in walk(d):
        if c.get("bom-ref") == row["installed"]:
            c["licenses"] = [{"license": {"acknowledgement": "declared", "id": "MIT"}}]
    out["a wrong licence"] = d
    d = copy.deepcopy(branch)
    for p in d["metadata"]["properties"]:
        if p["name"] == "waybill:root-selection-heuristic":
            p["value"] = json.dumps({"confidence": 0.7, "heuristic": "ecosystem-priority"})
    out["a root other than the placeholder"] = d
    d = copy.deepcopy(branch)
    d["components"].append({"bom-ref": "file-tier-x", "type": "file", "name": row["cache_path"].split("!")[0]})
    out["a file-tier component naming a .gem"] = d
    return out


if __name__ == "__main__":
    main_dir, branch_dir, pred = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), json.load(open(sys.argv[3]))
    m = json.load(open(main_dir / CELLAR)); b = json.load(open(branch_dir / CELLAR))
    for name, doc in controls(b, pred).items():
        assert check_cellar(m, doc, pred), f"control not reported: {name}"
    print("controls: 5 of 5 reported")
    failures = 0
    for problem in check_cellar(m, b, pred):
        failures += 1; print(f"CELLAR: {problem}")
    others = sorted(p.relative_to(main_dir) for p in main_dir.rglob("*.cdx.json") if str(p.relative_to(main_dir)) != CELLAR)
    for rel in others:
        bp = branch_dir / rel
        if not bp.exists():
            failures += 1; print(f"{rel}: missing at the branch"); continue
        for problem in check_other(json.load(open(main_dir / rel)), json.load(open(bp))):
            failures += 1; print(f"{rel}: {problem}")
    print(f"Cellar and {len(others)} other documents checked; {failures} problem(s)")
    sys.exit(1 if failures else 0)
