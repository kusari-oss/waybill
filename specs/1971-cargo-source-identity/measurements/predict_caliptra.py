#!/usr/bin/env python3
"""Spec 1971 (T003): caliptra-sw's predicted cargo components, from main's
census (`caliptra_non_crates_io_before.jsonl`) and the root `Cargo.lock`.

    predict_caliptra.py <caliptra-sw checkout> > caliptra_predictions.json

Run with `python3 -I -B`. The lockfile is read line by line: `[[package]]`
blocks with `name`, `version` and `source` string keys, which is all a
`Cargo.lock` package block holds besides `checksum` and `dependencies`.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def lock_sources(path):
    out = {}
    cur = {}

    def flush():
        if "name" in cur and "version" in cur:
            out.setdefault((cur["name"], cur["version"]), set()).add(cur.get("source"))

    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if line == "[[package]]":
            flush()
            cur = {}
        elif "=" in line and not line.startswith("dependencies") and not line.startswith('"'):
            k, _, v = line.partition("=")
            v = v.strip()
            if v.startswith('"') and v.endswith('"'):
                cur[k.strip()] = v[1:-1]
    flush()
    return out


def vcs_value(source):
    # git+<url>?<query>#<commit>  ->  git+<url>@<commit>
    rest = source[len("git+"):]
    rest, _, commit = rest.partition("#")
    url = rest.split("?", 1)[0]
    return f"git+{url}@{commit}" if commit else f"git+{url}"


def main(root):
    sources = lock_sources(os.path.join(root, "Cargo.lock"))
    rows = [json.loads(l) for l in open(os.path.join(HERE, "caliptra_non_crates_io_before.jsonl"))]
    preds = []
    for r in rows:
        name, version = r["purl"][len("pkg:cargo/"):].split("@", 1)
        p = {"name": name, "version": version, "source_type": r["st"],
             "absent": ["distribution", "website", "supplier", "licence", "documentation", "waybill:deps-dev-match"],
             "c191": "not-queried:source-not-indexed"}
        if r["st"] == "git":
            srcs = sorted(s for s in sources.get((name, version), set()) if s and s.startswith("git+"))
            if len(srcs) != 1:
                raise SystemExit(f"{name} {version}: {len(srcs)} git sources in the root Cargo.lock")
            p["vcs_url"] = vcs_value(srcs[0])
        preds.append(p)
    print(json.dumps({
        "base": "5db72c430",
        "tree": "chipsalliance/caliptra-sw caliptra-1.x 8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7",
        "components": sorted(preds, key=lambda x: (x["name"], x["version"])),
        "unchanged": "the 550 crates.io crates: every field as at main",
        "edges": "the same count as at main; edges to a git crate name its qualified URL",
        "deps_dev_attempted": 642,
    }, indent=2))


if __name__ == "__main__":
    main(sys.argv[1])
