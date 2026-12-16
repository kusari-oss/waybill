"""Spec 1966 plan (research R2): files named by several libraries.

Run from the waybill repository root, with a downloaded census-1963 run
(its census-1963-{linux,macos,windows}/ directories):

    python3 -I -B specs/1966-fingerprint-identity-output/measurements/multi_named.py \
        <census run dir> --corpus-repo ~/Projects/waybill-fingerprints-waybill --commit <C>

Uses spec 1965's census_compare.py to name libraries per file (a non-file
`pkg:generic/` component whose name is a slug or a name only one library
lists, at commit C). Prints every combination of several libraries on one
file, with an example. Each such file is then read to see whether one piece
of evidence named several libraries (an alternative) or each name has its own
evidence (co-resident libraries).
"""

import argparse
import collections
import sys

sys.path.insert(0, "specs/1965-fingerprint-symbol-engine/measurements")
import census_compare as cc  # noqa: E402


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--corpus-repo", required=True)
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    runs = cc.read_run(a.run, cc.name_map(a.corpus_repo, a.commit))
    multi, examples = collections.Counter(), {}
    for label, r in runs.items():
        per = collections.defaultdict(set)
        for p, slug in r["ids"]:
            per[p].add(slug)
        for p, s in per.items():
            if len(s) > 1:
                k = tuple(sorted(s))
                multi[k] += 1
                examples.setdefault(k, f"{label}:{p}")
    print(f"files named by several libraries: {sum(multi.values())}")
    for k, n in multi.most_common():
        print(f"  {n:3d} {k}  e.g. {examples[k]}")


if __name__ == "__main__":
    main()
