"""Census: fingerprint matches on all symbols against defined symbols only
(waybill spec 1688, #1814, FR-001).

Usage:
    python3 -I -B defined_symbols.py --existing <existing7.json> \
        --bundled <bundled15.json> --expect elf|macho|pe [--expect ...] \
        --root <label>=<dir> [--root ...] --out <out.json> [--jobs N]

Reads every regular file under each root (symbolic links are not followed
and not counted) whose magic is ELF, thin Mach-O or PE, with the platform's
own tools only; no waybill code is used:
- ELF: `readelf --dyn-syms -W`; defined means `Ndx` is not `UND`.
- Mach-O: `nm -g` (external symbols); defined means the type is not `U`.
  One leading underscore is stripped, as waybill does. Fat Mach-O files are
  counted and not read, as waybill does not read their symbols.
- PE: `llvm-readobj --coff-exports`; every export is defined.

Per file it records, for each of the 7 built-in fingerprints whose count
reaches `required` on either set, the count on all symbols (`any`) and on
defined symbols (`defined`). For Mach-O and PE files it also records spec
1685's 15 bundled-library fingerprints that match on defined symbols (FR-007).

Fails (exit 1) when an `--expect`ed format's tool is missing or no file of
that format was read, so a silent zero cannot pass for "no matches".
"""

import argparse
import concurrent.futures
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys

