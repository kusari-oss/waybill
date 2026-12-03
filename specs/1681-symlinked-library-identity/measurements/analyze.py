#!/usr/bin/env python3
"""Spec 1681 FR-001 (a), (b), (d): join the SDK census with waybill's output.

    python3 -I -B analyze.py <census linkage.json> <waybill cdx.json>

Inputs:
- <census linkage.json>: the `census-linkage` workflow's output (fixture repo
  `census/linkage.py`, copied here as `linkage.py`). It is ground truth from
  lstat and readelf.
- <waybill cdx.json>: waybill's own CycloneDX for the same tree (`measure-full`).

This reads the scanner's output and counts it. It does not re-implement the
scanner.

- **(a)** For each symlink case, how many components exist today with that
  link path as an occurrence, and how many exist only through link paths.
- **(b)** For each linkage-named component (`pkg:generic/<soname>`, no file
  hash), the route by which its soname resolves for each needing binary the
  component lists, from the census. A component is `all`, `some` or `none`
  resolved per route.
- **(d)** For each unversioned file component whose file name carries a
  version (`.so.X.Y...`), any versioned component in the document whose name
  matches the library stem. Heuristic, labelled so in the output.
"""
import collections
import json
import re
import sys


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def occ(c):
    return [o.get("location", "").lstrip("/") for o in c.get("evidence", {}).get("occurrences", [])]


def main():
    census = json.load(open(sys.argv[1]))
    cdx = json.load(open(sys.argv[2]))
    comps = list(walk(cdx.get("components", [])))
    links, resolution = census["links"], census["resolution"]

    by_path = collections.defaultdict(list)
    for c in comps:
        for o in occ(c):
            by_path[o].append(c)

    print("## (a) Symlinks: components today, by case\n")
    case_links = collections.Counter(v["case"] for v in links.values())
    case_with = collections.Counter(v["case"] for k, v in links.items() if by_path.get(k))
    chain = collections.Counter(v["chain"] for v in links.values() if v["case"] == "in-root-elf")
    for case in sorted(case_links):
        print(f"- {case}: {case_links[case]} links, {case_with[case]} of them an occurrence of a component")
    print(f"- in-root-elf chain lengths: {dict(sorted(chain.items()))}")
    file_comps = [c for c in comps if "file-sha256=" in c.get("purl", "")]
    only_links = [c for c in file_comps if occ(c) and all(o in links for o in occ(c))]
    only_case = collections.Counter(links[occ(c)[0]]["case"] for c in only_links)
    print(f"- file components existing only through link paths: {len(only_links)}, by the first link's case {dict(only_case)}")
    sha = collections.Counter(re.search(r"file-sha256=([0-9a-f]{64})", c["purl"]).group(1) for c in file_comps)
    print(f"- file hashes on more than one component: {sum(1 for n in sha.values() if n > 1)}, "
          f"extra components {sum(n - 1 for n in sha.values() if n > 1)}")
    # Cause of each extra: a component reached only through links, or a second
    # regular file with the same bytes.
    groups = collections.defaultdict(list)
    for c in file_comps:
        groups[re.search(r"file-sha256=([0-9a-f]{64})", c["purl"]).group(1)].append(c)
    via_link = copies = 0
    for g in groups.values():
        if len(g) < 2:
            continue
        regular = [c for c in g if not all(o in links for o in occ(c))]
        via_link += len(g) - len(regular)
        copies += max(len(regular) - 1, 0)
    print(f"- extra components by cause: reached only through links {via_link}, same bytes at another regular path {copies}")

    print("\n## (b) Linkage-named components: does the soname resolve in the tree?\n")
    linkage = [c for c in comps if c.get("purl", "").startswith("pkg:generic/") and "file-sha256=" not in c.get("purl", "")
               and re.search(r"\.so(\.|$)", c.get("name", ""))]
    verdict = collections.Counter()
    pairs = collections.Counter()
    for c in linkage:
        soname = c["name"]
        routes = []
        for parent in occ(c):
            if parent in links and links[parent].get("final"):
                parent = links[parent]["final"]
            r = resolution.get(parent, {}).get(soname)
            routes.append(r["route"] if r else "parent-not-in-census")
        pairs.update(routes)
        resolved = [r for r in routes if r in ("standard", "runpath", "rpath")]
        key = "none" if not resolved else ("all" if len(resolved) == len(routes) else "some")
        first = "standard" if "standard" in resolved else ("runpath/rpath" if resolved else "-")
        verdict[(key, first)] += 1
    print(f"- linkage-named components: {len(linkage)}")
    for (key, first), n in sorted(verdict.items()):
        print(f"  - {key} needing binaries resolve, via {first}: {n}")
    print(f"- (needing binary, soname) pairs by first route: {dict(sorted(pairs.items()))}")

    print("\n## (d) Filename versions against other evidence (heuristic)\n")
    versioned = collections.defaultdict(set)
    for c in comps:
        v = c.get("version") or ""
        if v and "file-sha256=" not in c.get("purl", ""):
            versioned[c.get("name", "").lower()].add(v)
    rows = collections.Counter()
    examples = []
    for c in file_comps:
        m = re.match(r"^(lib)?(.+?)\.so\.(\d+(?:\.\d+)+)(.*)$", c.get("name", ""))
        if not m or c.get("version"):
            continue
        stem, fver = m.group(2).lower(), m.group(3)
        other = versioned.get(stem) or versioned.get("lib" + stem) or set()
        if not other:
            rows["no other evidence"] += 1
        elif fver in other:
            rows["agrees"] += 1
        elif any(fver.startswith(o) or o.startswith(fver) for o in other):
            rows["prefix-agrees"] += 1
            examples.append((c["name"], sorted(other)))
        else:
            rows["disagrees"] += 1
            examples.append((c["name"], sorted(other)))
    print(f"- unversioned file components with an x.y filename version: {sum(rows.values())}")
    for k, n in sorted(rows.items()):
        print(f"  - {k}: {n}")
    for name, other in examples[:15]:
        print(f"  - e.g. {name} vs {other}")


if __name__ == "__main__":
    main()
