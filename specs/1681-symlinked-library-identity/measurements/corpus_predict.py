#!/usr/bin/env python3
"""Spec 1681 FR-001(c): golden-churn prediction from the committed corpus goldens.

    python3 -I -B corpus_predict.py <waybill-cli/tests/fixtures/public_corpus>

A golden records occurrences but not which paths are symlinks, so this is a
proxy:
- link duplicates are file components that share a `file-sha256`;
- resolvable linkage is a soname component whose name is the basename of
  an in-document file component's occurrence.
It also counts binary-tier file components per golden, as the control that
the corpus exercises this code at all.
"""
import collections, glob, json, os, re, sys


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def main():
    total = collections.Counter()
    for f in sorted(glob.glob(os.path.join(sys.argv[1], "*", "cdx.json"))):
        t = os.path.basename(os.path.dirname(f))
        comps = list(walk(json.load(open(f)).get("components", [])))
        sha = collections.Counter()
        names = set()
        linkage = []
        for c in comps:
            p = c.get("purl", "")
            m = re.search(r"file-sha256=([0-9a-f]{64})", p)
            if m:
                sha[m.group(1)] += 1
                names.update(os.path.basename(o.get("location", "")) for o in c.get("evidence", {}).get("occurrences", []))
            elif p.startswith("pkg:generic/") and re.search(r"\.so(\.|$)", c.get("name", "")):
                linkage.append(c["name"])
        files = sum(sha.values())
        dup = sum(n - 1 for n in sha.values() if n > 1)
        res = sum(1 for n in linkage if n in names)
        total.update(files=files, dup=dup, linkage=len(linkage), res=res)
        if files or linkage:
            print(f"- {t}: binary-tier file components {files}, shared-hash extras {dup}, soname components {len(linkage)}, resolvable in-document {res}")
    print(f"\nTOTAL: file components {total['files']}, shared-hash extras {total['dup']}, "
          f"soname components {total['linkage']}, resolvable {total['res']}")


if __name__ == "__main__":
    main()
