#!/usr/bin/env python3
"""Symlinks and dynamic linkage in an installed tree (waybill spec 1681, #1805).

    python3 -I -B linkage.py <tree> <out.json>

Ground truth only, from lstat and `readelf -dW`. It does not run or model
waybill; the spec's analysis joins this with waybill's own output.

- **Symlinks:** for every symlink under <tree>, its final target and case:
  - `in-root-elf`: a regular ELF file under the root;
  - `in-root-file`: a regular non-ELF file under the root;
  - `in-root-dir`: a directory;
  - `outside`: the target lies outside the root;
  - `dangling`: the target does not exist;
  - `loop`: the link chain loops.
  Also recorded: the chain length, meaning how many links are followed to
  reach a non-link.
- **ELF files:** for every regular ELF file, its SONAME, NEEDED, RUNPATH and
  RPATH.
- **Resolution:** for every (ELF, NEEDED) pair, the first route that finds
  the name under the root:
  - `standard`: waybill's STANDARD_LIBRARY_DIRS, relative to the root
    (`binary/linkage.rs`);
  - `runpath` or `rpath`: the binary's own entries, with `$ORIGIN` expanded
    to the binary's directory and kept only when under the root;
  - `none`: no route finds it.
  For a hit, also the final regular file it reaches and whether that file is
  ELF.
"""
import json
import os
import subprocess
import sys

STANDARD = ["lib/x86_64-linux-gnu", "lib/aarch64-linux-gnu", "usr/lib/x86_64-linux-gnu",
            "usr/lib/aarch64-linux-gnu", "lib64", "usr/lib64", "lib", "usr/lib"]


def is_elf(path):
    try:
        with open(path, "rb") as f:
            return f.read(4) == b"\x7fELF"
    except OSError:
        return False


def under(root, path):
    return path == root or path.startswith(root + os.sep)


def follow(root, path, limit=40):
    """(case, final_rel_or_None, chain_len) for a symlink at `path`."""
    cur, n, seen = path, 0, set()
    while os.path.islink(cur):
        if cur in seen or n >= limit:
            return "loop", None, n
        seen.add(cur)
        tgt = os.readlink(cur)
        cur = os.path.normpath(os.path.join(os.path.dirname(cur), tgt))
        n += 1
        if not under(root, cur):
            return "outside", None, n
    if not os.path.lexists(cur):
        return "dangling", None, n
    rel = os.path.relpath(cur, root)
    if os.path.isdir(cur):
        return "in-root-dir", rel, n
    return ("in-root-elf" if is_elf(cur) else "in-root-file"), rel, n


def dynamic(path):
    out = subprocess.run(["readelf", "-dW", path], capture_output=True, text=True).stdout
    d = {"soname": None, "needed": [], "runpath": [], "rpath": []}
    for line in out.splitlines():
        if "[" not in line:
            continue
        val = line.split("[", 1)[1].rsplit("]", 1)[0]
        if "(NEEDED)" in line:
            d["needed"].append(val)
        elif "(SONAME)" in line:
            d["soname"] = val
        elif "(RUNPATH)" in line:
            d["runpath"] += [p for p in val.split(":") if p]
        elif "(RPATH)" in line:
            d["rpath"] += [p for p in val.split(":") if p]
    return d


def resolve(root, binary_rel, name, dyn):
    origin = os.path.dirname(os.path.join(root, binary_rel))
    routes = [("standard", os.path.join(root, s)) for s in STANDARD]
    for kind in ("runpath", "rpath"):
        for p in dyn[kind]:
            p = p.replace("${ORIGIN}", origin).replace("$ORIGIN", origin)
            if not os.path.isabs(p):
                continue
            p = os.path.normpath(p)
            if under(root, p):
                routes.append((kind, p))
    for kind, d in routes:
        cand = os.path.join(d, name)
        if os.path.lexists(cand):
            if os.path.islink(cand):
                case, final, _ = follow(root, cand)
                if case not in ("in-root-elf", "in-root-file"):
                    continue
            else:
                final = os.path.relpath(cand, root)
            return {"route": kind, "found": os.path.relpath(cand, root), "file": final,
                    "elf": is_elf(os.path.join(root, final))}
    return {"route": "none"}


def main():
    root, out = os.path.realpath(sys.argv[1]), sys.argv[2]
    links, elfs = {}, {}
    for dirpath, dirnames, filenames in os.walk(root, followlinks=False):
        for name in dirnames + filenames:
            p = os.path.join(dirpath, name)
            rel = os.path.relpath(p, root)
            if os.path.islink(p):
                case, final, n = follow(root, p)
                links[rel] = {"target": os.readlink(p), "case": case, "final": final, "chain": n}
            elif name in filenames and os.path.isfile(p) and is_elf(p):
                elfs[rel] = dynamic(p)
    resolution = {}
    for rel, dyn in elfs.items():
        for name in dyn["needed"]:
            resolution.setdefault(rel, {})[name] = resolve(root, rel, name, dyn)
    json.dump({"root_links": len(links), "links": links, "elfs": elfs, "resolution": resolution},
              open(out, "w"), indent=1, sort_keys=True)
    cases, routes = {}, {}
    for v in links.values():
        cases[v["case"]] = cases.get(v["case"], 0) + 1
    for per in resolution.values():
        for r in per.values():
            k = r["route"] + ("" if r["route"] == "none" else ("/elf" if r["elf"] else "/non-elf"))
            routes[k] = routes.get(k, 0) + 1
    print("## Symlinks and dynamic linkage (spec 1681)\n")
    print(f"- symlinks: {len(links)} by case {dict(sorted(cases.items()))}")
    print(f"- regular ELF files: {len(elfs)}; with RUNPATH {sum(1 for d in elfs.values() if d['runpath'])}, "
          f"with RPATH {sum(1 for d in elfs.values() if d['rpath'])}")
    print(f"- (ELF, NEEDED) pairs: {sum(len(v) for v in resolution.values())} by first route {dict(sorted(routes.items()))}")


if __name__ == "__main__":
    main()
