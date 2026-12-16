"""Spec 1963 T010: test hypothesis H1 (data-model.md) on the fork builds.

Usage (from the repository root):
    python3 -I -B specs/1963-fingerprint-record-model/measurements/h1.py <artifacts-dir>

H1: candidate sets are derived by matching every library entry's symbols; no
cross-entry declaration is needed. Measured on the census files whose
library is OpenSSL, LibreSSL or BoringSSL (identity from the package, keg or
banner, never from symbols), per library file kind (libcrypto, libssl,
or a single file holding both):

1. Today's shared set: the built-in `openssl` record's 10 symbols, reaching
   its `required` (8) and half of it, per fork. If every fork reaches it alike,
   a symbols block shared by three entries would give a candidate set of three.
2. Each fork's own symbols, learned without the file under test: the symbols
   every *other* build of that fork and kind defines and no build of another
   fork defines. Two readings: "any hit" (narrowed when the file defines some
   of its own fork's set and none of another's), and "fraction" (each fork's
   share of its set the file defines; narrowed when its own fork's share is
   the highest). The margin between the lowest own-fork share and the highest
   other-fork share, over every file, is what a threshold would rest on. Leaving the file's own build out is what makes
   this a test of an unseen release, not a restatement of the data.

3. Out of sample: each fork's own symbols learned from *all* its libcrypto
   builds, applied to files that are not libcrypto builds (statically linked
   programs and tools), which the learning never saw.

Writes measurements/h1.json and h1.md.
"""

import collections
import importlib.util
import json
import pathlib
import sys

M = pathlib.Path("specs/1963-fingerprint-record-model/measurements")
_s = importlib.util.spec_from_file_location("census", M / "census.py")
census = importlib.util.module_from_spec(_s)
_s.loader.exec_module(census)


def kind(path):
    k = census.lib_kind(path)
    return k if k in ("crypto", "ssl") else "both"


