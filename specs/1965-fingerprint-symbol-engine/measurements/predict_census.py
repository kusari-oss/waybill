"""Spec 1965 T005: predict, per census file, the libraries its symbols reach.

Run from the waybill repository root:
    python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/predict_census.py \
        --corpus-repo ~/Projects/waybill-fingerprints-waybill --commit <C>

Reads the corpus at commit C from git objects only (never a working tree):
`symbols/` (the sets, as committed, curated and derived alike),
`observations/index.json` and every listed file's symbol list. A list holds
the symbols the file defines: ELF `.dynsym` definitions plus `.symtab`
global and weak definitions, Mach-O defined externals, PE exports, which is
the input spec 1965's matcher uses (research R4).

The rule is research R4's, in integers: a set is reached when
`count * 10000 >= ceil(min_share * 10000) * len`; a library is identified
when any of its sets is reached; every reached library is identified.

Writes `predicted_census.json`: per observed file (by sha256), its index
record's entry, role, version and where the census saw it, and the
libraries it reaches with the best set's counts.

Known answer first: the corpus's own `measurements/own-sets/margins.json`
section 2 ("out of sample") lists, per sample file, the entries the
committed derived sets reach (computed with floats). Restricted to the same
entries, every row must agree, or this script is wrong.
"""

import argparse
import json
import math
import pathlib
import subprocess
import sys

M = pathlib.Path("specs/1965-fingerprint-symbol-engine/measurements")
# Slugs with a derived (own, learned) set; margins.json section 2 counts only these.
DERIVED = set()


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, check=True).stdout


def show(repo, commit, path):
    return git(repo, "show", f"{commit}:{path}")


def reaches(count, length, min_share):
    need = math.ceil(round(min_share * 10000, 6))
    return count * 10000 >= need * length


def load_sets(repo, commit):
    index = json.loads(show(repo, commit, "symbols/index.json"))
    assert index["version"] == 1, index["version"]
    libs = {}
    for e in index["entries"]:
        d = json.loads(show(repo, commit, f"symbols/{e['path']}"))
        assert d["slug"] == e["slug"]
        libs[d["slug"]] = [(s["file"], frozenset(s["defined"]), s["min_share"]) for s in d["symbols"]]
        if any("curated" not in s for s in d["symbols"]):
            DERIVED.add(d["slug"])
    return libs


def reached(symbols, libs):
    out = {}
    for slug, sets in sorted(libs.items()):
        best = None
        for file, defined, min_share in sets:
            n = len(symbols & defined)
            if reaches(n, len(defined), min_share):
                share = n / len(defined)
                if best is None or share > best["share"]:
                    best = {"set": file, "matched": n, "total": len(defined), "share": round(share, 4)}
        if best:
            out[slug] = best
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus-repo", required=True, type=pathlib.Path)
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    repo, commit = a.corpus_repo.expanduser(), a.commit
    libs = load_sets(repo, commit)
    index = json.loads(show(repo, commit, "observations/index.json"))["files"]
    rows = {}
    for r in index:
        try:
            text = show(repo, commit, f"observations/symbols/{r['sha256']}.txt").decode()
        except subprocess.CalledProcessError:
            continue  # indexed with no list: the file defines no symbols
        symbols = frozenset(l for l in text.splitlines() if l)
        rows[r["sha256"]] = {
            "entry": r.get("entry"), "role": r.get("role"), "version": r.get("version"),
            "format": r.get("format"), "seen": r.get("seen"), "reached": reached(symbols, libs),
        }

    # Known answer: margins.json section 2.
    margins = json.loads(show(repo, commit, "measurements/own-sets/margins.json"))
    oos = margins["out_of_sample"]
    checked, bad = 0, []
    for m in oos:
        sha = m.get("sha256")
        if sha not in rows:
            continue
        theirs = sorted(set(m["reached"]))
        mine = sorted(s for s in rows[sha]["reached"] if s in DERIVED)
        checked += 1
        if theirs != mine:
            bad.append((sha[:12], theirs, mine))
    print(f"known answer: {checked} out-of-sample files compared, {len(bad)} disagree")
    for b in bad:
        print("  DISAGREE", b)

    out = {"corpus_commit": commit, "libraries": len(libs), "sets": sum(len(v) for v in libs.values()), "files": rows}
    (M / "predicted_census.json").write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    n_reached = sum(1 for r in rows.values() if r["reached"])
    print(f"{len(rows)} files with symbol lists; {n_reached} reach at least one library")
    return 1 if bad or checked == 0 else 0


if __name__ == "__main__":
    sys.exit(main())
