"""Spec 1966 plan (research R3): the OpenSSL version rule on every observed file.

Run from the waybill repository root:
    python3 -I -B specs/1966-fingerprint-identity-output/measurements/version_rule.py \
        --corpus-repo ~/Projects/waybill-fingerprints-waybill --commit <C>

Reads the identity corpus at commit C from git objects only:
`symbols/openssl.json` (the `libcrypto` set and `versions`),
`observations/index.json` and each OpenSSL file's symbol list.

For every observed OpenSSL file that reaches the `libcrypto` set at its
`min_share` (as spec 1965's matcher, in integers):
- the series consistent with it, by the corpus's rule: the file defines no
  symbol the series lacks (among symbols any series knows) and at least one
  the series added;
- the range: from the lowest consistent series to the highest, each bound
  the series' own `X.Y.0` and the next series in the data; the first series
  open below (spec clarification Q3), the last open above (the same
  principle: a newer build the data cannot tell apart);
- whether the range contains the file's true version.

Known answer first: spec 1963 design section 5 placed the 18 builds of known
version it read, each in its own series (one consistent series each).
"""

import argparse
import json
import re
import subprocess
import sys


def git(repo, commit, path):
    return subprocess.run(["git", "-C", repo, "show", f"{commit}:{path}"], check=True, capture_output=True).stdout


def reaches(count, total, min_share):
    need = round(min_share * 10000)
    return count * 10000 >= need * total


def series_sets(versions):
    """[(name, added, exported)] in data order, and every symbol any series knows."""
    out, exported = [], set()
    for s in versions["series"]:
        exported = (exported | set(s["added"])) - set(s["removed"])
        out.append((s["series"], set(s["added"]), set(exported)))
    known = set().union(*(e for _, _, e in out))
    return out, known


def consistent(defined, series, known):
    lacks_ok = []
    d_known = defined & known
    for i, (name, added, exported) in enumerate(series):
        if not (d_known - exported) and (defined & added):
            lacks_ok.append(i)
    return lacks_ok


def vers(cons, series):
    """The range for consistent series indexes, or None when it says nothing."""
    if not cons:
        return None
    lo, hi = min(cons), max(cons)
    parts = []
    if lo > 0:
        parts.append(f">={series[lo][0]}.0")
    if hi < len(series) - 1:
        parts.append(f"<{series[hi + 1][0]}.0")
    if not parts:
        return None
    return "vers:generic/" + "|".join(parts)


def version_key(v):
    return tuple(int(x) for x in re.findall(r"\d+", v)[:3])


def contains(rng, version):
    v = version_key(version)
    for c in rng[len("vers:generic/"):].split("|"):
        op, bound = (c[:2], c[2:]) if c.startswith(">=") else (c[:1], c[1:])
        b = version_key(bound)
        if op == ">=" and not v >= b:
            return False
        if op == "<" and not v < b:
            return False
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus-repo", required=True)
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    doc = json.loads(git(a.corpus_repo, a.commit, "symbols/openssl.json"))
    sets = {s["file"]: s for s in doc["symbols"]}
    lc = sets["libcrypto"]
    lc_defined = set(lc["defined"])
    series, known = series_sets(doc["versions"])
    print(f"series: {[s[0] for s in series]}; known symbols {len(known)}; libcrypto set {len(lc_defined)} at {lc['min_share']}")
    idx = json.loads(git(a.corpus_repo, a.commit, "observations/index.json"))
    rows, bad, unlisted = [], 0, []
    for f in idx["files"]:
        if f["entry"] != "openssl":
            continue
        try:
            listing = git(a.corpus_repo, a.commit, f"observations/symbols/{f['sha256']}.txt")
        except subprocess.CalledProcessError:
            unlisted.append(f"{f.get('file') or '-'} {f['role']} {f.get('version') or '?'} {f['seen'][0]['root']}:{f['seen'][0]['path']}")
            continue
        defined = set(listing.decode().split())
        count = len(defined & lc_defined)
        if not reaches(count, len(lc_defined), lc["min_share"]):
            continue
        cons = consistent(defined, series, known)
        rng = vers(cons, series)
        version = f.get("version")
        ok = None if not version or not rng else contains(rng, version)
        if ok is False:
            bad += 1
        place = f["seen"][0]
        rows.append((f.get("file") or "-", f["role"], version or "?", count, [series[i][0] for i in cons], rng, ok,
                     f"{place['root']}:{place['path']}"))
    rows.sort(key=lambda r: (r[0], version_key(r[2]) if r[2] != "?" else (99,), r[7]))
    print(f"\nOpenSSL observations with no symbol list at this commit: {len(unlisted)}")
    for u in unlisted:
        print(f"  {u}")
    print(f"\n{len(rows)} observed OpenSSL files reach the libcrypto set")
    print("file\trole\tversion\tdefines\tconsistent\trange\tcontains\twhere")
    for r in rows:
        print("\t".join(str(x) for x in r))
    single = sum(1 for r in rows if r[0] == "libcrypto" and r[1] == "build" and len(r[4]) == 1)
    builds = sum(1 for r in rows if r[0] == "libcrypto" and r[1] == "build")
    print(f"\nlibcrypto builds placed in exactly one series: {single} of {builds}")
    print(f"ranges excluding the true version: {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