def main():
    art = pathlib.Path(sys.argv[1])
    sysdeps = census.sysdeps_names()
    forks = []
    for d in sorted(art.glob("census-1963-*")):
        for j in ("linux.json", "macos.json", "windows.json"):
            if (d / j).exists():
                for f in json.loads((d / j).read_text())["files"]:
                    k = census.known(f, sysdeps)
                    if k and k[0] in census.FORKS and f.get("defined"):
                        f["_fork"], f["_version"], f["_kind"] = k[0], k[1], kind(f["path"])
                        f["_set"] = set(f["defined"])
                        forks.append(f)

    # 1. The shared set.
    shared = collections.defaultdict(lambda: {"files": 0, "reach_required": 0, "reach_half": 0, "counts": []})
    for f in forks:
        o = (f.get("records") or {}).get("built-in:openssl") or {"dyn": 0, "tab": 0}
        n = max(o["dyn"], o["tab"])
        s = shared[f"{f['_fork']} {f['_kind']}"]
        s["files"] += 1
        s["reach_required"] += n >= 8
        s["reach_half"] += n >= 4
        s["counts"].append(n)
    for s in shared.values():
        s["counts"] = sorted(s["counts"])

    # 2. Leave-one-out narrowing by each fork's own symbols.
    results = []
    for f in forks:
        others = [g for g in forks if g is not f and g["_kind"] == f["_kind"]]
        own_builds = [g["_set"] for g in others if g["_fork"] == f["_fork"]]
        verdict = {"file": f"{f['root']}:{f['path']}", "fork": f["_fork"], "version": f["_version"], "kind": f["_kind"]}
        if not own_builds:
            verdict["outcome"] = "no-other-build"
            results.append(verdict)
            continue
        sets = {}
        for fk in census.FORKS:
            mine = [g["_set"] for g in others if g["_fork"] == fk]
            rest = set().union(*[g["_set"] for g in others if g["_fork"] != fk]) if others else set()
            sets[fk] = (set.intersection(*mine) - rest) if mine else set()
        hits = {fk: len(f["_set"] & s) for fk, s in sets.items() if s}
        share = {fk: round(len(f["_set"] & s) / len(s), 4) for fk, s in sets.items() if s}
        matched = {fk for fk, n in hits.items() if n}
        verdict["own_set"] = len(sets[f["_fork"]])
        verdict["hits"] = hits
        verdict["share"] = share
        top = max(share.values()) if share else 0
        verdict["fraction_outcome"] = ("narrowed" if share and share.get(f["_fork"]) == top
                                       and sum(1 for v in share.values() if v == top) == 1 else "not-narrowed")
        verdict["outcome"] = ("narrowed" if matched == {f["_fork"]} else
                              "wrong" if matched and f["_fork"] not in matched else
                              "ambiguous" if len(matched) > 1 else "none")
        results.append(verdict)

    tested = [r for r in results if "share" in r]
    own = [r["share"][r["fork"]] for r in tested if r["fork"] in r["share"]]
    other = [v for r in tested for fk, v in r["share"].items() if fk != r["fork"]]
    margin = {"files": len(tested), "lowest_own_share": min(own) if own else None,
              "highest_other_share": max(other) if other else None,
              "fraction_narrowed": sum(r["fraction_outcome"] == "narrowed" for r in tested)}
    crypto = [f for f in forks if f["_kind"] == "crypto"]
    learned = {}
    for fk in census.FORKS:
        mine = [f["_set"] for f in crypto if f["_fork"] == fk]
        rest = set().union(*[f["_set"] for f in crypto if f["_fork"] != fk])
        learned[fk] = (set.intersection(*mine) - rest) if mine else set()
    outside = []
    for f in forks:
        if f["_kind"] == "crypto":
            continue
        outside.append({"file": f"{f['root']}:{f['path']}", "fork": f["_fork"],
                        "from": f.get("defined_from"),
                        "share": {fk: f"{len(f['_set'] & s)}/{len(s)}" for fk, s in learned.items()}})
    out = {"shared_set": shared, "leave_one_out": results, "fraction_margin": margin, "out_of_sample": outside,
           "learned_crypto_sets": {fk: sorted(v) for fk, v in learned.items()},
           "summary": collections.Counter(f"{r['fork']} {r['kind']}: {r['outcome']}" for r in results)}
    (M / "h1.json").write_text(json.dumps(out, indent=1, sort_keys=True, default=list) + "\n")
    print(json.dumps({k: {kk: vv for kk, vv in v.items() if kk != "counts"} | {"counts": v["counts"]} for k, v in shared.items()}, indent=1))
    for k, v in sorted(out["summary"].items()):
        print(f"{v:4}  {k}")
    print("fraction:", margin)
    L = ["# Hypothesis H1 on the fork builds (spec 1963 T010)", "", "Generated by `h1.py` from the census artifacts.", "",
         "## 1. The built-in `openssl` record's 10 symbols, per fork and file kind", "",
         "| fork, kind | files | reach `required` (8) | reach half (4) | counts |", "|---|---|---|---|---|"]
    for k, v in sorted(shared.items()):
        L.append(f"| {k} | {v['files']} | {v['reach_required']} | {v['reach_half']} | {', '.join(map(str, v['counts']))} |")
    L += ["", "## 2. Each fork's own symbols, learned without the file under test", "",
          "| file | fork | version | own set | any hit: outcome | share by fork |", "|---|---|---|---|---|---|"]
    for r in results:
        if "share" in r:
            L.append(f"| `{r['file']}` | {r['fork']} | {r['version']} | {r['own_set']} | {r['outcome']} | "
                     f"{', '.join(f'{k} {v:.4f}' for k, v in sorted(r['share'].items()))} |")
        else:
            L.append(f"| `{r['file']}` | {r['fork']} | {r['version']} | - | {r['outcome']} | - |")
    L += ["", f"By share: {margin['fraction_narrowed']} of {margin['files']} files narrowed to their own fork; "
          f"lowest own-fork share {margin['lowest_own_share']}, highest other-fork share {margin['highest_other_share']}.", "",
          "## 3. Out of sample: sets learned from every libcrypto build, applied to other files", "",
          "| file | fork | symbols from | " + " | ".join(census.FORKS) + " |", "|---|---|---|" + "---|" * len(census.FORKS)]
    for o in outside:
        L.append(f"| `{o['file']}` | {o['fork']} | {o['from']} | " + " | ".join(o["share"][fk] for fk in census.FORKS) + " |")
    (M / "h1.md").write_text("\n".join(L) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
