"""Spec 1968 FR-008: every committed document change is a predicted one.

    git diff --name-only <base> -- 'waybill-cli/tests/fixtures' \
      | python3 -I -B specs/1968-cdx-validity-fixes/measurements/check_diff.py <base> <spdx-1.6.schema.json> <spdx-1.7.schema.json>

For each changed file, reads the base version (`git show <base>:<path>`) and
applies `predictions.md`'s three transformations to it:
- US1: rename Gradle `group:artifact` Maven components and their CPEs;
- US2: move unlisted `license.id`s to `license.name`;
- US3: remove the root's `components[]` twin, appending its missing properties.

It then compares the result with the working copy. A non-CycloneDX file must be
byte-identical. Prints every difference; exits non-zero if any. `--control`
instead applies three unpredicted edits to a predicted document and requires
each to be reported.
"""
import copy, json, pathlib, subprocess, sys


def lists(p16, p17):
    return {"1.6": set(json.loads(pathlib.Path(p16).read_text())["enum"]),
            "1.7": set(json.loads(pathlib.Path(p17).read_text())["enum"])}


def walk_components(doc):
    out, stack = [], []
    if isinstance(doc.get("metadata", {}).get("component"), dict):
        stack.append(doc["metadata"]["component"])
    stack.extend(doc.get("components") or [])
    while stack:
        c = stack.pop()
        if isinstance(c, dict):
            out.append(c)
            stack.extend(c.get("components") or [])
    return out


def us1(doc):
    for c in walk_components(doc):
        name, purl = c.get("name", ""), c.get("purl", "")
        if not purl.startswith("pkg:maven/") or ":" not in name:
            continue
        group, artifact = name.split(":", 1)
        c["name"] = artifact
        old = f"{group}\\:{artifact}"
        if isinstance(c.get("cpe"), str):
            c["cpe"] = c["cpe"].replace(old, artifact)
        for p in c.get("properties") or []:
            if p.get("name") == "waybill:cpe-candidates":
                vals = json.loads(p["value"])
                p["value"] = json.dumps([v.replace(old, artifact) for v in vals], separators=(",", ":"))


def us2(doc, allowed):
    for c in walk_components(doc):
        for entry in c.get("licenses") or []:
            lic = entry.get("license")
            if isinstance(lic, dict) and "id" in lic and lic["id"] not in allowed:
                lic["name"] = lic.pop("id")
                # keep key order: name first, as the writer emits it
                entry["license"] = {"name": lic.pop("name"), **lic}


def prop(c, name):
    return next((p for p in c.get("properties") or [] if p.get("name") == name), None)


def us3(doc):
    root = doc.get("metadata", {}).get("component")
    if not isinstance(root, dict) or "bom-ref" not in root:
        return
    twins = [c for c in doc.get("components") or [] if c.get("bom-ref") == root["bom-ref"]]
    if not twins:
        return
    twin = twins[0]
    doc["components"] = [c for c in doc["components"] if c is not twin]
    have = {p.get("name") for p in root.get("properties") or []}
    for p in twin.get("properties") or []:
        if p.get("name") not in have:
            root.setdefault("properties", []).append(p)
    # Follow-on: the subject carries the twin's evidence and its own role.
    if "evidence" not in root and "evidence" in twin:
        root["evidence"] = twin["evidence"]
    role, twin_role = prop(root, "waybill:component-role"), prop(twin, "waybill:component-role")
    if role is not None and twin_role is not None:
        role["value"] = twin_role["value"]


def accept_subject_follow_on(predicted_doc, new_doc):
    """Where no twin was removed, the subject may gain `evidence` holding only
    an `identity` whose first entry is about the purl, and a synthesized
    workspace root's role may become `workspace-root`. Copy exactly those into
    the prediction when the new document has that shape; anything else stays a
    difference."""
    pr = predicted_doc.get("metadata", {}).get("component")
    nr = new_doc.get("metadata", {}).get("component")
    if not isinstance(pr, dict) or not isinstance(nr, dict):
        return
    ev = nr.get("evidence")
    if "evidence" not in pr and isinstance(ev, dict) and set(ev) == {"identity"} \
            and ev["identity"] and ev["identity"][0].get("field") == "purl" \
            and prop(pr, "waybill:component-role") is not None:
        pr["evidence"] = ev
    pp, np_ = prop(pr, "waybill:component-role"), prop(nr, "waybill:component-role")
    if pp is not None and np_ is not None and pp["value"] == "main-module" and np_["value"] == "workspace-root":
        pp["value"] = "workspace-root"


def predicted(base, allowed):
    doc = copy.deepcopy(base)
    us1(doc)
    us2(doc, allowed.get(doc.get("specVersion"), set()))
    us3(doc)
    return doc


def differences(a, b, path="$"):
    if type(a) is not type(b):
        return [f"{path}: {json.dumps(a)[:120]} != {json.dumps(b)[:120]}"]
    if isinstance(a, dict):
        out = []
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                out.append(f"{path}.{k}: only in {'new' if k in b else 'predicted'}")
            else:
                out += differences(a[k], b[k], f"{path}.{k}")
        return out
    if isinstance(a, list):
        if len(a) != len(b):
            return [f"{path}: length {len(a)} predicted, {len(b)} new"]
        return [d for i, (x, y) in enumerate(zip(a, b)) for d in differences(x, y, f"{path}[{i}]")]
    return [] if a == b else [f"{path}: {json.dumps(a)[:120]} predicted, {json.dumps(b)[:120]} new"]


def check(path, base_text, new_text, allowed):
    if not path.endswith(".json"):
        return [] if base_text == new_text else [f"{path}: not JSON and changed"]
    base, new = json.loads(base_text), json.loads(new_text)
    if not isinstance(base, dict) or base.get("bomFormat") != "CycloneDX":
        return [] if base == new else [f"{path}: not CycloneDX and changed"]
    want = predicted(base, allowed)
    accept_subject_follow_on(want, new)
    return [f"{path}: {d}" for d in differences(want, new)]


def main():
    base_rev, p16, p17 = sys.argv[1], sys.argv[2], sys.argv[3]
    allowed = lists(p16, p17)
    control = "--control" in sys.argv
    findings, n = [], 0
    for line in sys.stdin:
        path = line.strip()
        if not path:
            continue
        n += 1
        base_text = subprocess.run(["git", "show", f"{base_rev}:{path}"], capture_output=True, text=True, check=True).stdout
        new_text = pathlib.Path(path).read_text()
        if control:
            new = json.loads(new_text)
            comps = [c for c in new.get("components") or [] if isinstance(c, dict)]
            edits = {
                "a name changed elsewhere": lambda d: d["components"][-1].__setitem__("name", "waybill-fixture-renamed"),
                "an unpredicted license.id change": lambda d: d["components"][-1].__setitem__(
                    "licenses", [{"license": {"name": "MIT", "acknowledgement": "declared"}}]),
                "a component removed": lambda d: d["components"].pop(0),
            }
            for label, edit in edits.items():
                if not comps:
                    continue
                d = copy.deepcopy(new)
                edit(d)
                found = check(path, base_text, json.dumps(d), allowed)
                print(f"control {label}: {'reported' if found else 'MISSED'} ({path})")
                if not found:
                    findings.append(f"control missed: {label} in {path}")
            continue
        findings += check(path, base_text, new_text, allowed)
    for f in findings:
        print(f)
    print(f"{n} changed files checked, {len(findings)} unpredicted differences")
    sys.exit(1 if findings else 0)


if __name__ == "__main__":
    main()
