"""Spec 1965 T039: the census's waybill scans against the prediction.

Run from the waybill repository root, after downloading both census-1963
runs' artifacts (each holding census-1963-{linux,macos,windows}/):

    python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/census_compare.py \
        --base DIR --head DIR --corpus-repo ~/Projects/waybill-fingerprints-waybill

For each run, reads every `waybill-<root>.cdx.json`:
- file-level components (package URL with `file-sha256=`) give, per root,
  each scanned file's path and SHA-256;
- a library is *named* on a file when a `pkg:generic/` component that is
  not file-level, and whose package URL's name is the library's slug or one
  of its `names` (corpus commit, `libraries/` and `symbols/`), lists the file
  in `waybill:source-files`.

A document cannot say which technique named a library on which file: one
component per package URL lists every file of it, so a banner-only file
shares `pkg:generic/openssl@3.5.10` with files whose symbols matched. So the
check is per file, by name: every predicted reach must be named, and a name
the prediction does not give is reported with whether the base named it
too (a banner) and whether its component carries C283.

Then, joined by SHA-256 with `predicted_census.json` (T005):
- every predicted file waybill scanned: predicted libraries == head's;
- predicted files waybill did not scan, by root (not a scanned root, or no
  file-level component: claimed by a package database, or not a binary);
- head identifications on files the prediction does not cover;
- base -> head differences per (root, path, library).

Reads only files. Writes nothing; prints the report.
"""

import argparse
import collections
import json
import pathlib
import subprocess

M = pathlib.Path("specs/1965-fingerprint-symbol-engine/measurements")


def components(doc):
    out = []
    stack = list(doc.get("components", []))
    if "component" in doc.get("metadata", {}):
        stack.append(doc["metadata"]["component"])
    while stack:
        c = stack.pop()
        out.append(c)
        stack.extend(c.get("components", []))
    return out


def prop(c, name):
    for p in c.get("properties", []):
        if p.get("name") == name:
            return p.get("value")
    return None


def source_files(c):
    v = prop(c, "waybill:source-files")
    if v is None:
        return []
    try:
        return json.loads(v)
    except ValueError:
        return v.split(",")


def purl_name(purl):
    bare = purl.split("?")[0].split("@")[0]
    return bare.rsplit("/", 1)[-1]


def name_map(repo, commit):
    def show(path):
        return subprocess.run(["git", "-C", repo, "show", f"{commit}:{path}"], check=True, capture_output=True).stdout

    names = {}
    for d in ("symbols", "libraries"):
        index = json.loads(show(f"{d}/index.json"))
        for e in index["entries"]:
            doc = json.loads(show(f"{d}/{e['path']}"))
            slug = doc["slug"]
            for n in [slug] + doc.get("names", []):
                names.setdefault(n.lower(), set()).add(slug)
    # A name two libraries list (libssl) names neither: waybill joins no
    # record through it either.
    return {n: next(iter(s)) for n, s in names.items() if len(s) == 1}


