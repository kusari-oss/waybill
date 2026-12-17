#!/usr/bin/env python3
"""Spec 1973 (T020): each census root's document at two waybill refs.

    census_compare.py <before-dir> <after-dir>

Both are `census-1963` artifact downloads (`census-1963-{linux,macos,
windows}/waybill-*.cdx.json`). Counts use spec 1972's `check_caliptra.read`
(reachability by edges and containment to a fixed point; "unexplained" is
invariant I7's sense). Run with `python3 -I -B`.
"""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../1972-subject-and-reach/measurements"))
import check_caliptra as cc  # noqa: E402


def docs(root):
    out = {}
    for plat in sorted(os.listdir(root)):
        d = os.path.join(root, plat)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            if f.startswith("waybill-") and f.endswith(".cdx.json"):
                out[f"{plat.replace('census-1963-', '')}/{f[8:-9]}"] = os.path.join(d, f)
    return out


def summary(path):
    import json
    subject = json.load(open(path))["metadata"]["component"].get("purl", "")
    targets, state = cc.read(path)
    unexplained = sorted(k for k, (reached, _, expl, _) in state.items() if not reached and not expl)
    unreached = sum(1 for (reached, _, _, _) in state.values() if not reached)
    return subject, targets, len(state), unreached, unexplained


def main(before, after):
    b, a = docs(before), docs(after)
    print("| root | subject | root targets | components | unreachable | unexplained |")
    print("|---|---|---|---|---|---|")
    changed_unexplained = {}
    for k in sorted(set(b) | set(a)):
        if k not in b or k not in a:
            print(f"| {k} | only in {'after' if k in a else 'before'} | | | | |")
            continue
        sb, sa = summary(b[k]), summary(a[k])
        cell = lambda i: f"{sb[i]}" if sb[i] == sa[i] else f"{sb[i]} → {sa[i]}"
        subj = sb[0] if sb[0] == sa[0] else f"{sb[0]} → {sa[0]}"
        print(f"| {k} | {subj} | {cell(1)} | {cell(2)} | {cell(3)} | {len(sb[4])}{'' if len(sb[4]) == len(sa[4]) else ' → ' + str(len(sa[4]))} |")
        if sb[4] != sa[4]:
            changed_unexplained[k] = (sorted(set(sb[4]) - set(sa[4])), sorted(set(sa[4]) - set(sb[4])))
    for k, (gone, new) in changed_unexplained.items():
        print(f"\n{k}: no longer unexplained {len(gone)}, newly unexplained {len(new)}")
        for x in new[:20]:
            print(f"  new: {x}")
        for x in gone[:20]:
            print(f"  gone: {x}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
