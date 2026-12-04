"""Run-time test discovery scripts in an installed tree (waybill #1574, option B).

Usage: python3 -I -B catch_discovery.py <root> <out.json>

For every CTestTestfile.cmake under <root> that contains `include(`:
- each `include()` argument, resolved against the CTest file's directory;
- each included script's text, with the script's own target name replaced by
  `<T>` so identical shapes collapse; distinct shapes are kept with counts;
- every `TEST_EXECUTABLE` argument found in a script, verbatim;
- the executable name: the last path segment of `TEST_EXECUTABLE`. The
  script's file name carries a hash suffix (`RTC-b12d07c_include.cmake` for
  `RTC`), so it is not the executable's name. Shapes collapse with both the
  script's name and the executable's replaced (`<S>`, `<E>`);
- whether a regular file of that name exists in the CTest file's directory
  tree, and whether it is ELF.
Also: every regular file under each such CTest file's directory, with size
and whether it is ELF. Reads files only; runs nothing; does not evaluate CMake.
"""

import collections
import datetime
import hashlib
import json
import os
import re
import sys

INCLUDE = re.compile(r"^\s*include\s*\(\s*\"?([^\")\s]+)\"?\s*\)", re.M | re.I)


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def is_elf(p):
    try:
        with open(p, "rb") as f:
            return f.read(4) == b"\x7fELF"
    except OSError:
        return False


def main(root, out):
    files = []
    for d, dirs, fs in os.walk(root, followlinks=False):
        dirs.sort()
        if "CTestTestfile.cmake" in fs:
            files.append(os.path.join(d, "CTestTestfile.cmake"))
    ctests = []
    shapes = collections.Counter()
    shape_examples = {}
    for ct in files:
        text = open(ct, errors="replace").read()
        incs = INCLUDE.findall(text)
        if not incs:
            continue
        base = os.path.dirname(ct)
        entry = {"ctest": os.path.relpath(ct, root), "sha256": sha256(ct), "includes": []}
        for inc in incs:
            p = inc if os.path.isabs(inc) else os.path.normpath(os.path.join(base, inc))
            rec = {"include": inc, "exists": os.path.isfile(p)}
            m = re.match(r"(.+?)_include\.cmake$", os.path.basename(inc))
            script = m.group(1) if m else None
            target = None
            if rec["exists"]:
                s = open(p, errors="replace").read()
                rec["sha256"] = sha256(p)
                rec["test_executable_args"] = re.findall(r"TEST_EXECUTABLE\s+([^\s)]+)", s)
                if len(rec["test_executable_args"]) == 1:
                    target = rec["test_executable_args"][0].rstrip("/").rsplit("/", 1)[-1]
                norm = s.replace(script, "<S>") if script else s
                norm = re.sub(r"(?<![A-Za-z0-9_])" + re.escape(target) + r"(?![A-Za-z0-9_])", "<E>", norm) if target else norm
                shapes[norm] += 1
                shape_examples.setdefault(norm, os.path.relpath(p, root))
            rec["script"] = script
            rec["target"] = target
            if target:
                hits = []
                for d, _, fs in os.walk(base):
                    if target in fs:
                        q = os.path.join(d, target)
                        if os.path.isfile(q) and not os.path.islink(q):
                            hits.append({"path": os.path.relpath(q, root), "elf": is_elf(q), "size": os.path.getsize(q)})
                rec["executables_named_target"] = hits
            entry["includes"].append(rec)
        listing = []
        for d, _, fs in os.walk(base):
            for f in sorted(fs):
                q = os.path.join(d, f)
                if os.path.isfile(q) and not os.path.islink(q):
                    listing.append({"path": os.path.relpath(q, root), "elf": is_elf(q), "size": os.path.getsize(q)})
        entry["files"] = listing
        ctests.append(entry)
    res = {
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "probe_sha256": sha256(os.path.abspath(__file__)),
        "ctest_files_with_include": len(ctests),
        "distinct_script_shapes": [{"count": n, "example": shape_examples[t], "text": t} for t, n in shapes.most_common()],
        "ctests": ctests,
    }
    with open(out, "w") as f:
        json.dump(res, f, indent=1, sort_keys=True)
        f.write("\n")
    for c in ctests:
        incs = c["includes"]
        found = sum(1 for i in incs if i.get("executables_named_target"))
        elf = sum(1 for x in c["files"] if x["elf"])
        print(f"{c['ctest']}: {len(incs)} includes, {sum(i['exists'] for i in incs)} scripts present, "
              f"{found} with an executable named after the target; {len(c['files'])} files, {elf} ELF")
    print(f"distinct script shapes: {len(shapes)} ({', '.join(str(n) for n in shapes.values())})")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