def read_run(root, names):
    """{label: {"files": {path: sha}, "ids": {(path, slug)}, "unmapped": {name}, "holder": {(path, slug): component}}}"""
    runs = {}
    for f in sorted(pathlib.Path(root).rglob("waybill-*.cdx.json")):
        label = f.name[len("waybill-"):-len(".cdx.json")]
        doc = json.loads(f.read_text())
        files, ids, unmapped, holder = {}, set(), set(), {}
        for c in components(doc):
            purl = c.get("purl", "")
            if "file-sha256=" in purl:
                sha = purl.split("file-sha256=")[1].split("&")[0]
                for p in source_files(c):
                    files[p] = sha
        for c in components(doc):
            purl = c.get("purl", "")
            if not purl.startswith("pkg:generic/") or "file-sha256=" in purl:
                continue
            name = purl_name(purl)
            slug = names.get(name.lower())
            if slug is None:
                if prop(c, "waybill:fingerprint-symbols-matched") is not None:
                    unmapped.add(name)
                continue
            for p in source_files(c):
                ids.add((p, slug))
                holder[(p, slug)] = c
        runs[label] = {"files": files, "ids": ids, "unmapped": unmapped, "holder": holder}
    return runs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--head", required=True)
    ap.add_argument("--corpus-repo", required=True)
    ap.add_argument("--detail", action="store_true", help="print each base -> head change with its component")
    ap.add_argument("--names-commit", help="corpus commit to read names at (default: the prediction's)")
    a = ap.parse_args()
    pred = json.loads((M / "predicted_census.json").read_text())
    names = name_map(a.corpus_repo, a.names_commit or pred["corpus_commit"])
    base, head = read_run(a.base, names), read_run(a.head, names)
    print(f"roots scanned: base {len(base)}, head {len(head)}: {sorted(head)}")
    for label, r in sorted(head.items()):
        if r["unmapped"]:
            print(f"  UNMAPPED names in {label}: {sorted(r['unmapped'])}")

    def named_by_sha(run):
        out = collections.defaultdict(set)  # sha -> {slug}
        for label, r in run.items():
            for p, slug in r["ids"]:
                sha = r["files"].get(p)
                if sha:
                    out[sha].add(slug)
        return out

    by_sha, base_by_sha = named_by_sha(head), named_by_sha(base)
    where = collections.defaultdict(set)  # sha -> {(label, path)}
    for label, r in head.items():
        for p, sha in r["files"].items():
            where[sha].add((label, p))

    agree, disagree, unscanned = 0, [], collections.Counter()
    for sha, f in sorted(pred["files"].items()):
        want = set(f["reached"])
        if sha not in where:
            roots = sorted({s["root"] for s in f["seen"]})
            unscanned[(", ".join(roots), "scanned root" if any(r in head for r in roots) else "root not scanned")] += 1
            continue
        got = by_sha.get(sha, set())
        if got == want:
            agree += 1
        else:
            disagree.append((sha, f["entry"], f["role"], sorted(want), sorted(got), sorted(base_by_sha.get(sha, set())), sorted(where[sha])[:2]))
    print(f"\npredicted files waybill scanned: {agree + len(disagree)}; named exactly as predicted {agree}; otherwise {len(disagree)}")
    for d in disagree:
        missing = sorted(set(d[3]) - set(d[4]))
        print(f"  {'MISSING' if missing else 'EXTRA  '} {d[0][:12]} entry={d[1]} role={d[2]} predicted={d[3]} head={d[4]} base={d[5]} at {d[6]}")
    print("\npredicted files waybill did not scan (roots, why):")
    for (roots, why), n in sorted(unscanned.items()):
        print(f"  {n:3d}  {roots}: {why}")

    # SC-001: forks, per file, in both runs.
    forks = {"openssl", "libressl", "boringssl"}
    for name, run in (("base", base), ("head", head)):
        named = collections.defaultdict(set)
        for label, r in run.items():
            for p, slug in r["ids"]:
                if slug in forks:
                    named[(label, p)].add(slug)
        two = sorted(k for k, v in named.items() if len(v) > 1)
        wrong = []
        for label, r in run.items():
            for p, sha in r["files"].items():
                f = pred["files"].get(sha)
                if f and f["entry"] in forks and named.get((label, p), set()) - {f["entry"]}:
                    wrong.append((label, p, f["entry"], sorted(named[(label, p)])))
        counts = collections.Counter(next(iter(v)) for v in named.values() if len(v) == 1)
        print(f"\nforks {name}: files named {len(named)} {dict(sorted(counts.items()))}; by two forks {len(two)} {two}; "
              f"a fork's file named another fork {len(wrong)} {sorted(wrong)}")

    covered = set(pred["files"])
    print("\nhead identifications on files the prediction does not cover:")
    extra = collections.Counter()
    for label, r in sorted(head.items()):
        for p, slug in sorted(r["ids"]):
            sha = r["files"].get(p)
            if sha not in covered:
                extra[(label, slug)] += 1
    for (label, slug), n in sorted(extra.items()):
        print(f"  {n:4d}  {label}: {slug}")

    print("\nbase -> head, per (root, path, library):")
    changed = collections.Counter()
    for label in sorted(set(base) | set(head)):
        b = base.get(label, {"ids": set()})["ids"]
        h = head.get(label, {"ids": set()})["ids"]
        for p, slug in sorted(h - b):
            changed[(label, "+", slug)] += 1
        for p, slug in sorted(b - h):
            changed[(label, "-", slug)] += 1
    for (label, sign, slug), n in sorted(changed.items()):
        print(f"  {sign} {n:4d}  {label}: {slug}")
    if a.detail:
        print("\ndetail:")
        for label in sorted(set(base) | set(head)):
            b = base.get(label, {"ids": set(), "files": {}, "holder": {}})
            h = head.get(label, {"ids": set(), "files": {}, "holder": {}})
            for sign, run, ids in (("+", h, h["ids"] - b["ids"]), ("-", b, b["ids"] - h["ids"])):
                for p, slug in sorted(ids):
                    c = run["holder"][(p, slug)]
                    sha = run["files"].get(p)
                    f = pred["files"].get(sha) if sha else None
                    pr = sorted(f["reached"]) if f else "not observed"
                    print(f"  {sign} {label}: {slug} {p} | {c.get('purl')} kind={prop(c, 'waybill:evidence-kind')} "
                          f"c283={prop(c, 'waybill:fingerprint-symbols-matched')} files={len(source_files(c))} predicted={pr}")


if __name__ == "__main__":
    main()