ELF_SYM = re.compile(r"^\s*\d+:\s+[0-9a-fA-F]+\s+\S+\s+(\S+)\s+(\S+)\s+\S+\s+(\S+)\s+(\S+)")
NM_LINE = re.compile(r"^(?:[0-9a-fA-F]+)?\s+([A-Za-z])\s+(\S+)$")
PE_NAME = re.compile(r"^\s*Name:\s+(\S+)\s*$")
MACHO_THIN = {b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xfe\xed\xfa\xce"}
MACHO_FAT = {b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"}


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def classify(path):
    try:
        with open(path, "rb") as f:
            head = f.read(64)
            if head[:4] == b"\x7fELF":
                return "elf"
            if head[:4] in MACHO_THIN:
                return "macho"
            if head[:4] in MACHO_FAT:
                return "fat"
            if head[:2] == b"MZ" and len(head) >= 64:
                off = int.from_bytes(head[60:64], "little")
                f.seek(off)
                if f.read(4) == b"PE\x00\x00":
                    return "pe"
    except OSError:
        return None
    return None


def run(argv):
    r = subprocess.run(argv, capture_output=True, text=True, errors="replace")
    return r.returncode, r.stdout


def symbols(fmt, path, tools):
    """(defined, undefined) symbol names, or None when the tool failed."""
    defined, undefined = set(), set()
    if fmt == "elf":
        code, out = run([tools["elf"], "--dyn-syms", "-W", path])
        if code != 0:
            return None
        for line in out.splitlines():
            m = ELF_SYM.match(line)
            if not m:
                continue
            _type, _bind, ndx, name = m.groups()
            name = name.split("@", 1)[0]
            if name:
                (undefined if ndx == "UND" else defined).add(name)
    elif fmt == "macho":
        code, out = run([tools["macho"], "-g", path])
        # nm exits non-zero on a file with no symbol table: that is a read
        # with no symbols, not a failure, when it printed nothing else.
        if code != 0 and out.strip():
            return None
        for line in out.splitlines():
            m = NM_LINE.match(line.rstrip())
            if not m:
                continue
            kind, name = m.groups()
            if name.startswith("_"):
                name = name[1:]
            if name:
                (undefined if kind == "U" else defined).add(name)
    elif fmt == "pe":
        code, out = run([tools["pe"], "--coff-exports", path])
        if code != 0:
            return None
        for line in out.splitlines():
            m = PE_NAME.match(line)
            if m:
                defined.add(m.group(1))
    return defined, undefined


def probe(job):
    label, root, rel, fmt, tools, existing, bundled = job
    path = os.path.join(root, rel)
    got = symbols(fmt, path, tools)
    if got is None:
        return {"root": label, "path": rel, "format": fmt, "error": True}
    defined, undefined = got
    alls = defined | undefined
    ex = {}
    for fp in existing:
        syms = set(fp["symbols"])
        a, d = len(syms & alls), len(syms & defined)
        if a >= fp["required"] or d >= fp["required"]:
            ex[fp["library"]] = {"any": a, "defined": d, "required": fp["required"]}
    b15 = {}
    if fmt in ("macho", "pe"):
        for lib, fp in bundled.items():
            d = len(set(fp["symbols"]) & defined)
            if d >= fp["required"]:
                b15[lib] = d
    if not ex and not b15:
        return {"root": label, "path": rel, "format": fmt}
    rec = {"root": label, "path": rel, "format": fmt}
    if ex:
        rec["existing7"] = ex
    if b15:
        rec["bundled15"] = b15
    return rec


def find_tool(fmt):
    if fmt == "elf":
        return shutil.which("readelf")
    if fmt == "macho":
        return shutil.which("nm") if sys.platform == "darwin" else None
    if fmt == "pe":
        return shutil.which("llvm-readobj") or next(
            (p for p in (r"C:\Program Files\LLVM\bin\llvm-readobj.exe",) if os.path.isfile(p)), None
        )
    return None


def tool_version(fmt, tool):
    if fmt == "macho":
        _, out = run([tool, "--version"])
    else:
        _, out = run([tool, "--version"])
    lines = [l for l in out.splitlines() if l.strip()]
    return lines[0] if lines else "unknown"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--existing", required=True)
    ap.add_argument("--bundled", required=True)
    ap.add_argument("--expect", action="append", required=True, choices=["elf", "macho", "pe"])
    ap.add_argument("--root", action="append", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    a = ap.parse_args()

    existing = json.load(open(a.existing))["fingerprints"]
    bundled = json.load(open(a.bundled))["fingerprints"]
    tools = {}
    for fmt in ("elf", "macho", "pe"):
        t = find_tool(fmt)
        if t:
            tools[fmt] = t
    missing = [f for f in a.expect if f not in tools]
    if missing:
        print(f"FAIL: no tool for expected format(s): {missing}", file=sys.stderr)
        return 1

    jobs, roots = [], {}
    for spec in a.root:
        label, _, root = spec.partition("=")
        if not os.path.isdir(root):
            print(f"FAIL: root {label} is not a directory: {root}", file=sys.stderr)
            return 1
        found = {"elf": 0, "macho": 0, "pe": 0, "fat": 0, "unread_no_tool": 0, "walk_errors": 0}

        def onerror(_e, found=found):
            found["walk_errors"] += 1

        for dirpath, dirnames, filenames in os.walk(root, followlinks=False, onerror=onerror):
            dirnames.sort()
            for fn in sorted(filenames):
                p = os.path.join(dirpath, fn)
                if os.path.islink(p) or not os.path.isfile(p):
                    continue
                fmt = classify(p)
                if fmt is None:
                    continue
                found[fmt] += 1
                if fmt == "fat":
                    continue
                if fmt not in tools:
                    found["unread_no_tool"] += 1
                    continue
                rel = os.path.relpath(p, root).replace(os.sep, "/")
                jobs.append((label, root, rel, fmt, tools, existing, bundled))
        roots[label] = {"found": found}

    records, errors = [], []
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for rec in pool.map(probe, jobs, chunksize=16):
            if rec.get("error"):
                errors.append(rec)
            elif "existing7" in rec or "bundled15" in rec:
                records.append(rec)
            roots[rec["root"]].setdefault("read", {}).setdefault(rec["format"], 0)
            if not rec.get("error"):
                roots[rec["root"]]["read"][rec["format"]] += 1
    records.sort(key=lambda r: (r["root"], r["path"]))
    errors.sort(key=lambda r: (r["root"], r["path"]))

    for label, info in roots.items():
        mine = [r for r in records if r["root"] == label]
        any_m = {(r["path"], lib) for r in mine for lib, v in r.get("existing7", {}).items() if v["any"] >= v["required"]}
        def_m = {(r["path"], lib) for r in mine for lib, v in r.get("existing7", {}).items() if v["defined"] >= v["required"]}
        info["existing7"] = {
            "match_any": len(any_m),
            "match_defined": len(def_m),
            "lost": sorted(f"{p} -> {l}" for p, l in any_m - def_m),
            "gained": sorted(f"{p} -> {l}" for p, l in def_m - any_m),
        }
        info["bundled15_macho_pe"] = sorted(f"{r['path']} -> {l}" for r in mine for l in r.get("bundled15", {}))
        info["errors"] = sum(1 for e in errors if e["root"] == label)

    for fmt in a.expect:
        if sum(info.get("read", {}).get(fmt, 0) for info in roots.values()) == 0:
            print(f"FAIL: expected format {fmt} but read no file of it", file=sys.stderr)
            return 1

    out = {
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "probe_sha256": sha256_file(os.path.abspath(__file__)),
        "inputs": {"existing7.json": sha256_file(a.existing), "bundled15.json": sha256_file(a.bundled)},
        "tools": {fmt: {"path": t, "version": tool_version(fmt, t)} for fmt, t in tools.items()},
        "roots": roots,
        "records": records,
        "errors": errors,
    }
    with open(a.out, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")
    print(json.dumps({k: {"read": v.get("read", {}), "found": v["found"], "existing7": {
        "match_any": v["existing7"]["match_any"], "match_defined": v["existing7"]["match_defined"],
        "lost": len(v["existing7"]["lost"])}, "bundled15_macho_pe": len(v["bundled15_macho_pe"]),
        "errors": v["errors"]} for k, v in roots.items()}, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
