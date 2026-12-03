"""Census of public-API symbols in ELF files (spec 1685, research R1).

Usage:
    python3 -I -B fingerprints.py --api <api-dir> --existing <existing7.json> \
        --root <label>=<dir> [--root ...] --out <out.json> [--jobs N]

Reads every regular ELF file under each root (symbolic links are not
followed and not counted) through `readelf` only: `--dyn-syms -W` for the
dynamic symbol table, `-d -W` for the soname. No waybill code is used: an
instrument must not share code with what it measures.

For every ELF file with any overlap, it records:
- `root`, `path` (relative to the root), `soname`, `e_type`;
- `versions`: the symbol version names on symbols the file defines;
- `libs`: per library in `<api-dir>/<slug>.txt`, the pinned API symbols the
  file defines (`defined`, names listed when there are 3 or more) and the
  number it only imports (`imported`);
- `existing7`: per existing fingerprint the file matches under today's rule
  (any `.dynsym` entry, imports included, at least `required`), how many of
  its symbols are defined and whether it would match on defined symbols only.

The header records the date, this script's sha256 and every input's sha256.
"""

import argparse
import concurrent.futures
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys

LIST_FLOOR = 3  # names are listed for a library at or above this many defined

SYM_LINE = re.compile(
    r"^\s*\d+:\s+[0-9a-fA-F]+\s+\S+\s+(\S+)\s+(\S+)\s+\S+\s+(\S+)\s+(\S+)"
)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def is_elf(path):
    try:
        with open(path, "rb") as f:
            return f.read(4) == b"\x7fELF"
    except OSError:
        return False


def readelf(args, path):
    r = subprocess.run(["readelf", *args, path], capture_output=True, text=True, errors="replace")
    return r.stdout


def dynsyms(path):
    """(defined names, undefined names, version names on defined symbols)."""
    defined, undefined, versions = set(), set(), set()
    for line in readelf(["--dyn-syms", "-W"], path).splitlines():
        m = SYM_LINE.match(line)
        if not m:
            continue
        _type, bind, ndx, name = m.groups()
        if bind not in ("GLOBAL", "WEAK", "GNU_UNIQUE"):
            continue
        version = None
        if "@" in name:
            name, _, version = name.partition("@")
            version = version.lstrip("@")
            # readelf may append " (N)" for hidden versions.
            version = version.split(" ")[0]
        if not name:
            continue
        if ndx == "UND":
            undefined.add(name)
        else:
            defined.add(name)
            if version:
                versions.add(version)
    return defined, undefined, versions


def header_info(path):
    soname = None
    for line in readelf(["-d", "-W"], path).splitlines():
        if "(SONAME)" in line:
            m = re.search(r"\[(.*)\]", line)
            soname = m.group(1) if m else None
    e_type = None
    for line in readelf(["-h", "-W"], path).splitlines():
        if line.strip().startswith("Type:"):
            e_type = line.split(":", 1)[1].strip().split(" ")[0]
    return soname, e_type


def probe(job):
    label, root, rel, apis, existing = job
    path = os.path.join(root, rel)
    defined, undefined, versions = dynsyms(path)
    rec = {"root": label, "path": rel}
    libs = {}
    for slug, api in apis.items():
        d = defined & api
        u = (undefined & api) - defined
        if not d and not u:
            continue
        entry = {"defined": len(d), "imported": len(u)}
        if len(d) >= LIST_FLOOR:
            entry["defined_names"] = sorted(d)
        libs[slug] = entry
    ex = {}
    for fp in existing:
        syms = set(fp["symbols"])
        any_count = len(syms & (defined | undefined))
        if any_count >= fp["required"]:
            def_count = len(syms & defined)
            ex[fp["library"]] = {
                "any": any_count,
                "defined": def_count,
                "matches_on_defined": def_count >= fp["required"],
            }
    if not libs and not ex:
        return None
    rec["soname"], rec["e_type"] = header_info(path)
    rec["versions"] = sorted(versions)
    rec["libs"] = libs
    if ex:
        rec["existing7"] = ex
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--api", required=True)
    ap.add_argument("--existing", required=True)
    ap.add_argument("--root", action="append", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    a = ap.parse_args()

    inputs = {}
    apis = {}
    for name in sorted(os.listdir(a.api)):
        if name.endswith(".txt"):
            p = os.path.join(a.api, name)
            inputs[f"api/{name}"] = sha256_file(p)
            apis[name[:-4]] = {l.strip() for l in open(p) if l.strip()}
    inputs["existing7.json"] = sha256_file(a.existing)
    existing = json.load(open(a.existing))["fingerprints"]

    jobs = []
    counts = {}
    for spec in a.root:
        label, _, root = spec.partition("=")
        n_elf = 0
        for dirpath, dirnames, filenames in os.walk(root, followlinks=False):
            dirnames.sort()
            for fn in sorted(filenames):
                p = os.path.join(dirpath, fn)
                if os.path.islink(p) or not os.path.isfile(p) or not is_elf(p):
                    continue
                n_elf += 1
                jobs.append((label, root, os.path.relpath(p, root), apis, existing))
        counts[label] = {"elf_files": n_elf}

    records = []
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for rec in pool.map(probe, jobs, chunksize=16):
            if rec:
                records.append(rec)
    records.sort(key=lambda r: (r["root"], r["path"]))
    for label in counts:
        counts[label]["with_overlap"] = sum(1 for r in records if r["root"] == label)

    readelf_version = subprocess.run(["readelf", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    out = {
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "probe_sha256": sha256_file(os.path.abspath(__file__)),
        "readelf": readelf_version,
        "inputs": inputs,
        "roots": counts,
        "records": records,
    }
    with open(a.out, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")
    print(json.dumps({"roots": counts, "records": len(records)}, sort_keys=True))


if __name__ == "__main__":
    sys.exit(main())
