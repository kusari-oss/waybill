"""Spec 1965 T006: committed documents change only as predicted.

Run from the repository root:
    python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/check_diff.py [--self-test] [--expect FILE]

Compares every tracked JSON file under waybill-cli/tests/fixtures at the
base (2f1e01b7, read with `git archive`) with the working copy. Research R12
predicts no committed document changes: no committed document holds a
fingerprint match today, and the pin moves C332 only where the golden mask
drops it. So every changed file is reported with the JSON paths that differ.

`--expect FILE`: a JSON file mapping fixture paths to the JSON paths each is
predicted to change (T037/T041 record them there). A changed file is a
finding unless it is listed and differs only at the listed paths.

`--self-test`: two controls on in-memory copies, each of which must be
reported: a component's name changed, and a whole unrelated file changed.
"""

import copy
import io
import json
import pathlib
import subprocess
import sys
import tarfile

BASE = "2f1e01b7"
FIX = "waybill-cli/tests/fixtures"


def base_files():
    data = subprocess.run(["git", "archive", "--format=tar", BASE, FIX], capture_output=True, check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(data)) as t:
        return {m.name: t.extractfile(m).read() for m in t.getmembers() if m.isfile() and m.name.endswith(".json")}


def diffs(a, b, path="$"):
    """JSON paths at which `a` and `b` differ."""
    if type(a) is not type(b):
        return [path]
    if isinstance(a, dict):
        out = []
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                out.append(f"{path}.{k}")
            else:
                out += diffs(a[k], b[k], f"{path}.{k}")
        return out
    if isinstance(a, list):
        if len(a) != len(b):
            return [f"{path}[len {len(a)}->{len(b)}]"]
        out = []
        for i, (x, y) in enumerate(zip(a, b)):
            out += diffs(x, y, f"{path}[{i}]")
        return out
    return [] if a == b else [path]


def check(base, current, expect):
    problems = []
    for path in sorted(set(base) | set(current)):
        if path not in base or path not in current:
            problems.append(f"{path}: added or removed")
            continue
        if base[path] == current[path]:
            continue
        try:
            d = diffs(json.loads(base[path]), json.loads(current[path]))
        except ValueError:
            problems.append(f"{path}: not JSON on one side")
            continue
        allowed = set(expect.get(path, []))
        extra = [x for x in d if x not in allowed]
        if extra:
            problems.append(f"{path}: {len(extra)} unpredicted difference(s), first {extra[:3]}")
    return problems


def tracked_current():
    names = subprocess.run(["git", "ls-files", f"{FIX}/*.json"], capture_output=True, text=True, check=True).stdout.split()
    return {n: pathlib.Path(n).read_bytes() for n in names if pathlib.Path(n).exists()}


def self_test(base):
    path = next(p for p, b in sorted(base.items()) if b'"components"' in b and b'"bomFormat"' in b)
    other = next(p for p in sorted(base) if p != path)
    doc = json.loads(base[path])
    changed = copy.deepcopy(doc)
    changed["components"][0]["name"] = changed["components"][0].get("name", "") + "-changed"
    r1 = check({path: base[path]}, {path: json.dumps(changed).encode()}, {})
    od = json.loads(base[other])
    od = dict(od, waybill_1965_control=1) if isinstance(od, dict) else od + [1] if isinstance(od, list) else [od]
    r2 = check({other: base[other]}, {other: json.dumps(od).encode()}, {})
    for name, r in (("a component's name changed", r1), ("an unrelated file changed", r2)):
        print(f"control {name}: {'reported' if r else 'NOT REPORTED'}")
    return bool(r1) and bool(r2)


def main():
    args = sys.argv[1:]
    base = base_files()
    if "--self-test" in args:
        return 0 if self_test(base) else 1
    expect = {}
    if "--expect" in args:
        expect = json.loads(pathlib.Path(args[args.index("--expect") + 1]).read_text())
    problems = check(base, tracked_current(), expect)
    for p in problems:
        print(p)
    print(f"compared {len(base)} base files; {len(problems)} finding(s)")
    return 0 if not problems else 1


if __name__ == "__main__":
    sys.exit(main())
